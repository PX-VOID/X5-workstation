package dev.x5.app

import android.content.Context
import android.util.Log
import java.io.File
import java.security.MessageDigest
import java.util.concurrent.TimeUnit

/**
 * Phase 11 self-heal snapshots for the editable layer.
 *
 * Reuses the Phase 7 content-defined-chunk store (`libx5backup.so`) with a
 * dedicated small store at `files/x5-selfheal`, so repeated layer snapshots
 * only store changed chunks. Snapshots cover the editable layer (config,
 * theme, layout, shell rc and layer tools). The immutable APK base is
 * verified separately by [EditableLayer.verifyBase].
 */
object Snapshots {
    private const val TAG = "X5"
    private const val STORE_NAME = "x5-selfheal"
    private const val KEEP = 5
    private const val LAST_GOOD_FP = "last-good.fp"
    private const val LAST_HEAL = "last-heal"
    private const val LAST_GOOD_ID = "last-good.id"

    data class Info(val id: String, val time: Long, val label: String, val logical: Long, val files: Int)

    fun storeDir(ctx: Context): File = File(ctx.filesDir, STORE_NAME)
    private fun bin(ctx: Context): File =
        File(ctx.applicationInfo.nativeLibraryDir, "libx5backup.so")

    private data class Res(val code: Int, val out: String, val err: String)

    private fun run(ctx: Context, vararg args: String, timeoutSec: Long = 15): Res {
        val exe = bin(ctx)
        if (!exe.exists() || !exe.canExecute()) {
            return Res(-1, "", "x5backup binary unavailable")
        }
        return try {
            val cmd = ArrayList<String>()
            cmd.add(exe.absolutePath)
            cmd.add("--store")
            cmd.add(storeDir(ctx).absolutePath)
            cmd.addAll(args)
            val pb = ProcessBuilder(cmd)
            pb.directory(ctx.filesDir)
            // Keep the self-heal store independent from backup task state and
            // the control channel: snapshots/restores only touch layer files.
            val env = pb.environment()
            env.clear()
            // No X5_HOME: file snapshots only, do not touch backup task state.
            env["PATH"] = "/system/bin:/system/xbin"
            val p = pb.start()
            val out = StringBuilder()
            val err = StringBuilder()
            val tOut = Thread {
                try {
                    p.inputStream.bufferedReader(Charsets.UTF_8).use { r ->
                        out.append(r.readText())
                    }
                } catch (_: Exception) {
                }
            }.apply { isDaemon = true; start() }
            val tErr = Thread {
                try {
                    p.errorStream.bufferedReader(Charsets.UTF_8).use { r ->
                        err.append(r.readText())
                    }
                } catch (_: Exception) {
                }
            }.apply { isDaemon = true; start() }
            val done = p.waitFor(timeoutSec, TimeUnit.SECONDS)
            if (!done) {
                p.destroy()
                return Res(-1, out.toString(), "x5backup timed out")
            }
            tOut.join(1500)
            tErr.join(1500)
            Res(p.exitValue(), out.toString().trim(), err.toString().trim())
        } catch (e: Exception) {
            Res(-1, "", e.message ?: "snapshot command failed")
        }
    }

    private fun ensureStore(ctx: Context) {
        val store = storeDir(ctx)
        store.mkdirs()
        val layer = EditableLayer.dir(ctx).absolutePath
        val config = File(store, "config")
        val has = try {
            config.isFile && config.readLines().any { it.trim() == layer }
        } catch (_: Exception) {
            false
        }
        if (!has) {
            val r = run(ctx, "add", layer)
            if (r.code != 0) Log.w(TAG, "snapshot store add failed: ${r.err.ifEmpty { r.out }}")
        }
        // Match the retention default to KEEP.
        val keepFile = File(store, "keep")
        try {
            if (!keepFile.isFile) keepFile.writeText("$KEEP\n")
        } catch (_: Exception) {
        }
    }

    fun keepCount(ctx: Context): Int {
        return try {
            val f = File(storeDir(ctx), "keep")
            if (f.isFile) f.readText().trim().toIntOrNull()?.coerceIn(1, 50) ?: KEEP else KEEP
        } catch (_: Exception) {
            KEEP
        }
    }

    fun setKeep(ctx: Context, n: Int): String {
        val k = n.coerceIn(1, 50)
        ensureStore(ctx)
        try {
            storeDir(ctx).mkdirs()
            File(storeDir(ctx), "keep").writeText("$k\n")
        } catch (e: Exception) {
            return "err: could not save snapshot keep: ${e.message}"
        }
        prune(ctx)
        return "ok: snapshot keep=$k"
    }

    /** Fingerprint of editable layer contents (excludes transient revision). */
    fun fingerprint(ctx: Context): String {
        return try {
            val base = EditableLayer.dir(ctx)
            val md = MessageDigest.getInstance("SHA-256")
            val files = ArrayList<File>()
            fun walk(f: File) {
                if (f.name == ".revision") return
                if (f.isDirectory) {
                    f.listFiles()?.sortedBy { it.name }?.forEach { walk(it) }
                } else if (f.isFile) {
                    files.add(f)
                }
            }
            walk(base)
            for (f in files) {
                val rel = f.absolutePath.removePrefix(base.absolutePath)
                md.update(rel.toByteArray(Charsets.UTF_8))
                md.update(0)
                md.update(f.readBytes())
                md.update(0)
            }
            md.digest().joinToString("") { "%02x".format(it) }
        } catch (_: Exception) {
            ""
        }
    }

    private fun lastGoodFpFile(ctx: Context) = File(storeDir(ctx), LAST_GOOD_FP)
    private fun lastGoodIdFile(ctx: Context) = File(storeDir(ctx), LAST_GOOD_ID)
    private fun lastHealFile(ctx: Context) = File(storeDir(ctx), LAST_HEAL)

    private fun markGood(ctx: Context, id: String) {
        try {
            storeDir(ctx).mkdirs()
            val fp = fingerprint(ctx)
            if (fp.isNotEmpty()) lastGoodFpFile(ctx).writeText(fp)
            lastGoodIdFile(ctx).writeText(id)
        } catch (_: Exception) {
        }
    }

    fun lastGoodId(ctx: Context): String =
        try {
            lastGoodIdFile(ctx).takeIf { it.isFile }?.readText()?.trim().orEmpty()
        } catch (_: Exception) {
            ""
        }

    fun recordHeal(ctx: Context, reason: String, restoredId: String) {
        try {
            storeDir(ctx).mkdirs()
            val line = "time=${System.currentTimeMillis() / 1000}\n" +
                "restored=${restoredId.replace('\n', ' ')}\n" +
                "reason=${reason.replace('\n', ' ').take(400)}\n"
            lastHealFile(ctx).writeText(line)
        } catch (_: Exception) {
        }
    }

    fun lastHeal(ctx: Context): String {
        return try {
            val f = lastHealFile(ctx)
            if (!f.isFile) return "none"
            val map = HashMap<String, String>()
            for (l in f.readLines()) {
                val i = l.indexOf('=')
                if (i > 0) map[l.substring(0, i)] = l.substring(i + 1)
            }
            val id = map["restored"].orEmpty().ifEmpty { "?" }
            val why = map["reason"].orEmpty().ifEmpty { "broken layer" }
            "restored ${id.take(24)} ($why)"
        } catch (_: Exception) {
            "none"
        }
    }

    fun list(ctx: Context): List<Info> {
        val dir = File(storeDir(ctx), "snapshots")
        val out = ArrayList<Info>()
        try {
            dir.listFiles()
                ?.filter { it.isFile && it.name.endsWith(".manifest") }
                ?.forEach { f ->
                    try {
                        val id = f.name.removeSuffix(".manifest")
                        var time = 0L
                        var label = ""
                        var logical = 0L
                        var files = 0
                        for (line in f.readLines()) {
                            val p = line.split('\t')
                            when (p.firstOrNull()) {
                                "time" -> time = p.getOrNull(1)?.toLongOrNull() ?: 0L
                                "label" -> label = p.getOrNull(1).orEmpty()
                                "logical" -> logical = p.getOrNull(1)?.toLongOrNull() ?: 0L
                                "entry" -> if (p.getOrNull(1) == "f") files++
                            }
                        }
                        out.add(Info(id, time, label, logical, files))
                    } catch (_: Exception) {
                    }
                }
        } catch (_: Exception) {
        }
        out.sortBy { it.id }
        return out
    }

    private fun parseSnapshotId(output: String): String {
        val marker = "ok: snapshot "
        val i = output.indexOf(marker)
        if (i < 0) return ""
        return output.substring(i + marker.length).trim().split(Regex("\\s+")).firstOrNull().orEmpty()
    }

    /** Take a snapshot now. Returns a short status line. */
    fun take(ctx: Context, label: String): String {
        ensureStore(ctx)
        val clean = label.replace('\n', ' ').replace('\r', ' ').trim().take(80)
        val r = run(ctx, "snapshot", clean.ifEmpty { "manual" })
        if (r.code != 0) {
            return "err: snapshot failed: ${r.err.ifEmpty { r.out.ifEmpty { "unknown error" } }}"
        }
        val id = parseSnapshotId(r.out)
        if (id.isEmpty()) {
            return "err: snapshot failed: ${r.out.ifEmpty { "no snapshot id" }}"
        }
        markGood(ctx, id)
        prune(ctx)
        return "ok: snapshot ${id.take(18)} (${clean.ifEmpty { "manual" }}; ${list(ctx).size} saved)"
    }

    /** Take a snapshot only if the layer changed since the last good one. */
    fun takeIfChanged(ctx: Context, label: String): String {
        val fp = fingerprint(ctx)
        val old = try {
            lastGoodFpFile(ctx).takeIf { it.isFile }?.readText()?.trim().orEmpty()
        } catch (_: Exception) {
            ""
        }
        if (fp.isNotEmpty() && fp == old) return "unchanged"
        return take(ctx, label)
    }

    fun prune(ctx: Context) {
        val keep = keepCount(ctx)
        run(ctx, "prune", "--keep", keep.toString())
    }

    fun restore(ctx: Context, which: String = "latest"): String {
        ensureStore(ctx)
        val target = if (which.isBlank() || which == "latest") {
            val snaps = list(ctx)
            snaps.lastOrNull()?.id ?: return "err: no snapshot to restore"
        } else {
            if (!Regex("[A-Za-z0-9._-]{1,80}").matches(which)) {
                return "err: bad snapshot id"
            }
            if (list(ctx).none { it.id == which }) return "err: no snapshot: $which"
            which
        }
        val r = run(ctx, "restore", target, "--no-state", timeoutSec = 30)
        if (r.code != 0) {
            return "err: restore failed: ${r.err.ifEmpty { r.out.ifEmpty { "unknown error" } }}"
        }
        markGood(ctx, target)
        return "ok: restored snapshot ${target.take(18)}"
    }

    fun statusLine(ctx: Context): String {
        val snaps = list(ctx)
        val store = storeDir(ctx)
        var bytes = 0L
        fun size(f: File) {
            if (f.isDirectory) f.listFiles()?.forEach { size(it) }
            else if (f.isFile) bytes += f.length()
        }
        size(store)
        val latest = snaps.lastOrNull()
        val latestDesc = if (latest == null) "none" else "${latest.id.take(18)} (${latest.label})"
        return "snapshots=${snaps.size} latest=$latestDesc size=${human(bytes)} keep=${keepCount(ctx)} " +
            "last-heal=${lastHeal(ctx)}"
    }

    fun listLine(ctx: Context): String {
        val snaps = list(ctx)
        if (snaps.isEmpty()) return "ok: no snapshots (use: x5 snapshot take [label])"
        val parts = snaps.takeLast(8).map { s ->
            "${s.id.take(18)}[${s.label};${s.files}f;${human(s.logical)}]"
        }
        return "ok: snapshots=${snaps.size}: ${parts.joinToString(" ")}"
    }

    fun summaryLine(ctx: Context): String {
        val snaps = list(ctx)
        val last = snaps.lastOrNull()
        return if (last == null) "sh 0" else "sh ${snaps.size} ${last.label.take(10)}"
    }

    fun detail(ctx: Context): String {
        return statusLine(ctx) + " · store=" + storeDir(ctx).absolutePath
    }

    private fun human(n: Long): String = when {
        n < 1024 -> "$n B"
        n < 1024 * 1024 -> String.format("%.1fK", n / 1024.0)
        else -> String.format("%.2fM", n / (1024.0 * 1024.0))
    }
}
