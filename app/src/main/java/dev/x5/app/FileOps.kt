package dev.x5.app

import android.content.Context
import java.io.File

/**
 * Shared file operations bridge calling the native Rust binary (`libx5fm.so --op`)
 * backed by `rust/x5-fs`, so the Kotlin GUI panel and Rust TUI file manager share
 * the exact same file semantics with zero duplicated logic.
 */
object FileOps {
    data class Entry(
        val name: String,
        val isDir: Boolean,
        val isSymlink: Boolean,
        val size: Long,
        val mtime: Long
    )

    data class OpResult(val ok: Boolean, val output: String)

    private fun fmBin(context: Context): File =
        File(context.applicationInfo.nativeLibraryDir, "libx5fm.so")

    private fun unescapeTsv(s: String): String {
        if (!s.contains('\\')) return s
        val sb = StringBuilder(s.length)
        var i = 0
        while (i < s.length) {
            val c = s[i]
            if (c == '\\' && i + 1 < s.length) {
                when (s[i + 1]) {
                    '\\' -> sb.append('\\')
                    't' -> sb.append('\t')
                    'n' -> sb.append('\n')
                    'r' -> sb.append('\r')
                    else -> sb.append(s[i + 1])
                }
                i += 2
            } else {
                sb.append(c)
                i++
            }
        }
        return sb.toString()
    }

    private fun exec(context: Context, vararg args: String): OpResult {
        val bin = fmBin(context)
        if (!bin.exists() || !bin.canExecute()) {
            return OpResult(false, "x5fm binary unavailable")
        }
        return try {
            val cmd = ArrayList<String>(args.size + 2)
            cmd.add(bin.absolutePath)
            cmd.add("--op")
            cmd.addAll(args)
            val pb = ProcessBuilder(cmd)
            pb.redirectErrorStream(false)
            val p = pb.start()
            val out = p.inputStream.bufferedReader(Charsets.UTF_8).readText()
            val err = p.errorStream.bufferedReader(Charsets.UTF_8).readText()
            val code = p.waitFor()
            if (code == 0) {
                OpResult(true, out)
            } else {
                OpResult(false, err.trim().ifEmpty { "op failed ($code)" })
            }
        } catch (e: Exception) {
            OpResult(false, e.message ?: e.javaClass.simpleName)
        }
    }

    fun listDir(context: Context, dir: String, showHidden: Boolean): Pair<List<Entry>, String?> {
        val res = exec(context, "list", dir, if (showHidden) "1" else "0")
        if (!res.ok) return emptyList<Entry>() to res.output
        val items = ArrayList<Entry>()
        for (line in res.output.lineSequence()) {
            if (line.isEmpty()) continue
            val parts = line.split('\t', limit = 4)
            if (parts.size < 4) continue
            val kind = parts[0]
            val size = parts[1].toLongOrNull() ?: 0L
            val mtime = parts[2].toLongOrNull() ?: 0L
            val name = unescapeTsv(parts[3])
            items.add(
                Entry(
                    name = name,
                    isDir = kind == "d",
                    isSymlink = kind == "l",
                    size = size,
                    mtime = mtime
                )
            )
        }
        return items to null
    }

    fun mkdir(context: Context, parent: String, name: String): OpResult =
        exec(context, "mkdir", parent, name)

    fun copy(context: Context, src: String, dstDir: String, newName: String? = null): OpResult =
        if (newName.isNullOrBlank()) {
            exec(context, "copy", src, dstDir)
        } else {
            exec(context, "copy", src, dstDir, newName)
        }

    fun move(context: Context, src: String, dstDir: String, newName: String? = null): OpResult =
        if (newName.isNullOrBlank()) {
            exec(context, "move", src, dstDir)
        } else {
            exec(context, "move", src, dstDir, newName)
        }

    fun rename(context: Context, src: String, newName: String): OpResult =
        exec(context, "rename", src, newName)

    fun delete(context: Context, path: String): OpResult =
        exec(context, "delete", path)

    fun formatSize(bytes: Long): String = when {
        bytes < 1024 -> "$bytes B"
        bytes < 1024 * 1024 -> String.format("%.1f K", bytes / 1024.0)
        bytes < 1024L * 1024 * 1024 -> String.format("%.1f M", bytes / (1024.0 * 1024.0))
        else -> String.format("%.1f G", bytes / (1024.0 * 1024.0 * 1024.0))
    }
}
