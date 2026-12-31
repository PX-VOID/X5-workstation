package dev.x5.app

import android.content.Context
import java.io.File
import java.io.OutputStream

/**
 * Starts the native X5 shell supervisor (libx5sh.so) and bridges its raw
 * stdin/stdout to a TerminalView. The supervisor owns the PTY.
 */
class ShellProcess(
    context: Context,
    private val ctlPort: Int = 0,
    private val ctlToken: String = "",
    private val initialDir: String? = null
) {
    private val appContext = context.applicationContext
    private var process: Process? = null
    private var output: OutputStream? = null
    private var readerThread: Thread? = null
    private val initialDirFile: File? = initialDir?.let { File(it) }
    private val historyPath: File = run {
        val dir = File(appContext.filesDir, "history")
        dir.mkdirs()
        File(dir, "term-${java.util.UUID.randomUUID().toString().take(12)}")
    }
    @Volatile
    private var stopped = false

    var onOutput: ((ByteArray) -> Unit)? = null
    var onExit: ((Int) -> Unit)? = null

    fun start(cols: Int, rows: Int) {
        if (process != null) return
        val binDir = appContext.applicationInfo.nativeLibraryDir
        val shell = File(binDir, "libx5sh.so")
        val core = File(binDir, "libx5core.so")
        if (!shell.exists() || !shell.canExecute()) {
            onOutput?.invoke("x5: shell binary not runnable: ${shell.absolutePath}\r\n".toByteArray())
            return
        }

        val startDir = initialDir?.let { File(it) }?.takeIf { it.isDirectory && it.canRead() }
            ?: appContext.filesDir
        val builder = ProcessBuilder(shell.absolutePath)
        builder.directory(startDir)
        builder.redirectErrorStream(true)
        val env = builder.environment()
        applyNativeEnv(appContext, env, ctlPort, ctlToken)
        env["PWD"] = startDir.absolutePath
        env["X5_COLS"] = cols.toString()
        env["X5_ROWS"] = rows.toString()
        env["X5_HISTORY_FILE"] = historyPath.absolutePath

        val p = try {
            builder.start()
        } catch (e: Exception) {
            onOutput?.invoke("x5: cannot start shell: ${e.message}\r\n".toByteArray())
            return
        }
        process = p
        output = p.outputStream
        readerThread = Thread({ readLoop(p) }, "x5-shell-reader").apply {
            isDaemon = true
            start()
        }
    }

    private fun readLoop(p: Process) {
        val buf = ByteArray(8192)
        try {
            val input = p.inputStream
            while (!stopped) {
                val n = input.read(buf)
                if (n < 0) break
                if (n > 0) {
                    onOutput?.invoke(buf.copyOf(n))
                }
            }
        } catch (_: Exception) {
            // Process closed.
        }
        val code = try {
            p.waitFor()
        } catch (_: Exception) {
            -1
        }
        if (!stopped) {
            onExit?.invoke(code)
        }
    }

    @Synchronized
    fun write(bytes: ByteArray) {
        val out = output ?: return
        try {
            out.write(bytes)
            out.flush()
        } catch (_: Exception) {
            // Process is gone.
        }
    }

    fun writeString(s: String) {
        write(s.toByteArray(Charsets.UTF_8))
    }

    /** Supervisor PID, read via reflection on the Android Process impl. */
    fun supervisorPid(): Int {
        val p = process ?: return -1
        try {
            val m = p.javaClass.getMethod("pid")
            return (m.invoke(p) as Number).toInt()
        } catch (_: Exception) {
        }
        try {
            val f = p.javaClass.getDeclaredField("pid")
            f.isAccessible = true
            return (f.get(p) as Number).toInt()
        } catch (_: Exception) {
        }
        return -1
    }

    /** Child `x5sh --shell` PID, found through /proc children. */
    fun shellPid(): Int {
        val sup = supervisorPid()
        if (sup <= 0) return -1
        return try {
            val txt = File("/proc/$sup/task/$sup/children").readText().trim()
            txt.split(Regex("\\s+")).firstOrNull()?.toIntOrNull() ?: -1
        } catch (_: Exception) {
            -1
        }
    }

    /** Current working directory of the running shell, via /proc. */
    fun currentCwd(): String? {
        val sup = supervisorPid()
        if (sup <= 0) return initialDirFile?.absolutePath
        val child = shellPid()
        for (pid in listOf(child, sup)) {
            if (pid <= 0) continue
            try {
                val p = File("/proc/$pid/cwd").canonicalPath
                if (p.isNotEmpty() && File(p).isDirectory) return p
            } catch (_: Exception) {
            }
        }
        return initialDirFile?.absolutePath
    }

    fun historyLines(maxLines: Int = 200): List<String> {
        return try {
            val lines = historyPath.readLines(Charsets.UTF_8)
            if (lines.size <= maxLines) lines else lines.takeLast(maxLines)
        } catch (_: Exception) {
            emptyList()
        }
    }

    /** Seed shell history for a restored terminal pane (cap 200 lines). */
    fun seedHistory(lines: List<String>) {
        if (lines.isEmpty()) return
        try {
            val kept = if (lines.size <= 200) lines else lines.takeLast(200)
            historyPath.writeText(kept.joinToString("\n") + "\n")
        } catch (_: Exception) {
        }
    }

    /** Send a window size update to the PTY supervisor (control sequence). */
    fun resize(cols: Int, rows: Int) {
        writeString("\u001b]9002;$cols;$rows\u0007")
    }

    companion object {
        /** Shared environment for native X5 children (shell, agent supervisor, backup). */
        fun applyNativeEnv(
            appContext: Context,
            env: MutableMap<String, String>,
            ctlPort: Int = 0,
            ctlToken: String = ""
        ) {
            val binDir = appContext.applicationInfo.nativeLibraryDir
            env["HOME"] = appContext.filesDir.absolutePath
            env["TERM"] = env["TERM"] ?: "xterm-256color"
            env["X5_CORE_BIN"] = File(binDir, "libx5core.so").absolutePath
            env["X5_FM_BIN"] = File(binDir, "libx5fm.so").absolutePath
            env["X5_BACKUP_BIN"] = File(binDir, "libx5backup.so").absolutePath
            env["X5_AGENT_BIN"] = File(binDir, "libx5agent.so").absolutePath
            env["X5_LINUX_BIN"] = File(binDir, "libx5linux.so").absolutePath
            env["X5_PROOT_BIN"] = File(binDir, "libx5proot.so").absolutePath
            env["X5_PROOT_LOADER"] = File(binDir, "libx5proot-loader.so").absolutePath
            env["X5_ROOTFS"] = LinuxRuntime.rootfsDir(appContext).absolutePath
            env["X5_LINUX_HOME"] = LinuxRuntime.homeDir(appContext).absolutePath
            env["X5_AGENT_HOME"] = File(LinuxRuntime.homeDir(appContext), ".x5/agents").absolutePath
            env["X5_HARNESS_HOME"] = File(LinuxRuntime.homeDir(appContext), ".x5/harnesses").absolutePath
            val layerDir = File(LinuxRuntime.homeDir(appContext), ".x5/layer")
            env["X5_LAYER_DIR"] = layerDir.absolutePath
            env["X5_BASE_LOCKED"] = "1"
            env["X5_PROOT_TMP"] = LinuxRuntime.tmpDir(appContext).absolutePath
            env["X5_HOME"] = appContext.filesDir.absolutePath
            env["X5_STORAGE"] = StorageAccess.sharedStorageRoot().absolutePath
            env["X5_DOWNLOADS"] = StorageAccess.downloadsDir().absolutePath
            if (ctlPort > 0) {
                env["X5_CTL_PORT"] = ctlPort.toString()
                env["X5_CTL_TOKEN"] = ctlToken
            }
            env["PATH"] = File(layerDir, "bin").absolutePath +
                ":/system/bin:/system/xbin:/product/bin:/vendor/bin"
            env["LANG"] = "C.UTF-8"
        }
    }

    fun stop() {
        stopped = true
        try {
            output?.close()
        } catch (_: Exception) {
        }
        try {
            process?.destroy()
        } catch (_: Exception) {
        }
        process = null
        output = null
    }
}
