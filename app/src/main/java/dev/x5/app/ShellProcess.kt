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
        env["HOME"] = appContext.filesDir.absolutePath
        env["PWD"] = startDir.absolutePath
        env["TERM"] = "xterm-256color"
        env["X5_COLS"] = cols.toString()
        env["X5_ROWS"] = rows.toString()
        env["X5_CORE_BIN"] = core.absolutePath
        env["X5_TUI_BIN"] = File(binDir, "libx5tuitest.so").absolutePath
        env["X5_FM_BIN"] = File(binDir, "libx5fm.so").absolutePath
        env["X5_LINUX_BIN"] = File(binDir, "libx5linux.so").absolutePath
        env["X5_PROOT_BIN"] = File(binDir, "libx5proot.so").absolutePath
        env["X5_PROOT_LOADER"] = File(binDir, "libx5proot-loader.so").absolutePath
        env["X5_ROOTFS"] = LinuxRuntime.rootfsDir(appContext).absolutePath
        env["X5_LINUX_HOME"] = LinuxRuntime.homeDir(appContext).absolutePath
        env["X5_PROOT_TMP"] = LinuxRuntime.tmpDir(appContext).absolutePath
        env["X5_HOME"] = appContext.filesDir.absolutePath
        env["X5_STORAGE"] = StorageAccess.sharedStorageRoot().absolutePath
        env["X5_DOWNLOADS"] = StorageAccess.downloadsDir().absolutePath
        if (ctlPort > 0) {
            env["X5_CTL_PORT"] = ctlPort.toString()
            env["X5_CTL_TOKEN"] = ctlToken
        }
        env["PATH"] = "/system/bin:/system/xbin:/product/bin:/vendor/bin"
        env["LANG"] = "C.UTF-8"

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

    /** Send a window size update to the PTY supervisor (control sequence). */
    fun resize(cols: Int, rows: Int) {
        writeString("\u001b]9002;$cols;$rows\u0007")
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
