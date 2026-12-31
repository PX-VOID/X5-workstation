package dev.x5.app

import android.content.Context
import android.util.Log
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.concurrent.TimeUnit

/**
 * Optional on-device source flow.
 *
 * X5 intentionally does not bundle a JDK/Android SDK/Rust toolchain (hundreds
 * of MB would break the tiny APK goal). This helper can fetch the repo with
 * the Alpine git runtime, open it in a terminal for editing, run the optional
 * hosted build script when tools exist, and copy the built APK to Downloads.
 * Missing tools fail with a short, clear message instead of a broken build.
 */
object SourceTools {
    private const val TAG = "X5"
    private const val REPO_URL = "https://github.com/PX-VOID/X5-workstation.git"
    private const val SRC_NAME = "x5-src"
    private const val LOG_NAME = "x5-source.log"

    fun sourceDir(ctx: Context): File = File(ctx.filesDir, SRC_NAME)
    private fun logFile(ctx: Context): File = File(ctx.filesDir, LOG_NAME)

    private fun rootfs(ctx: Context): File = LinuxRuntime.rootfsDir(ctx)

    private fun exists(root: File, vararg rels: String): Boolean =
        rels.any { File(root, it).exists() }

    private fun firstGlob(root: File, pattern: String): File? =
        root.listFiles()?.firstOrNull { it.name.matches(Regex(pattern)) }

    private fun toolState(ctx: Context): List<String> {
        val rf = rootfs(ctx)
        val ready = LinuxRuntime.isReady(ctx)
        if (!ready) {
            return listOf("rootfs=not-extracted (run any Linux tool once, e.g. git --version)")
        }
        val java = exists(rf, "usr/bin/java", "usr/lib/jvm/*/bin/java") ||
            (File(rf, "usr/lib/jvm").listFiles()?.any { File(it, "bin/java").isFile } == true)
        val git = exists(rf, "usr/bin/git", "bin/git")
        val gradle = exists(rf, "usr/bin/gradle", "opt/gradle/bin/gradle")
        val rustc = exists(rf, "usr/bin/rustc", "root/.cargo/bin/rustc") ||
            File(LinuxRuntime.homeDir(ctx), ".cargo/bin/rustc").isFile
        val cargo = exists(rf, "usr/bin/cargo", "root/.cargo/bin/cargo") ||
            File(LinuxRuntime.homeDir(ctx), ".cargo/bin/cargo").isFile
        val sdkCandidates = listOf(
            System.getenv("ANDROID_HOME"), System.getenv("ANDROID_SDK_ROOT"),
            File(ctx.filesDir, "Android/Sdk").absolutePath,
            File(StorageAccess.sharedStorageRoot(), "Android/Sdk").absolutePath,
            File(ctx.filesDir, "x5-android-sdk").absolutePath
        ).filterNotNull().filter { it.isNotBlank() }.map { File(it) }.distinct()
        val sdk = sdkCandidates.firstOrNull { dir ->
            File(dir, "platforms").listFiles()?.isNotEmpty() == true &&
                (File(dir, "build-tools").listFiles()?.any { File(it, "aapt2").isFile } == true)
        }
        return listOf(
            "rootfs=ready", "git=${yn(git)}", "java=${yn(java)}", "gradle=${yn(gradle)}",
            "rust=${yn(rustc && cargo)}", "sdk=${if (sdk != null) sdk.absolutePath else "missing"}"
        )
    }

    private fun yn(v: Boolean): String = if (v) "yes" else "no"

    fun status(ctx: Context): String {
        val src = sourceDir(ctx)
        val state = when {
            File(src, ".git").isDirectory -> {
                val rev = try {
                    File(src, ".git/HEAD").takeIf { it.isFile }?.readText()?.trim()?.take(60).orEmpty()
                } catch (_: Exception) {
                    ""
                }
                "cloned ($rev)".trim()
            }
            src.isDirectory -> "directory (not a git clone)"
            else -> "missing"
        }
        val tools = toolState(ctx).joinToString(" ")
        val logInfo = logFile(ctx).takeIf { it.isFile }?.let { " log=${it.length()}B" }.orEmpty()
        return "src=$state path=${src.absolutePath}; $tools$logInfo"
    }

    private fun appendLog(ctx: Context, text: String) {
        try {
            val f = logFile(ctx)
            if (f.isFile && f.length() > 64 * 1024) {
                val tail = f.readText().takeLast(32 * 1024)
                f.writeText(tail)
            }
            val stamp = SimpleDateFormat("HH:mm:ss", Locale.US).format(Date())
            f.appendText("[$stamp] $text\n")
        } catch (_: Exception) {
        }
    }

    private fun linuxBin(ctx: Context): File =
        File(ctx.applicationInfo.nativeLibraryDir, "libx5linux.so")

    private fun launchGuest(
        ctx: Context,
        args: List<String>,
        workDir: File,
        label: String,
        ensureRootfs: Boolean = true
    ): String {
        val bin = linuxBin(ctx)
        if (!bin.isFile) return "err: x5linux runtime binary is missing"
        val app = ctx.applicationContext
        Thread({
            try {
                if (ensureRootfs) LinuxRuntime.ensureExtracted(app)
                appendLog(app, "start $label: ${args.joinToString(" ")}")
                val pb = ProcessBuilder(listOf(bin.absolutePath) + args)
                pb.directory(workDir)
                pb.redirectErrorStream(true)
                ShellProcess.applyNativeEnv(app, pb.environment(), 0, "")
                val p = pb.start()
                p.inputStream.bufferedReader(Charsets.UTF_8).use { r ->
                    var line: String?
                    while (true) {
                        line = r.readLine() ?: break
                        appendLog(app, line)
                    }
                }
                val done = p.waitFor(2, TimeUnit.MINUTES)
                if (!done) {
                    p.destroy()
                    appendLog(app, "timeout $label")
                } else {
                    appendLog(app, "done $label exit=${p.exitValue()}")
                }
            } catch (e: Exception) {
                appendLog(app, "failed $label: ${e.message}")
            }
        }, "x5-src-$label").apply {
            isDaemon = true
            start()
        }
        return "ok: $label started in background; check with: x5 source log"
    }

    fun fetch(ctx: Context): String {
        val src = sourceDir(ctx)
        val linux = linuxBin(ctx)
        if (!linux.isFile) return "err: x5linux runtime binary is missing"
        val dir = if (src.isDirectory) src else ctx.filesDir
        if (File(src, ".git").isDirectory) {
            return launchGuest(
                ctx, listOf("git", "-C", src.absolutePath, "pull", "--ff-only"),
                dir, "fetch", ensureRootfs = true
            )
        }
        if (src.exists()) return "err: ${src.absolutePath} exists but is not a git clone; move it first"
        return launchGuest(
            ctx, listOf("git", "clone", "--depth", "1", REPO_URL, src.absolutePath),
            ctx.filesDir, "fetch", ensureRootfs = true
        )
    }

    fun build(ctx: Context): String {
        val src = sourceDir(ctx)
        if (!File(src, "gradlew").isFile) {
            return "err: no source yet at ${src.absolutePath}; run: x5 source fetch"
        }
        val states = toolState(ctx)
        val missing = ArrayList<String>()
        if (!LinuxRuntime.isReady(ctx)) {
            return "err: Linux runtime not ready; run a Linux tool once (e.g. git --version), then retry"
        }
        for (need in listOf("git", "java", "gradle", "rust", "sdk")) {
            val entry = states.firstOrNull { it.startsWith("$need=") }
            if (entry == null || !entry.endsWith("yes") && !entry.contains("sdk=/")) {
                missing.add(need)
            }
        }
        if (missing.isNotEmpty()) {
            return "err: on-device build needs: ${missing.joinToString(", ")}; " +
                "not bundled to keep X5 tiny. See docs/on-device-source.md " +
                "(host build or install tools, then retry)"
        }
        return launchGuest(
            ctx, listOf("sh", "scripts/on-device-build.sh"), src,
            "build", ensureRootfs = false
        )
    }

    fun install(ctx: Context): String {
        val src = sourceDir(ctx)
        val apk = File(src, "app/build/outputs/apk/release/app-release.apk")
        if (!apk.isFile) {
            return "err: no built APK at ${apk.absolutePath}; run: x5 source build (needs tools)"
        }
        return try {
            val outDir = StorageAccess.downloadsDir()
            if (!outDir.exists()) outDir.mkdirs()
            if (!outDir.isDirectory || !outDir.canWrite()) {
                return "err: cannot write Downloads (grant all-files access in Files pane first)"
            }
            val stamp = SimpleDateFormat("yyyyMMdd-HHmmss", Locale.US).format(Date())
            val dst = File(outDir, "X5-dev-$stamp.apk")
            apk.copyTo(dst, overwrite = true)
            Log.i(TAG, "source APK copied to ${dst.absolutePath}")
            "ok: copied ${dst.absolutePath} (open Files/Downloads and tap to install)"
        } catch (e: Exception) {
            "err: copy APK failed: ${e.message}"
        }
    }

    fun logTail(ctx: Context, lines: Int = 8): String {
        val f = logFile(ctx)
        if (!f.isFile) return "ok: no source log yet"
        return try {
            val all = f.readLines()
            val tail = all.takeLast(lines.coerceIn(1, 30)).joinToString(" | ")
            "ok: ${tail.ifEmpty { "(empty)" }}"
        } catch (e: Exception) {
            "err: read log failed: ${e.message}"
        }
    }

    fun usage(): String =
        "err: source [status|fetch|edit|build|install|log] (repo=${REPO_URL})"
}
