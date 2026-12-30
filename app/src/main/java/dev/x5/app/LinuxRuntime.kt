package dev.x5.app

import android.content.Context
import android.net.ConnectivityManager
import android.util.Log
import java.io.BufferedInputStream
import java.io.File
import java.io.FileInputStream
import java.io.FileOutputStream
import java.io.InputStream
import java.util.zip.GZIPInputStream

/**
 * Bootstraps the Alpine Linux userland used by the Phase 6 tools runtime.
 *
 * The rootfs tarball ships as an APK asset and is extracted once into the
 * app files directory. proot itself is a native library (libx5proot.so) so
 * Android extracts it to nativeLibraryDir where it is executable.
 */
object LinuxRuntime {
    private const val TAG = "X5"
    private const val ASSET = "alpine-minirootfs-arm64.tgz"
    private const val READY_MARK = ".x5-ready-v1"
    private const val EXTRACTING_MARK = ".x5-extracting"
    private const val LOCK = "x5-linux-extract"
    @Volatile
    private var extractionStarted = false

    fun rootfsDir(ctx: Context): File = File(ctx.filesDir, "alpine")
    fun homeDir(ctx: Context): File = File(ctx.filesDir, "linux-home")
    fun tmpDir(ctx: Context): File = File(ctx.filesDir, "proot-tmp")

    fun isReady(ctx: Context): Boolean =
        File(rootfsDir(ctx), "bin/busybox").exists() &&
            File(rootfsDir(ctx), READY_MARK).exists()

    /** Create lightweight agent dirs and guest wrappers (no binaries bundled). */
    fun ensureAgentLayout(ctx: Context) {
        val app = ctx.applicationContext
        val home = homeDir(app)
        for (rel in listOf(
            ".x5/agents", ".x5/agents/logs", ".x5/agents/tmp", ".x5/agents/cache",
            ".x5/harnesses", ".x5/bin",
            ".config/opencode", ".config/manicode", ".config/luna",
            ".cache", ".local/share", ".local/state"
        )) {
            File(home, rel).mkdirs()
        }
        writeAgentWrapper(
            File(home, ".x5/bin/opencode"),
            "#!/bin/sh\n" +
                "# X5 agent wrapper v1: opencode\n" +
                "export OPENCODE_CONFIG_DIR=\"\${OPENCODE_CONFIG_DIR:-/root/.config/opencode}\"\n" +
                "BIN=/root/.x5/harnesses/opencode/bin/opencode\n" +
                "if [ ! -x \"\$BIN\" ]; then\n" +
                "  for L in /root/.local/bin/opencode /usr/local/bin/opencode; do\n" +
                "    if [ -x \"\$L\" ]; then BIN=\"\$L\"; break; fi\n" +
                "  done\n" +
                "fi\n" +
                "if [ ! -x \"\$BIN\" ]; then\n" +
                "  echo \"x5: opencode harness not installed (run: x5agent harness install opencode)\" >&2\n" +
                "  exit 127\n" +
                "fi\n" +
                "exec \"\$BIN\" \"\$@\"\n"
        )
        writeAgentWrapper(
            File(home, ".x5/bin/freebuff"),
            "#!/bin/sh\n" +
                "# X5 agent wrapper v1: freebuff\n" +
                "export FREEBUFF_CONFIG_DIR=\"\${FREEBUFF_CONFIG_DIR:-/root/.config/manicode}\"\n" +
                "H=/root/.x5/harnesses/freebuff\n" +
                "if [ ! -x \"\$H/glibc/ld-linux-aarch64.so.1\" ] || [ ! -x \"\$H/bin/freebuff\" ]; then\n" +
                "  echo \"x5: freebuff harness not installed (run: x5agent harness install freebuff)\" >&2\n" +
                "  exit 127\n" +
                "fi\n" +
                "exec \"\$H/glibc/ld-linux-aarch64.so.1\" --library-path \"\$H/glibc\" \"\$H/bin/freebuff\" \"\$@\"\n"
        )
        writeAgentWrapper(
            File(home, ".x5/bin/luna"),
            "#!/bin/sh\n" +
                "# X5 agent wrapper v1: luna\n" +
                "export LUNA_CONFIG_DIR=\"\${LUNA_CONFIG_DIR:-/root/.config/luna}\"\n" +
                "BIN=/root/.x5/harnesses/luna/bin/luna\n" +
                "if [ -x \"\$BIN\" ]; then exec \"\$BIN\" \"\$@\"; fi\n" +
                "echo \"x5: luna harness is ready for integration; place binary at /root/.x5/harnesses/luna/bin/luna\" >&2\n" +
                "exit 127\n"
        )
    }

    private fun writeAgentWrapper(file: File, content: String) {
        try {
            if (file.isFile) {
                val old = file.readText()
                // Respect user-edited wrappers; refresh our own managed wrappers.
                if (old.isNotEmpty() && !old.contains("# X5 agent wrapper")) return
                if (old == content && file.canExecute()) return
            }
            file.parentFile?.mkdirs()
            file.writeText(content)
            file.setExecutable(true, false)
        } catch (e: Exception) {
            Log.w(TAG, "agent wrapper write failed (${file.name}): ${e.message}")
        }
    }

    /** Start extraction in the background; cheap when already ready. */
    fun ensureExtractedAsync(ctx: Context) {
        val app = ctx.applicationContext
        ensureAgentLayout(app)
        if (isReady(app) || extractionStarted) return
        extractionStarted = true
        Thread({
            try {
                ensureExtracted(app)
            } catch (e: Exception) {
                Log.w(TAG, "Alpine extraction failed: ${e.message}")
            } finally {
                extractionStarted = false
            }
        }, "x5-linux-extract").apply {
            isDaemon = true
            start()
        }
    }

    @Synchronized
    fun ensureExtracted(ctx: Context) {
        val app = ctx.applicationContext
        val rootfs = rootfsDir(app)
        homeDir(app).mkdirs()
        tmpDir(app).mkdirs()
        ensureAgentLayout(app)
        if (isReady(app)) {
            writeResolvConf(app, rootfs)
            return
        }
        val lockFile = File(app.filesDir, LOCK)
        try {
            val raf = java.io.RandomAccessFile(lockFile, "rw")
            val lock = raf.channel.lock()
            try {
                if (isReady(app)) {
                    writeResolvConf(app, rootfs)
                    return
                }
                extractRootfs(app)
            } finally {
                try {
                    lock.release()
                } catch (_: Exception) {
                }
                raf.close()
            }
        } finally {
            lockFile.delete()
        }
        writeResolvConf(app, rootfs)
    }

    private fun extractRootfs(app: Context) {
        val rootfs = rootfsDir(app)
        if (rootfs.exists()) rootfs.deleteRecursively()
        rootfs.mkdirs()
        val extracting = File(rootfs, EXTRACTING_MARK)
        extracting.createNewFile()
        val started = System.currentTimeMillis()
        var count = 0
        app.assets.open(ASSET).use { raw ->
            GZIPInputStream(BufferedInputStream(raw, 64 * 1024)).use { gz ->
                count = extractTar(gz, rootfs)
            }
        }
        File(rootfs, READY_MARK).writeText("alpine-minirootfs 3.20.9 arm64\n")
        extracting.delete()
        Log.i(
            TAG,
            "Alpine rootfs extracted: $count entries in ${System.currentTimeMillis() - started} ms"
        )
    }

    private fun writeResolvConf(app: Context, rootfs: File) {
        val servers = ArrayList<String>()
        try {
            val cm = app.getSystemService(Context.CONNECTIVITY_SERVICE) as? ConnectivityManager
            val network = cm?.activeNetwork
            val props = if (network != null) cm?.getLinkProperties(network) else null
            props?.dnsServers?.forEach { addr ->
                val host = addr.hostAddress
                if (!host.isNullOrBlank() && !servers.contains(host)) servers.add(host)
            }
        } catch (_: Exception) {
        }
        if (servers.isEmpty()) {
            servers.add("1.1.1.1")
            servers.add("8.8.8.8")
        }
        val etc = File(rootfs, "etc")
        etc.mkdirs()
        val text = servers.joinToString("") { "nameserver $it\n" }
        val f = File(etc, "resolv.conf")
        try {
            // resolv.conf can be a symlink inside the rootfs.
            if (f.exists() || f.isFile) {
                if (java.nio.file.Files.isSymbolicLink(f.toPath())) f.delete()
            }
            f.writeText(text)
        } catch (e: Exception) {
            Log.w(TAG, "resolv.conf write failed: ${e.message}")
        }
    }

    private class PendingPerm(val file: File, val mode: Int)

    private fun extractTar(input: InputStream, dest: File): Int {
        val header = ByteArray(512)
        var count = 0
        var pendingName: String? = null
        val pendingPerms = ArrayList<PendingPerm>()

        fun readFully(buf: ByteArray): Boolean {
            var off = 0
            while (off < buf.size) {
                val n = input.read(buf, off, buf.size - off)
                if (n < 0) return off > 0
                off += n
            }
            return true
        }

        while (readFully(header)) {
            if (header.all { it.toInt() == 0 }) break
            val rawName = cString(header, 0, 100)
            val prefix = cString(header, 345, 155)
            val name0 = if (prefix.isNotEmpty()) "$prefix/$rawName" else rawName
            val mode = octal(header, 100, 8)
            val size = octal(header, 124, 12)
            val type = header[156].toInt().toChar()
            val link = cString(header, 157, 100)

            if (type == 'L' || type == 'x' || type == 'g') {
                val data = readData(input, size.toInt())
                if (type == 'L') {
                    pendingName = String(data, Charsets.UTF_8).trimEnd('\u0000', '\n')
                } else if (type == 'x') {
                    // POSIX pax header: "len key=value\n"
                    val s = String(data, Charsets.UTF_8)
                    val idx = s.indexOf("path=")
                    if (idx >= 0) {
                        val rest = s.substring(idx + 5)
                        pendingName = rest.substringBefore('\n')
                    }
                }
                continue
            }

            val name = pendingName ?: name0
            pendingName = null
            val rel = normalize(name)
            if (rel == null) {
                skipData(input, size.toInt())
                count++
                continue
            }
            if (rel.isEmpty()) {
                skipData(input, size.toInt())
                continue
            }
            val target = File(dest, rel)
            if (!target.canonicalPath.startsWith(dest.canonicalPath + File.separator) &&
                target.canonicalPath != dest.canonicalPath
            ) {
                skipData(input, size.toInt())
                continue
            }
            when (type) {
                '5' -> {
                    target.mkdirs()
                    pendingPerms.add(PendingPerm(target, mode))
                    skipData(input, size.toInt())
                }
                '2' -> {
                    skipData(input, size.toInt())
                    target.parentFile?.mkdirs()
                    if (target.exists() || java.nio.file.Files.isSymbolicLink(target.toPath())) {
                        target.delete()
                    }
                    try {
                        java.nio.file.Files.createSymbolicLink(
                            target.toPath(),
                            java.nio.file.Paths.get(link)
                        )
                    } catch (e: Exception) {
                        Log.w(TAG, "symlink failed $rel -> $link: ${e.message}")
                    }
                }
                '1' -> {
                    skipData(input, size.toInt())
                    target.parentFile?.mkdirs()
                    if (target.exists()) target.delete()
                    try {
                        java.nio.file.Files.createLink(
                            target.toPath(),
                            File(dest, link).toPath()
                        )
                    } catch (_: Exception) {
                        // Fall back to copy if hardlink fails.
                        val src = File(dest, link)
                        if (src.isFile) src.copyTo(target, overwrite = true)
                    }
                    setMode(target, mode)
                }
                '0', '\u0000' -> {
                    target.parentFile?.mkdirs()
                    if (java.nio.file.Files.isSymbolicLink(target.toPath())) target.delete()
                    FileOutputStream(target).use { out ->
                        copyN(input, out, size.toLong())
                    }
                    setMode(target, mode)
                }
                else -> skipData(input, size.toInt())
            }
            // Tar pads data to a 512-byte boundary.
            val pad = ((512 - (size % 512)) % 512).toInt()
            if (pad > 0) skipData(input, pad)
            count++
        }
        // Apply directory permissions deepest-first so read-only dirs do not
        // block extraction of their children.
        for (p in pendingPerms.sortedByDescending { it.file.path.length }) {
            setMode(p.file, p.mode)
        }
        return count
    }

    private fun readData(input: InputStream, size: Int): ByteArray {
        val data = ByteArray(size)
        var off = 0
        while (off < size) {
            val n = input.read(data, off, size - off)
            if (n < 0) break
            off += n
        }
        val pad = ((512 - (size % 512)) % 512)
        if (pad > 0) skipData(input, pad)
        return data
    }

    private fun copyN(input: InputStream, out: FileOutputStream, size: Long) {
        var remaining = size
        val buf = ByteArray(32 * 1024)
        while (remaining > 0) {
            val want = minOf(buf.size.toLong(), remaining).toInt()
            val n = input.read(buf, 0, want)
            if (n < 0) break
            out.write(buf, 0, n)
            remaining -= n
        }
    }

    private fun skipData(input: InputStream, size: Int) {
        var remaining = size.toLong()
        val buf = ByteArray(8 * 1024)
        while (remaining > 0) {
            val want = minOf(buf.size.toLong(), remaining).toInt()
            val n = input.read(buf, 0, want)
            if (n < 0) break
            remaining -= n
        }
    }

    private fun normalize(name: String): String? {
        var n = name.replace('\\', '/')
        while (n.startsWith("./")) n = n.substring(2)
        n = n.trimStart('/')
        if (n.isEmpty() || n == ".") return ""
        val parts = n.split('/').filter { it.isNotEmpty() && it != "." }
        if (parts.any { it == ".." }) return null
        return parts.joinToString("/")
    }

    private fun cString(buf: ByteArray, off: Int, len: Int): String {
        var end = off
        val limit = minOf(buf.size, off + len)
        while (end < limit && buf[end].toInt() != 0) end++
        return String(buf, off, end - off, Charsets.UTF_8)
    }

    private fun octal(buf: ByteArray, off: Int, len: Int): Int {
        var v = 0
        var i = off
        val end = minOf(buf.size, off + len)
        while (i < end) {
            val c = buf[i].toInt() and 0xff
            if (c == 0 || c == ' '.code) break
            if (c in '0'.code..'7'.code) {
                v = (v shl 3) or (c - '0'.code)
            }
            i++
        }
        return v
    }

    private fun setMode(f: File, mode: Int) {
        val m = mode and 0x1ff
        try {
            val perms = java.util.HashSet<java.nio.file.attribute.PosixFilePermission>()
            // OWNER_READ, OWNER_WRITE, OWNER_EXECUTE, GROUP_*, OTHERS_*
            val order = arrayOf(
                java.nio.file.attribute.PosixFilePermission.OWNER_READ,
                java.nio.file.attribute.PosixFilePermission.OWNER_WRITE,
                java.nio.file.attribute.PosixFilePermission.OWNER_EXECUTE,
                java.nio.file.attribute.PosixFilePermission.GROUP_READ,
                java.nio.file.attribute.PosixFilePermission.GROUP_WRITE,
                java.nio.file.attribute.PosixFilePermission.GROUP_EXECUTE,
                java.nio.file.attribute.PosixFilePermission.OTHERS_READ,
                java.nio.file.attribute.PosixFilePermission.OTHERS_WRITE,
                java.nio.file.attribute.PosixFilePermission.OTHERS_EXECUTE
            )
            for (bit in 0 until 9) {
                if ((m shr (8 - bit)) and 1 != 0) perms.add(order[bit])
            }
            if (perms.isEmpty()) return
            java.nio.file.Files.setPosixFilePermissions(f.toPath(), perms)
        } catch (_: Exception) {
            try {
                f.setReadable(true, false)
                f.setWritable((m and 0x80) != 0, true)
                f.setExecutable((m and 0x40) != 0, false)
            } catch (_: Exception) {
            }
        }
    }
}
