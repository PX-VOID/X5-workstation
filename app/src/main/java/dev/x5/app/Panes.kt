package dev.x5.app

import android.content.Context
import android.view.View
import android.widget.LinearLayout

/** One tiled item: a terminal running the Rust shell or a browser view. */
abstract class Pane(val kind: String) {
    abstract val view: View
    abstract fun destroy()
    open fun requestViewFocus() {
        view.requestFocus()
    }
    open fun showSoftKeyboard() {}
    open fun stateUrl(): String? = null
    open fun stateUrls(): List<String>? = null
    open fun stateActiveTab(): Int = 0
    open fun statePath(): String? = null
    open fun setActive(active: Boolean) {}
    open fun onTrimMemory(level: Int) {}
    open fun onStoragePermissionChanged() {}
    /** Re-apply editable-layer theme/config to a live pane. */
    open fun applyLayerConfig() {}
    open fun displayName(): String = kind
}

class TerminalPane(
    context: Context,
    ctlPort: Int,
    ctlToken: String,
    initialDir: String? = null
) : Pane("terminal") {
    val terminalView = TerminalView(context)
    private val initialDir: String? = initialDir
    private val process = ShellProcess(context, ctlPort, ctlToken, initialDir)
    override val view: View get() = terminalView

    var cols = 0
        private set
    var rows = 0
        private set
    var onGridChanged: (() -> Unit)? = null

    init {
        process.onOutput = { bytes -> terminalView.post { terminalView.feed(bytes) } }
        process.onExit = { code ->
            terminalView.post { terminalView.feedText("\r\n[x5 exited: $code]\r\n") }
        }
        terminalView.onInput = { bytes -> process.write(bytes) }
        terminalView.onReady = { c, r ->
            cols = c
            rows = r
            process.start(c, r)
            onGridChanged?.invoke()
        }
        terminalView.onResize = { c, r ->
            cols = c
            rows = r
            process.resize(c, r)
            onGridChanged?.invoke()
        }
    }

    override fun destroy() {
        process.stop()
    }

    override fun requestViewFocus() {
        terminalView.requestFocus()
    }

    override fun showSoftKeyboard() {
        terminalView.showKeyboard()
    }

    override fun statePath(): String? = process.currentCwd() ?: initialDir

    fun currentCwd(): String? = process.currentCwd() ?: initialDir

    fun historyLines(max: Int = 200): List<String> = process.historyLines(max)

    override fun applyLayerConfig() {
        terminalView.applyTheme()
    }

    fun seedHistory(lines: List<String>) = process.seedHistory(lines)

    override fun displayName(): String =
        if (cols > 0 && rows > 0) "term ${cols}x${rows}" else "term"
}
