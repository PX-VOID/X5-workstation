package dev.x5.app

import android.app.Activity
import android.app.UiModeManager
import android.content.Context
import android.content.Intent
import android.content.res.Configuration
import android.graphics.Color
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.text.InputType
import android.text.TextUtils
import android.util.Log
import android.util.TypedValue
import android.view.Gravity
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup
import android.view.WindowInsetsController
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import android.webkit.CookieManager
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.util.UUID
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit

class MainActivity : Activity() {
    private class Workspace(val container: PaneContainer)

    private val workspaces = ArrayList<Workspace>()
    private var active = -1

    private lateinit var rootLayout: LinearLayout
    private lateinit var topBarView: LinearLayout
    private lateinit var chipsRow: LinearLayout
    private lateinit var statusText: TextView
    private lateinit var contentHost: FrameLayout
    private lateinit var launcherBar: LinearLayout
    private lateinit var launcherPrompt: TextView
    private lateinit var launcherInput: EditText
    private val barButtons = ArrayList<TextView>()
    private var launcherOpen = false
    private var lastLayerLayoutRaw: String? = null

    private var ctlServer: ControlServer? = null
    private var ctlPort = 0
    private var ctlToken = ""
    private var restoring = false
    private var resumed = false
    private var pendingChooserPane: BrowserPane? = null
    private var bootHealNotice: String? = null

    private val statusHandler = Handler(Looper.getMainLooper())
    private var noticeUntil = 0L
    private val statusUpdateRunnable = Runnable { updateStatusText() }
    private val statusPollRunnable = object : Runnable {
        override fun run() {
            updateStatusText()
            if (resumed) statusHandler.postDelayed(this, 2000)
        }
    }

    override fun attachBaseContext(newBase: Context) {
        // Always resolve night-mode resources and dark system widgets even
        // when the device/ROM is in light mode.
        val config = Configuration(newBase.resources.configuration)
        config.uiMode = (config.uiMode and Configuration.UI_MODE_NIGHT_MASK.inv()) or
            Configuration.UI_MODE_NIGHT_YES
        super.attachBaseContext(newBase.createConfigurationContext(config))
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            try {
                val ui = newBase.applicationContext
                    .getSystemService(Context.UI_MODE_SERVICE) as? UiModeManager
                ui?.setApplicationNightMode(UiModeManager.MODE_NIGHT_YES)
            } catch (_: Exception) {
            }
        }
    }

    private fun forceDarkChrome() {
        val bg = TerminalView.BG_COLOR
        window.statusBarColor = bg
        window.navigationBarColor = bg
        window.decorView.setBackgroundColor(bg)
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            window.insetsController?.setSystemBarsAppearance(
                0,
                WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS or
                    WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS
            )
        } else {
            @Suppress("DEPRECATION")
            var flags = window.decorView.systemUiVisibility
            @Suppress("DEPRECATION")
            flags = flags and View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR.inv()
            @Suppress("DEPRECATION")
            flags = flags and View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR.inv()
            @Suppress("DEPRECATION")
            window.decorView.systemUiVisibility = flags
        }
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            window.setStatusBarContrastEnforced(false)
            window.setNavigationBarContrastEnforced(false)
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        EditableLayer.ensure(applicationContext)
        var layerErrors = EditableLayer.reload(applicationContext)
        var health = EditableLayer.healthErrors(applicationContext, layerErrors)
        val baseBad = health.any { it.startsWith("base ") }
        if (health.isNotEmpty() && !baseBad) {
            val reason = health.joinToString("; ")
            val lastGood = Snapshots.lastGoodId(applicationContext)
            val hasSnap = lastGood.isNotEmpty() || Snapshots.list(applicationContext).isNotEmpty()
            var restoredId = ""
            if (hasSnap) {
                val which = lastGood.ifEmpty { "latest" }
                val rr = Snapshots.restore(applicationContext, which)
                if (rr.startsWith("ok:")) {
                    restoredId = which
                    layerErrors = EditableLayer.reload(applicationContext)
                    health = EditableLayer.healthErrors(applicationContext, layerErrors)
                }
            }
            if (health.isNotEmpty()) {
                EditableLayer.repairConfigDefaults(applicationContext)
                layerErrors = EditableLayer.reload(applicationContext)
                health = EditableLayer.healthErrors(applicationContext, layerErrors)
                restoredId = "defaults"
            }
            if (health.isEmpty()) {
                Snapshots.recordHeal(applicationContext, reason, restoredId)
                bootHealNotice = "self-heal: restored $restoredId (${reason.take(80)})"
            }
        }
        if (health.isNotEmpty()) {
            Log.w("X5", "layer health: ${health.joinToString("; ")}")
        } else if (!baseBad) {
            val snap = Snapshots.takeIfChanged(applicationContext, "boot")
            if (snap.startsWith("err:")) Log.w("X5", "boot snapshot: $snap")
        }
        forceDarkChrome()

        LinuxRuntime.ensureExtractedAsync(applicationContext)

        ctlToken = UUID.randomUUID().toString().replace("-", "")
        val server = ControlServer { line -> handleControlLine(line) }
        ctlPort = server.start()
        ctlServer = server

        buildUi()
        restoring = true
        val restored = try {
            restoreLayout()
        } finally {
            restoring = false
        }
        if (!restored) {
            createDefaultWorkspace()
        }
        bootHealNotice?.let { showNotice(it) }
        if (!Onboarding.isDone(this)) {
            window.decorView.postDelayed({
                if (!isFinishing && !Onboarding.isDone(this)) Onboarding.showSetup(this)
            }, 300)
        }
        resumeAgentTasksAsync()
        Log.i(
            "X5",
            "MainActivity created at uptime=${SystemClock.uptimeMillis()}ms " +
                "ctlPort=$ctlPort workspaces=${workspaces.size} active=$active"
        )
    }

    private fun dp(v: Int): Int =
        (v * resources.displayMetrics.density + 0.5f).toInt()

    private fun hasHardwareKeyboard(): Boolean =
        resources.configuration.keyboard != Configuration.KEYBOARD_NOKEYS

    private fun activeWorkspace(): Workspace? = workspaces.getOrNull(active)

    // ------------------------- UI construction -------------------------

    private fun buildUi() {
        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Theme.bg)
            fitsSystemWindows = true
        }
        rootLayout = root

        val topBar = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(Theme.panel)
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
            )
        }
        val row = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(36)
            )
        }
        val logo = ImageView(this).apply {
            setImageResource(R.drawable.x5_logo)
            contentDescription = "X5"
            scaleType = ImageView.ScaleType.FIT_CENTER
            setPadding(dp(5), dp(3), dp(5), dp(3))
            layoutParams = LinearLayout.LayoutParams(dp(30), dp(30))
        }
        row.addView(logo)
        val chipsScroll = HorizontalScrollView(this).apply {
            isHorizontalScrollBarEnabled = false
            layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.MATCH_PARENT, 1f)
        }
        chipsRow = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }
        chipsScroll.addView(
            chipsRow,
            FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.MATCH_PARENT
            )
        )
        row.addView(chipsScroll)

        fun addBarButton(
            label: String,
            desc: String,
            onLong: (() -> Unit)? = null,
            action: () -> Unit
        ) {
            val tv = TextView(this).apply {
                text = label
                contentDescription = desc
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 13f)
                setTextColor(Theme.fg)
                setPadding(dp(7), dp(6), dp(7), dp(6))
                isFocusable = false
                isClickable = true
                setBackgroundColor(Theme.panel)
                setOnClickListener { action() }
                if (onLong != null) {
                    isLongClickable = true
                    setOnLongClickListener {
                        onLong()
                        true
                    }
                }
            }
            barButtons.add(tv)
            row.addView(tv)
        }
        // Touch-secondary buttons; all actions also have keyboard shortcuts.
        addBarButton("+", "New workspace") { newWorkspace() }
        addBarButton("T+", "Split terminal right") { splitFocused(Dir.RIGHT, "terminal") }
        addBarButton("B+", "Split browser right") { splitFocused(Dir.RIGHT, "browser", null) }
        addBarButton("F+", "Split file manager right") { splitFocused(Dir.RIGHT, "files", null) }
        addBarButton("×", "Close pane") { closeFocused() }
        addBarButton("BK", "Backup status") { showNotice(backupStatusDetail()) }
        addBarButton("AG", "Agent task status") { showNotice(agentStatusDetail()) }
        addBarButton("LY", "Reload editable layer") {
            val r = reloadLayerInternal()
            showNotice(r.removePrefix("ok: "))
        }
        addBarButton("SN", "Take snapshot (long-press: status)",
            onLong = { showNotice(Snapshots.detail(this)) }) {
            val r = snapshotTakeInternal("manual")
            showNotice(r.removePrefix("ok: ").removePrefix("err: "))
        }
        addBarButton("?", "Quick guide and setup") { Onboarding.showGuide(this) }
        addBarButton(":", "Command launcher") { openLauncher(showIme = true) }

        topBarView = topBar
        topBar.addView(row)
        statusText = TextView(this).apply {
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 10f)
            setTextColor(Theme.muted)
            setPadding(dp(8), dp(1), dp(8), dp(3))
            maxLines = 1
            ellipsize = TextUtils.TruncateAt.END
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
            )
        }
        topBar.addView(statusText)
        root.addView(topBar)

        contentHost = FrameLayout(this).apply {
            setBackgroundColor(Theme.bg)
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f
            )
        }

        launcherBar = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setBackgroundColor(Theme.raised)
            setPadding(dp(8), dp(4), dp(8), dp(4))
            visibility = View.GONE
            elevation = dp(4).toFloat()
            layoutParams = FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.WRAP_CONTENT,
                Gravity.TOP
            )
        }
        val prompt = TextView(this).apply {
            text = ":"
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 14f)
            setTextColor(Theme.accent)
            setPadding(0, 0, dp(6), 0)
            isFocusable = false
        }
        launcherPrompt = prompt
        launcherInput = EditText(this).apply {
            setSingleLine(true)
            hint = "term | browser URL | files [path] | tab [URL] | split dir [term|web|fm] | focus/resize/move | close | ws N|new"
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f)
            setTextColor(Theme.fg)
            setHintTextColor(Theme.muted)
            setHighlightColor(Theme.selection)
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
            imeOptions = EditorInfo.IME_ACTION_GO
            setBackgroundColor(Theme.bg)
            setPadding(dp(6), dp(4), dp(6), dp(4))
            isFocusable = true
            isFocusableInTouchMode = true
            setOnEditorActionListener { _, actionId, ev ->
                if (actionId == EditorInfo.IME_ACTION_GO ||
                    (ev != null && ev.action == KeyEvent.ACTION_DOWN &&
                        (ev.keyCode == KeyEvent.KEYCODE_ENTER ||
                            ev.keyCode == KeyEvent.KEYCODE_NUMPAD_ENTER))
                ) {
                    executeLauncher()
                    true
                } else {
                    false
                }
            }
        }
        launcherBar.addView(prompt)
        launcherBar.addView(
            launcherInput,
            LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f)
        )
        contentHost.addView(launcherBar)
        root.addView(contentHost)
        setContentView(root)
    }

    private fun createPane(
        kind: String,
        url: String?,
        urls: List<String?>? = null,
        activeTab: Int = 0,
        path: String? = null
    ): Pane {
        val pane = when (kind) {
            "browser" -> {
                val initial = urls ?: if (url.isNullOrBlank()) emptyList() else listOf(url)
                BrowserPane(this, initial, activeTab)
            }
            "files" -> FileManagerPane(this, path)
            else -> TerminalPane(this, ctlPort, ctlToken, path)
        }
        when (pane) {
            is TerminalPane -> pane.onGridChanged = { postStatusUpdate() }
            is BrowserPane -> pane.onStateChanged = { saveLayout() }
            is FileManagerPane -> pane.onStateChanged = {
                saveLayout()
                postStatusUpdate()
            }
        }
        return pane
    }

    private fun updatePaneActiveState() {
        for ((i, ws) in workspaces.withIndex()) {
            val on = resumed && i == active
            for (p in Layout.leaves(ws.container.root)) p.setActive(on)
        }
    }

    private fun addWorkspace(root: LayoutNode, focusIndex: Int = 0): Workspace {
        var wsRef: Workspace? = null
        val container = PaneContainer(
            this,
            root,
            onTapFocus = { pane -> wsRef?.let { focusPane(it, pane) } },
            onLayoutCommitted = { saveLayout() }
        )
        val ws = Workspace(container)
        wsRef = ws
        val panes = Layout.leaves(root)
        val target = panes.getOrNull(focusIndex.coerceIn(0, maxOf(0, panes.size - 1)))
            ?: panes.firstOrNull()
        container.setFocusedPane(target)
        container.visibility = View.GONE
        contentHost.addView(
            container,
            FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT,
                ViewGroup.LayoutParams.MATCH_PARENT
            )
        )
        workspaces.add(ws)
        return ws
    }

    private fun createDefaultWorkspace() {
        val pane = createPane("terminal", null)
        addWorkspace(LayoutNode.Leaf(pane), 0)
        active = workspaces.size - 1
        activateWorkspace(active, requestView = true, persist = false)
        rebuildChips()
        saveLayout()
    }

    private fun activateWorkspace(
        index: Int,
        requestView: Boolean = true,
        showIme: Boolean = false,
        persist: Boolean = true
    ) {
        val ws = workspaces.getOrNull(index) ?: return
        active = index
        for ((i, w) in workspaces.withIndex()) {
            w.container.visibility = if (i == index) View.VISIBLE else View.GONE
        }
        ws.container.requestLayout()
        updatePaneActiveState()
        val pane = ws.container.focusedPane
            ?: Layout.leaves(ws.container.root).firstOrNull()
        if (pane != null) {
            focusPane(ws, pane, requestView = requestView, showIme = showIme, persist = persist)
        }
        rebuildChips()
        postStatusUpdate()
        if (persist) saveLayout()
    }

    private fun scheduleSoftKeyboard(ws: Workspace, pane: Pane) {
        pane.view.postDelayed({
            if (workspaces.getOrNull(active) === ws &&
                ws.container.focusedPane === pane &&
                !launcherOpen
            ) {
                pane.showSoftKeyboard()
            }
        }, 300)
    }

    private fun focusPane(
        ws: Workspace,
        pane: Pane,
        requestView: Boolean = false,
        showIme: Boolean = false,
        persist: Boolean = true
    ) {
        if (workspaces.getOrNull(active) !== ws) return
        ws.container.setFocusedPane(pane)
        if (requestView) pane.requestViewFocus()
        if (showIme) scheduleSoftKeyboard(ws, pane)
        postStatusUpdate()
        if (persist) saveLayout()
    }

    private fun rebuildChips() {
        chipsRow.removeAllViews()
        for ((i, ws) in workspaces.withIndex()) {
            val leaves = Layout.leaves(ws.container.root)
            val kinds = leaves.map { it.kind }.toSet()
            val base = when {
                kinds.size > 1 -> "mix"
                kinds.firstOrNull() == "browser" -> "web"
                kinds.firstOrNull() == "files" -> "fm"
                else -> "sh"
            }
            val label = if (leaves.size > 1) "${i + 1} $base ${leaves.size}p" else "${i + 1} $base"
            val tv = TextView(this).apply {
                text = label
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f)
                setTextColor(if (i == active) Theme.fg else Theme.muted)
                setBackgroundColor(
                    if (i == active) Theme.border else Theme.panel
                )
                setPadding(dp(10), dp(7), dp(10), dp(7))
                isFocusable = false
                isClickable = true
                setOnClickListener {
                    activateWorkspace(i, requestView = true)
                }
                setOnLongClickListener {
                    removeWorkspaceAt(i)
                    true
                }
            }
            chipsRow.addView(tv)
        }
    }

    private fun postStatusUpdate() {
        statusHandler.removeCallbacks(statusUpdateRunnable)
        statusHandler.post(statusUpdateRunnable)
    }

    private fun updateStatusText() {
        if (SystemClock.uptimeMillis() < noticeUntil) return
        val ws = workspaces.getOrNull(active) ?: return
        val leaves = Layout.leaves(ws.container.root)
        val focus = ws.container.focusedPane
        val text = "ws ${active + 1}/${workspaces.size}  panes ${leaves.size}  " +
            "focus ${focus?.displayName() ?: "none"}  ·  ${Snapshots.summaryLine(this)}  ·  " +
            "${backupStatusSummary()}  ·  ${agentStatusSummary()}"
        if (statusText.text.toString() != text) {
            statusText.text = text
        }
    }

    private fun backupStatusFile(): File = File(filesDir, "x5-backup/local/status")

    private fun backupStatusMap(): Map<String, String> {
        val out = HashMap<String, String>()
        try {
            val f = backupStatusFile()
            if (!f.isFile) return out
            for (line in f.readLines()) {
                val i = line.indexOf('=')
                if (i > 0) out[line.substring(0, i)] = line.substring(i + 1)
            }
        } catch (_: Exception) {
        }
        return out
    }

    private fun humanBytes(n: Long): String = when {
        n < 1024 -> "$n B"
        n < 1024 * 1024 -> String.format("%.1fK", n / 1024.0)
        n < 1024L * 1024 * 1024 -> String.format("%.2fM", n / (1024.0 * 1024.0))
        else -> String.format("%.2fG", n / (1024.0 * 1024.0 * 1024.0))
    }

    private fun backupStatusSummary(): String {
        val m = backupStatusMap()
        if (m.isEmpty()) return "bk none"
        val snaps = m["snapshots"] ?: "0"
        val bytes = m["bytes"]?.toLongOrNull() ?: 0L
        val sync = when {
            (m["last_sync"] ?: "never").startsWith("error") -> "sync err"
            m["last_sync"] == "ok" -> "sync ok"
            m["last_sync"]?.startsWith("local") == true -> "local"
            else -> "sync never"
        }
        return "bk $snaps snap ${humanBytes(bytes)} $sync"
    }

    private fun backupStatusDetail(): String {
        val m = backupStatusMap()
        if (m.isEmpty()) return "Backup: not initialized (run: backup add <path>; backup snapshot)"
        val latest = m["latest"].orEmpty().ifEmpty { "none" }
        val snaps = m["snapshots"] ?: "0"
        val bytes = humanBytes(m["bytes"]?.toLongOrNull() ?: 0L)
        val logical = humanBytes(m["logical"]?.toLongOrNull() ?: 0L)
        val sync = m["last_sync"] ?: "never"
        val remote = m["remote"].orEmpty().ifEmpty { "(none)" }
        return "Backup: $snaps snaps · latest $latest · $bytes stored / $logical logical · sync $sync · remote $remote"
    }

    // ------------------------- Phase 8 agents -------------------------

    private fun agentTasks(): List<JSONObject> {
        val dir = File(LinuxRuntime.homeDir(this), ".x5/agents")
        val out = ArrayList<JSONObject>()
        try {
            dir.listFiles()
                ?.filter { it.isFile && it.name.endsWith(".json") && it.length() <= 256L * 1024 }
                ?.forEach { f ->
                    try {
                        out.add(JSONObject(f.readText()))
                    } catch (_: Exception) {
                    }
                }
        } catch (_: Exception) {
        }
        out.sortByDescending { it.optLong("updated", 0L) }
        return out
    }

    private fun agentTaskAlive(o: JSONObject): Boolean {
        val status = o.optString("status", "")
        if (status != "running" && status != "queued") return false
        val sup = o.optInt("supervisor_pid", 0)
        val child = o.optInt("child_pid", 0)
        return (sup > 0 && File("/proc/$sup").exists()) ||
            (child > 0 && File("/proc/$child").exists())
    }

    private fun agentStatusSummary(): String {
        val tasks = agentTasks()
        if (tasks.isEmpty()) return "ag none"
        var running = 0
        var stale = 0
        var peakKb = 0L
        for (t in tasks) {
            val status = t.optString("status", "")
            if (status == "running" || status == "queued") {
                if (agentTaskAlive(t)) {
                    running++
                    peakKb = maxOf(peakKb, t.optLong("rss_kb", 0L))
                } else {
                    stale++
                }
            }
        }
        if (running > 0) {
            return "ag $running run ${peakKb / 1024}M" + (if (stale > 0) " $stale stale" else "")
        }
        if (stale > 0) return "ag $stale stale"
        return "ag 0/${tasks.size}"
    }

    private fun agentStatusDetail(): String {
        val tasks = agentTasks()
        if (tasks.isEmpty()) {
            return "Agents: none (run: x5agent run --title job -- cmd ...; list: x5agent list)"
        }
        val parts = ArrayList<String>()
        for (t in tasks.take(3)) {
            val id = t.optString("id", "?")
            val status = t.optString("status", "?")
            val alive = agentTaskAlive(t)
            val shown = if ((status == "running" || status == "queued") && !alive) "stale" else status
            val rss = t.optLong("rss_kb", 0L) / 1024
            val peak = t.optLong("peak_rss_kb", 0L) / 1024
            val limit = t.optString("limit_state", "ok")
            parts.add("$id $shown ${rss}/${peak}M $limit ${t.optString("title", "")}")
        }
        val more = if (tasks.size > 3) " (+${tasks.size - 3} more)" else ""
        return "Agents: ${parts.joinToString("; ")}$more · log: x5agent log <id>"
    }

    private fun resumeAgentTasksAsync() {
        Thread({
            try {
                val bin = File(applicationInfo.nativeLibraryDir, "libx5agent.so")
                if (!bin.exists() || !bin.canExecute()) return@Thread
                val pb = ProcessBuilder(bin.absolutePath, "resume", "all", "--quiet")
                pb.directory(filesDir)
                pb.redirectErrorStream(true)
                ShellProcess.applyNativeEnv(applicationContext, pb.environment(), ctlPort, ctlToken)
                val p = pb.start()
                try {
                    p.inputStream.readBytes()
                } catch (_: Exception) {
                }
                p.waitFor(5, TimeUnit.SECONDS)
                runOnUiThread { postStatusUpdate() }
            } catch (e: Exception) {
                Log.w("X5", "agent resume failed: ${e.message}")
            }
        }, "x5-agent-resume").apply {
            isDaemon = true
            start()
        }
    }

    private fun copyCapped(src: File, dst: File, maxBytes: Int) {
        dst.parentFile?.mkdirs()
        val size = src.length()
        if (size <= maxBytes) {
            src.copyTo(dst, overwrite = true)
            return
        }
        val input = src.inputStream()
        try {
            var skip = size - maxBytes
            while (skip > 0) {
                val n = input.skip(skip)
                if (n <= 0) break
                skip -= n
            }
            dst.outputStream().use { out -> input.copyTo(out) }
        } finally {
            try {
                input.close()
            } catch (_: Exception) {
            }
        }
    }

    private fun showNotice(msg: String) {
        noticeUntil = SystemClock.uptimeMillis() + 3000
        statusText.text = msg
        statusHandler.removeCallbacks(statusUpdateRunnable)
        statusHandler.postDelayed(statusUpdateRunnable, 3000)
    }

    fun onboardingApplied(summary: String): Boolean {
        val r = reloadLayerInternal()
        postStatusUpdate()
        if (r.startsWith("ok:")) {
            showNotice("setup saved: $summary")
            return true
        }
        showNotice(r.removePrefix("err: ").take(140))
        return false
    }

    fun showOnboardingError(msg: String) {
        showNotice("setup failed: $msg")
    }

    // ------------------------- layout operations -------------------------

    private fun splitFocused(
        dir: Dir,
        kind: String,
        url: String? = null,
        path: String? = null
    ): String {
        val ws = activeWorkspace() ?: return "err: no workspace"
        val container = ws.container
        val target = container.focusedPane
            ?: Layout.leaves(container.root).firstOrNull()
            ?: return "err: no pane"
        val pane = createPane(kind, url, path = path)
        val newRoot = Layout.split(container.root, target, dir, pane)
        if (Layout.findLeaf(newRoot, pane) == null) {
            pane.destroy()
            return "err: could not split"
        }
        container.setRoot(newRoot)
        updatePaneActiveState()
        focusPane(
            ws,
            pane,
            requestView = true,
            showIme = !hasHardwareKeyboard() && url.isNullOrBlank() && kind != "files"
        )
        rebuildChips()
        postStatusUpdate()
        saveLayout()
        return "ok: split $dir with $kind (${Layout.leaves(newRoot).size} panes)"
    }

    private fun closeFocused(): String {
        val ws = activeWorkspace() ?: return "err: no workspace"
        val container = ws.container
        val target = container.focusedPane
            ?: Layout.leaves(container.root).firstOrNull()
            ?: return "err: no pane"
        val oldLeaves = Layout.leaves(container.root)
        val idx = oldLeaves.indexOf(target).coerceAtLeast(0)
        val newRoot = Layout.close(container.root, target)
        if (newRoot == null) {
            if (workspaces.size > 1) {
                removeWorkspaceAt(active)
                return "ok: closed workspace"
            }
            val fresh = createPane("terminal", null)
            container.setRoot(LayoutNode.Leaf(fresh))
            updatePaneActiveState()
            focusPane(
                ws,
                fresh,
                requestView = true,
                showIme = !hasHardwareKeyboard()
            )
        } else {
            val newLeaves = Layout.leaves(newRoot)
            val nextFocus = newLeaves.getOrNull(idx.coerceAtMost(newLeaves.size - 1))
                ?: newLeaves.first()
            container.setRoot(newRoot)
            updatePaneActiveState()
            focusPane(ws, nextFocus, requestView = true)
        }
        rebuildChips()
        postStatusUpdate()
        saveLayout()
        return "ok: closed pane"
    }

    private fun removeWorkspaceAt(index: Int) {
        if (index !in workspaces.indices) return
        val wasActive = index == active
        val ws = workspaces.removeAt(index)
        contentHost.removeView(ws.container)
        ws.container.destroyAll()
        if (workspaces.isEmpty()) {
            active = -1
            createDefaultWorkspace()
            return
        }
        if (index < active) active -= 1
        if (wasActive || active !in workspaces.indices) {
            active = index.coerceAtMost(workspaces.size - 1)
        }
        activateWorkspace(active, requestView = true)
        rebuildChips()
        postStatusUpdate()
        saveLayout()
    }

    private fun newWorkspace(): String {
        val pane = createPane("terminal", null)
        addWorkspace(LayoutNode.Leaf(pane), 0)
        active = workspaces.size - 1
        activateWorkspace(
            active,
            requestView = true,
            showIme = !hasHardwareKeyboard()
        )
        rebuildChips()
        postStatusUpdate()
        saveLayout()
        return "ok: workspace ${active + 1}"
    }

    private fun focusDirection(dir: Dir): Boolean {
        val ws = activeWorkspace() ?: return false
        val container = ws.container
        val cur = container.focusedPane ?: return false
        val next = container.neighbor(cur, dir) ?: return false
        focusPane(ws, next, requestView = true)
        return true
    }

    private fun resizeFocused(dir: Dir): Boolean {
        val ws = activeWorkspace() ?: return false
        val container = ws.container
        val cur = container.focusedPane ?: return false
        if (!Layout.adjustResize(container.root, cur, dir, 0.05f)) return false
        container.requestLayout()
        container.invalidate()
        postStatusUpdate()
        saveLayout()
        return true
    }

    private fun swapFocused(dir: Dir): Boolean {
        val ws = activeWorkspace() ?: return false
        val container = ws.container
        val cur = container.focusedPane ?: return false
        val other = container.neighbor(cur, dir) ?: return false
        if (!Layout.swapPanes(container.root, cur, other)) return false
        container.requestLayout()
        container.invalidate()
        postStatusUpdate()
        saveLayout()
        return true
    }

    private fun moveNext(): Boolean {
        val ws = activeWorkspace() ?: return false
        val container = ws.container
        val cur = container.focusedPane ?: return false
        val leaves = Layout.leaves(container.root)
        if (leaves.size < 2) return false
        val idx = leaves.indexOf(cur)
        if (idx < 0) return false
        val other = leaves[(idx + 1) % leaves.size]
        if (!Layout.swapPanes(container.root, cur, other)) return false
        container.requestLayout()
        container.invalidate()
        postStatusUpdate()
        saveLayout()
        return true
    }

    // ------------------------- command launcher / control -------------------------

    private fun openLauncher(showIme: Boolean) {
        launcherOpen = true
        launcherBar.visibility = View.VISIBLE
        launcherInput.setText("")
        launcherInput.requestFocus()
        if (showIme) {
            launcherInput.postDelayed({
                if (launcherOpen) {
                    val imm = getSystemService(Context.INPUT_METHOD_SERVICE) as InputMethodManager
                    imm.showSoftInput(launcherInput, InputMethodManager.SHOW_IMPLICIT)
                }
            }, 80)
        }
    }

    private fun closeLauncher(refocusPane: Boolean = true) {
        if (!launcherOpen && launcherBar.visibility != View.VISIBLE) return
        launcherOpen = false
        launcherBar.visibility = View.GONE
        val imm = getSystemService(Context.INPUT_METHOD_SERVICE) as InputMethodManager
        imm.hideSoftInputFromWindow(launcherInput.windowToken, 0)
        if (refocusPane) {
            activeWorkspace()?.container?.focusedPane?.requestViewFocus()
        }
    }

    private fun executeLauncher() {
        if (!launcherOpen) return
        val cmd = launcherInput.text.toString().trim()
        closeLauncher(refocusPane = false)
        if (cmd.isNotEmpty()) {
            val reply = execCommand(cmd)
            if (reply.startsWith("err:")) {
                showNotice(reply.removePrefix("err:").trim())
            }
        }
        val ws = activeWorkspace()
        ws?.container?.focusedPane?.let { pane ->
            if (pane is BrowserPane && pane.isAddressFocused()) {
                if (!hasHardwareKeyboard()) scheduleSoftKeyboard(ws, pane)
            } else {
                pane.requestViewFocus()
                if (!hasHardwareKeyboard()) {
                    scheduleSoftKeyboard(ws, pane)
                }
            }
        }
    }

    private fun parseDir(s: String): Dir? = when (s.lowercase()) {
        "left", "l" -> Dir.LEFT
        "right", "r" -> Dir.RIGHT
        "up", "u" -> Dir.UP
        "down", "d" -> Dir.DOWN
        else -> null
    }

    private fun execCommand(raw: String): String {
        val t = raw.trim()
        if (t.isEmpty()) return "err: empty command"
        val parts = t.split(Regex("\\s+"))
        val cmd = parts[0].lowercase()
        fun arg(i: Int): String = parts.getOrNull(i) ?: ""
        return when (cmd) {
            "term", "terminal", "t" -> {
                val dir = parseDir(arg(1)) ?: Dir.RIGHT
                splitFocused(dir, "terminal")
            }
            "browser", "web", "b" -> {
                val url = parts.drop(1).joinToString(" ").ifBlank { null }
                splitFocused(Dir.RIGHT, "browser", url)
            }
            "files", "fm", "f" -> {
                val path = parts.drop(1).joinToString(" ").ifBlank { null }
                splitFocused(Dir.RIGHT, "files", null, path)
            }
            "open" -> when (arg(1).lowercase()) {
                "terminal", "term", "t" -> splitFocused(Dir.RIGHT, "terminal")
                "browser", "web", "b" -> {
                    val url = parts.drop(2).joinToString(" ").ifBlank { null }
                    splitFocused(Dir.RIGHT, "browser", url)
                }
                "files", "fm", "f" -> {
                    val path = parts.drop(2).joinToString(" ").ifBlank { null }
                    splitFocused(Dir.RIGHT, "files", null, path)
                }
                else -> "err: open what? (terminal|browser|files)"
            }
            "split" -> {
                val dir = parseDir(arg(1))
                    ?: return "err: split direction? (left|right|up|down)"
                val kind = when (arg(2).lowercase()) {
                    "", "term", "terminal", "t" -> "terminal"
                    "browser", "web", "b" -> "browser"
                    "files", "fm", "f" -> "files"
                    else -> return "err: split kind? (term|browser|files)"
                }
                val rest = parts.drop(3).joinToString(" ").ifBlank { null }
                if (kind == "files") {
                    splitFocused(dir, kind, null, rest)
                } else {
                    splitFocused(dir, kind, rest)
                }
            }
            "focus" -> {
                val dir = parseDir(arg(1)) ?: return "err: focus direction?"
                if (focusDirection(dir)) "ok: focused $dir" else "err: no pane $dir"
            }
            "resize" -> {
                val dir = parseDir(arg(1)) ?: return "err: resize direction?"
                if (resizeFocused(dir)) "ok: resized $dir" else "err: no split to resize"
            }
            "move" -> {
                val a = arg(1).lowercase()
                if (a.isEmpty() || a == "next") {
                    if (moveNext()) "ok: moved" else "err: no other pane"
                } else {
                    val dir = parseDir(a) ?: return "err: move direction?"
                    if (swapFocused(dir)) "ok: moved $dir" else "err: no neighbor $dir"
                }
            }
            "tab", "newtab", "new-tab" -> {
                val b = focusedBrowser() ?: return "err: no browser pane focused"
                val url = parts.drop(1).joinToString(" ").ifBlank { null }
                b.newTab(
                    url,
                    focusAddress = url == null,
                    showIme = url == null && !hasHardwareKeyboard()
                )
            }
            "back" -> {
                val b = focusedBrowser() ?: return "err: no browser pane focused"
                if (b.back()) "ok: back" else "err: cannot go back"
            }
            "forward" -> {
                val b = focusedBrowser() ?: return "err: no browser pane focused"
                if (b.forward()) "ok: forward" else "err: cannot go forward"
            }
            "reload" -> {
                val b = focusedBrowser() ?: return "err: no browser pane focused"
                if (b.reload()) "ok: reloaded" else "err: cannot reload"
            }
            "stop" -> {
                val b = focusedBrowser() ?: return "err: no browser pane focused"
                if (b.stop()) "ok: stopped" else "err: not loading"
            }
            "home" -> {
                val b = focusedBrowser() ?: return "err: no browser pane focused"
                if (b.home()) "ok: home" else "err: no tab"
            }
            "close-tab", "closetab" -> {
                val b = focusedBrowser() ?: return "err: no browser pane focused"
                b.closeActiveTab()
            }
            "close" -> closeFocused()
            "workspace", "ws" -> {
                val a = arg(1).lowercase()
                when {
                    a == "new" || a == "n" -> newWorkspace()
                    a.isEmpty() -> "err: workspace N|new"
                    else -> {
                        val n = a.toIntOrNull()
                        if (n == null) return "err: workspace N|new"
                        val idx = n - 1
                        if (idx !in workspaces.indices) {
                            "err: no workspace $n"
                        } else {
                            activateWorkspace(idx, requestView = true)
                            saveLayout()
                            "ok: workspace $n"
                        }
                    }
                }
            }
            "new-ws", "newws" -> newWorkspace()
            "save" -> {
                saveLayout()
                "ok: layout saved"
            }
            "layer" -> execLayerCommand(parts.drop(1))
            "layout" -> execLayoutCommand(parts.drop(1))
            "snapshot", "snap" -> execSnapshotCommand(parts.drop(1))
            "source", "src" -> execSourceCommand(parts.drop(1))
            "setup", "onboard", "onboarding" -> {
                when (arg(1).lowercase()) {
                    "reset" -> {
                        Onboarding.reset(this)
                        "ok: setup reset (restart X5 or run setup to open wizard)"
                    }
                    "guide" -> {
                        Onboarding.showGuide(this)
                        "ok: guide opened"
                    }
                    else -> {
                        Onboarding.showSetup(this)
                        "ok: setup opened"
                    }
                }
            }
            "guide", "help-me" -> {
                Onboarding.showGuide(this)
                "ok: guide opened"
            }
            "state-dump" -> dumpTaskState()
            "state-restore" -> restoreTaskState()
            "backup" -> {
                postStatusUpdate()
                "ok: ${backupStatusDetail()}"
            }
            "backup-refresh" -> {
                postStatusUpdate()
                "ok: ${backupStatusSummary()}"
            }
            "agent", "agents" -> {
                postStatusUpdate()
                "ok: ${agentStatusDetail()}"
            }
            "help" -> "ok: term | browser URL | files [path] | tab [URL] | back|forward|reload|stop|home | close-tab | split dir [term|web|fm] [URL|path] | focus|resize|move dir | close | ws N|new | save | layer [reload|status|base|verify|edit PATH|list] | layout [list|save [NAME]|load NAME|reload] | snapshot [status|take [label]|list|restore [id|latest]|keep N] | source [status|fetch|edit|build|install|log] | setup | guide | backup | agent"
            else -> "err: unknown command: $cmd"
        }
    }

    private fun handleControlLine(line: String): String {
        val tab = line.indexOf('\t')
        if (tab < 0) return "err: bad request"
        val token = line.substring(0, tab)
        if (token != ctlToken) return "err: bad token"
        val cmd = line.substring(tab + 1).trim()
        val latch = CountDownLatch(1)
        var reply = "err: timeout"
        runOnUiThread {
            try {
                reply = execCommand(cmd)
            } catch (e: Exception) {
                reply = "err: ${e.message}"
            }
            latch.countDown()
        }
        if (!latch.await(3, TimeUnit.SECONDS)) return "err: timeout"
        return reply
    }

    private fun focusedBrowser(): BrowserPane? =
        activeWorkspace()?.container?.focusedPane as? BrowserPane

    fun openFileInBrowser(path: String) {
        val url = "file://$path"
        val ws = activeWorkspace() ?: return
        val existing = Layout.leaves(ws.container.root).firstOrNull { it is BrowserPane } as? BrowserPane
        if (existing != null) {
            focusPane(ws, existing, requestView = true)
            existing.newTab(url, focusAddress = false, showIme = false)
        } else {
            splitFocused(Dir.RIGHT, "browser", url)
        }
    }

    fun openInTerminal(dir: String) {
        splitFocused(Dir.RIGHT, "terminal", null, dir)
    }

    fun openFileChooser(pane: BrowserPane, intent: Intent) {
        pendingChooserPane?.onFileChooserResult(Activity.RESULT_CANCELED, null)
        pendingChooserPane = pane
        try {
            @Suppress("DEPRECATION")
            startActivityForResult(intent, REQ_FILE_CHOOSER)
        } catch (e: Exception) {
            pendingChooserPane = null
            pane.onFileChooserResult(Activity.RESULT_CANCELED, null)
            showNotice("File picker unavailable")
        }
    }

    fun cancelFileChooser(pane: BrowserPane) {
        if (pendingChooserPane === pane) pendingChooserPane = null
    }

    @Deprecated("Deprecated in Java")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode == REQ_FILE_CHOOSER) {
            val pane = pendingChooserPane
            pendingChooserPane = null
            pane?.onFileChooserResult(resultCode, data)
        }
    }

    // ------------------------- layout persistence -------------------------

    private fun nodeToJson(node: LayoutNode): JSONObject = when (node) {
        is LayoutNode.Leaf -> JSONObject().apply {
            put("type", "pane")
            put("kind", node.pane.kind)
            if (node.pane is BrowserPane) {
                val tabsArr = JSONArray()
                for (u in node.pane.stateUrls().orEmpty()) tabsArr.put(u)
                put("tabs", tabsArr)
                put("tab", node.pane.stateActiveTab())
            }
            val url = node.pane.stateUrl()
            if (!url.isNullOrEmpty()) put("url", url)
            val path = node.pane.statePath()
            if (!path.isNullOrEmpty()) put("path", path)
        }
        is LayoutNode.Split -> JSONObject().apply {
            put("type", "split")
            put("orientation", if (node.orientation == SplitOrient.HORIZONTAL) "h" else "v")
            put("ratio", node.ratio.toDouble())
            put("first", nodeToJson(node.first))
            put("second", nodeToJson(node.second))
        }
    }

    private fun jsonToNode(o: JSONObject): LayoutNode {
        val type = o.optString("type", "pane")
        if (type == "split") {
            val orient = if (o.optString("orientation", "h") == "v") {
                SplitOrient.VERTICAL
            } else {
                SplitOrient.HORIZONTAL
            }
            val ratio = o.optDouble("ratio", 0.5)
                .toFloat()
                .coerceIn(Layout.MIN_RATIO, Layout.MAX_RATIO)
            val first = jsonToNode(o.getJSONObject("first"))
            val second = jsonToNode(o.getJSONObject("second"))
            return LayoutNode.Split(orient, ratio, first, second)
        }
        val kind = when (o.optString("kind", "terminal")) {
            "browser" -> "browser"
            "files" -> "files"
            else -> "terminal"
        }
        if (kind == "browser") {
            var urls: List<String?>? = null
            val tabsArr = o.optJSONArray("tabs")
            if (tabsArr != null) {
                val list = ArrayList<String?>()
                for (i in 0 until tabsArr.length()) {
                    val u = tabsArr.optString(i, "").trim()
                    list.add(u.ifEmpty { null })
                }
                if (list.isNotEmpty()) urls = list
            }
            if (urls == null) {
                val url = o.optString("url", "").ifBlank { null }
                urls = if (url != null) listOf(url) else emptyList()
            }
            val tabIdx = o.optInt("tab", 0)
            return LayoutNode.Leaf(createPane("browser", null, urls, tabIdx))
        }
        val url = o.optString("url", "").ifBlank { null }
        val path = o.optString("path", "").ifBlank { null }
        return LayoutNode.Leaf(createPane(kind, url, path = path))
    }

    private fun buildLayoutJson(): JSONObject? {
        if (workspaces.isEmpty()) return null
        val rootObj = JSONObject()
        rootObj.put("version", 1)
        rootObj.put("active", active)
        val arr = JSONArray()
        for (ws in workspaces) {
            val wobj = JSONObject()
            wobj.put("root", nodeToJson(ws.container.root))
            val leaves = Layout.leaves(ws.container.root)
            wobj.put("focus", leaves.indexOf(ws.container.focusedPane).coerceAtLeast(0))
            arr.put(wobj)
        }
        rootObj.put("workspaces", arr)
        return rootObj
    }

    private fun layoutText(obj: JSONObject): String = obj.toString(2) + "\n"

    private fun persistLayerLayout(raw: String) {
        try {
            val f = EditableLayer.liveLayout(this)
            f.parentFile?.mkdirs()
            f.writeText(raw)
            lastLayerLayoutRaw = raw
        } catch (e: Exception) {
            Log.w("X5", "layer layout write failed: ${e.message}")
        }
    }

    private fun saveLayout() {
        if (restoring) return
        if (workspaces.isEmpty()) return
        try {
            val rootObj = buildLayoutJson() ?: return
            val pretty = layoutText(rootObj)
            persistLayerLayout(pretty)
            getSharedPreferences(PREFS, MODE_PRIVATE)
                .edit()
                .putString(KEY_LAYOUT, rootObj.toString())
                .apply()
        } catch (e: Exception) {
            Log.w("X5", "saveLayout failed: ${e.message}")
        }
    }

    private fun parseLayoutSpecs(raw: String): Pair<List<Pair<LayoutNode, Int>>, Int>? {
        val obj = JSONObject(raw)
        val arr = obj.optJSONArray("workspaces") ?: return null
        if (arr.length() == 0) return null
        val specs = ArrayList<Pair<LayoutNode, Int>>()
        for (i in 0 until arr.length()) {
            val wobj = arr.optJSONObject(i) ?: return null
            val rootObj = wobj.optJSONObject("root") ?: return null
            specs.add(jsonToNode(rootObj) to wobj.optInt("focus", 0))
        }
        return specs to obj.optInt("active", 0)
    }

    private fun restoreLayout(): Boolean {
        val layerFile = EditableLayer.liveLayout(this)
        var fromLayer = false
        var raw: String? = null
        if (layerFile.isFile) {
            try {
                raw = layerFile.readText()
                fromLayer = true
            } catch (_: Exception) {
            }
        }
        if (raw == null) {
            raw = getSharedPreferences(PREFS, MODE_PRIVATE).getString(KEY_LAYOUT, null)
        }
        if (raw == null) return false
        return try {
            val parsed = parseLayoutSpecs(raw) ?: return false
            for ((node, focusIdx) in parsed.first) {
                addWorkspace(node, focusIdx)
            }
            active = parsed.second.coerceIn(0, workspaces.size - 1)
            activateWorkspace(active, requestView = true, persist = false)
            rebuildChips()
            postStatusUpdate()
            if (fromLayer) {
                lastLayerLayoutRaw = raw
            } else {
                // Migrate pre-Phase-10 layout into the editable layer.
                persistLayerLayout(layoutText(buildLayoutJson() ?: return true))
            }
            true
        } catch (e: Exception) {
            Log.w("X5", "restoreLayout failed: ${e.message}")
            clearWorkspaces()
            false
        }
    }

    private fun applyLayoutRaw(raw: String, persist: Boolean): String {
        val parsed = try {
            parseLayoutSpecs(raw)
        } catch (e: Exception) {
            return "err: invalid layout JSON: ${e.message}"
        } ?: return "err: invalid layout JSON (need workspaces[].root)"
        clearWorkspaces()
        for ((node, focusIdx) in parsed.first) {
            addWorkspace(node, focusIdx)
        }
        active = parsed.second.coerceIn(0, workspaces.size - 1)
        activateWorkspace(active, requestView = true, persist = false)
        rebuildChips()
        postStatusUpdate()
        if (persist) saveLayout() else lastLayerLayoutRaw = raw
        return "ok: layout applied (${workspaces.size} workspace${if (workspaces.size == 1) "" else "s"})"
    }

    // ------------------------- Phase 10 editable layer -------------------------

    private fun applyThemeToChrome() {
        rootLayout.setBackgroundColor(Theme.bg)
        topBarView.setBackgroundColor(Theme.panel)
        statusText.setTextColor(Theme.muted)
        contentHost.setBackgroundColor(Theme.bg)
        launcherBar.setBackgroundColor(Theme.raised)
        launcherPrompt.setTextColor(Theme.accent)
        launcherInput.setTextColor(Theme.fg)
        launcherInput.setHintTextColor(Theme.muted)
        launcherInput.setHighlightColor(Theme.selection)
        launcherInput.setBackgroundColor(Theme.bg)
        for (b in barButtons) {
            b.setTextColor(Theme.fg)
            b.setBackgroundColor(Theme.panel)
        }
        for (ws in workspaces) {
            ws.container.applyTheme()
        }
        forceDarkChrome()
        rebuildChips()
        statusText.invalidate()
    }

    private fun applyLayerLayoutAndChrome(): String {
        var layoutNote = "unchanged"
        val lf = EditableLayer.liveLayout(this)
        if (lf.isFile) {
            val raw = try {
                lf.readText()
            } catch (_: Exception) {
                null
            }
            if (raw != null && raw != lastLayerLayoutRaw) {
                val r = applyLayoutRaw(raw, persist = false)
                if (r.startsWith("ok")) {
                    lastLayerLayoutRaw = raw
                    layoutNote = "applied"
                } else {
                    layoutNote = r.removePrefix("err: ")
                }
            }
        }
        applyThemeToChrome()
        return layoutNote
    }

    private fun snapshotHealthErrors(): List<String> {
        val errors = EditableLayer.reload(applicationContext)
        return EditableLayer.healthErrors(applicationContext, errors)
    }

    private fun snapshotTakeInternal(label: String): String {
        val health = snapshotHealthErrors()
        if (health.isNotEmpty()) {
            return "err: layer unhealthy: ${health.joinToString("; ")}"
        }
        return Snapshots.take(this, label)
    }

    private fun reloadLayerInternal(): String {
        val errors = EditableLayer.reload(applicationContext)
        val health = EditableLayer.healthErrors(applicationContext, errors)
        val baseHealth = health.filter { it.startsWith("base ") }
        val layerHealth = health.filterNot { it.startsWith("base ") }
        if (layerHealth.isEmpty()) {
            val layoutNote = applyLayerLayoutAndChrome()
            if (baseHealth.isNotEmpty()) {
                postStatusUpdate()
                return "ok: layer applied (layout=$layoutNote); warning: ${baseHealth.joinToString("; ")}"
            }
            val snap = Snapshots.takeIfChanged(applicationContext, "reload")
            val snapDesc = when {
                snap == "unchanged" -> "snapshot=unchanged"
                snap.startsWith("ok:") -> "snapshot=saved"
                else -> snap
            }
            postStatusUpdate()
            return "ok: layer r${EditableLayer.revision} config=ok layout=$layoutNote $snapDesc " +
                "(theme, terminal, browser, files, shell rc)"
        }
        val reason = layerHealth.joinToString("; ")
        val lastGood = Snapshots.lastGoodId(applicationContext)
        val hasSnap = lastGood.isNotEmpty() || Snapshots.list(applicationContext).isNotEmpty()
        var restored = "defaults"
        var restoredOk = false
        if (hasSnap) {
            val which = lastGood.ifEmpty { "latest" }
            val rr = Snapshots.restore(applicationContext, which)
            if (rr.startsWith("ok:")) {
                restored = which
                restoredOk = true
            }
        }
        val errors2 = EditableLayer.reload(applicationContext)
        var health2 = EditableLayer.healthErrors(applicationContext, errors2)
        if (health2.isNotEmpty()) {
            EditableLayer.repairConfigDefaults(applicationContext)
            val errors3 = EditableLayer.reload(applicationContext)
            health2 = EditableLayer.healthErrors(applicationContext, errors3)
            restored = "defaults"
            restoredOk = true
        }
        val layoutNote = applyLayerLayoutAndChrome()
        if (health2.isEmpty() && restoredOk) {
            Snapshots.recordHeal(applicationContext, reason, restored)
            Snapshots.takeIfChanged(applicationContext, "healed")
            postStatusUpdate()
            return "ok: layer reload failed ($reason); self-heal restored ${restored.take(18)}; " +
                "layer r${EditableLayer.revision} layout=$layoutNote"
        }
        return "err: layer reload failed ($reason); self-heal failed (${health2.joinToString("; ")})"
    }

    private fun execSourceCommand(args: List<String>): String {
        val sub = args.firstOrNull()?.lowercase().orEmpty()
        return when (sub) {
            "", "status" -> "ok: ${SourceTools.status(this)}"
            "fetch", "pull", "clone", "update" -> SourceTools.fetch(this)
            "edit", "open" -> {
                val src = SourceTools.sourceDir(this)
                if (!src.isDirectory) {
                    "err: no source yet at ${src.absolutePath}; run: x5 source fetch"
                } else {
                    openInTerminal(src.absolutePath)
                    "ok: opened terminal at ${src.absolutePath} (edit with nano/vim)"
                }
            }
            "build" -> SourceTools.build(this)
            "install" -> SourceTools.install(this)
            "log", "logs" -> SourceTools.logTail(this, args.getOrNull(1)?.toIntOrNull() ?: 8)
            else -> SourceTools.usage()
        }
    }

    private fun execSnapshotCommand(args: List<String>): String {
        val sub = args.firstOrNull()?.lowercase().orEmpty()
        val rest = args.drop(1)
        return when (sub) {
            "", "status" -> "ok: ${Snapshots.detail(this)}"
            "take", "save", "new" -> {
                val r = snapshotTakeInternal(rest.joinToString(" ").ifBlank { "manual" })
                postStatusUpdate()
                r
            }
            "list", "ls" -> "ok: ${Snapshots.listLine(this)}"
            "restore", "rollback" -> {
                val target = rest.firstOrNull()?.trim().orEmpty().ifBlank { "latest" }
                val rr = Snapshots.restore(this, target)
                if (!rr.startsWith("ok:")) return rr
                val errors = EditableLayer.reload(applicationContext)
                val layoutNote = applyLayerLayoutAndChrome()
                val health = EditableLayer.healthErrors(applicationContext, errors)
                postStatusUpdate()
                if (health.isNotEmpty()) {
                    "err: restored but layer unhealthy: ${health.joinToString("; ")}"
                } else {
                    "ok: restored ${target.take(18)}; layer r${EditableLayer.revision} layout=$layoutNote"
                }
            }
            "keep" -> {
                val n = rest.firstOrNull()?.toIntOrNull()
                    ?: return "err: snapshot keep N (1..50)"
                Snapshots.setKeep(this, n)
            }
            "prune" -> {
                Snapshots.prune(this)
                "ok: pruned snapshots (keep=${Snapshots.keepCount(this)})"
            }
            "health", "verify" -> {
                val h = snapshotHealthErrors()
                if (h.isEmpty()) "ok: health=ok (base, layer, config, layout)" else "err: ${h.joinToString("; ")}"
            }
            else -> "err: snapshot [status|take [label]|list|restore [id|latest]|keep N|health]"
        }
    }

    private fun execLayerCommand(args: List<String>): String {
        val sub = args.firstOrNull()?.lowercase().orEmpty()
        val rest = args.drop(1)
        return when (sub) {
            "" , "status" -> "ok: ${EditableLayer.statusLine(this)}; ${EditableLayer.editableParts(this)}"
            "reload" -> reloadLayerInternal()
            "base" -> "ok: ${EditableLayer.baseInfo(this)}"
            "verify" -> "ok: ${EditableLayer.verifyBase(this)}"
            "list" -> "ok: ${EditableLayer.editableParts(this)}"
            "edit", "path" -> {
                val rel = rest.joinToString(" ").trim()
                if (rel.isEmpty()) {
                    "ok: ${EditableLayer.dir(this).absolutePath}"
                } else {
                    val f = EditableLayer.resolveEditable(this, rel)
                        ?: return "err: path escapes editable layer; base is locked"
                    if (!f.exists() && f.parentFile?.exists() != true) {
                        return "err: no such layer part: $rel"
                    }
                    "ok: ${f.absolutePath}"
                }
            }
            else -> "err: layer [status|reload|base|verify|list|edit REL]"
        }
    }

    private fun execLayoutCommand(args: List<String>): String {
        val sub = args.firstOrNull()?.lowercase().orEmpty()
        val rest = args.drop(1)
        return when (sub) {
            "", "list" -> {
                val names = EditableLayer.layoutsDir(this).listFiles()
                    ?.filter { it.isFile && it.name.endsWith(".json") }
                    ?.map { it.name.removeSuffix(".json") }
                    ?.sorted()
                    .orEmpty()
                "ok: layouts: ${names.joinToString(" ") { it.ifEmpty { "live" } }} (live=${EditableLayer.liveLayout(this).absolutePath})"
            }
            "save" -> {
                val obj = buildLayoutJson() ?: return "err: no layout"
                val name = rest.firstOrNull()?.trim().orEmpty()
                if (name.isEmpty()) {
                    persistLayerLayout(layoutText(obj))
                    "ok: saved ${EditableLayer.liveLayout(this).absolutePath}"
                } else {
                    if (!name.matches(Regex("[A-Za-z0-9_-]{1,40}"))) {
                        return "err: layout name must be letters/digits/_/-"
                    }
                    val f = EditableLayer.resolveEditable(this, "layouts/$name.json")
                        ?: return "err: invalid layout path"
                    f.parentFile?.mkdirs()
                    f.writeText(layoutText(obj))
                    "ok: saved preset $name (${f.absolutePath})"
                }
            }
            "load" -> {
                val name = rest.firstOrNull()?.trim().orEmpty()
                if (name.isEmpty()) return "err: layout load NAME"
                if (!name.matches(Regex("[A-Za-z0-9_-]{1,40}"))) {
                    return "err: layout name must be letters/digits/_/-"
                }
                val f = EditableLayer.resolveEditable(this, "layouts/$name.json")
                    ?: return "err: invalid layout path"
                if (!f.isFile) return "err: no layout preset: $name"
                applyLayoutRaw(f.readText(), persist = true)
            }
            "reload" -> {
                val f = EditableLayer.liveLayout(this)
                if (!f.isFile) return "err: no layer layout.json"
                val r = applyLayoutRaw(f.readText(), persist = false)
                if (r.startsWith("ok")) lastLayerLayoutRaw = f.readText()
                r
            }
            else -> "err: layout [list|save [NAME]|load NAME|reload]"
        }
    }

    private fun clearWorkspaces() {
        for (ws in workspaces) {
            contentHost.removeView(ws.container)
            ws.container.destroyAll()
        }
        workspaces.clear()
        active = -1
    }

    // ------------------------- Phase 7 task state -------------------------

    private fun stateDir(): File = File(filesDir, "x5-state")

    private fun dumpTaskState(): String {
        try {
            val dir = stateDir()
            if (dir.exists()) dir.deleteRecursively()
            dir.mkdirs()
            val layout = buildLayoutJson() ?: JSONObject().put("version", 1).put("workspaces", JSONArray())
            File(dir, "layout.json").writeText(layout.toString())
            val terminals = JSONArray()
            var paneCount = 0
            for ((wi, ws) in workspaces.withIndex()) {
                val leaves = Layout.leaves(ws.container.root)
                for ((pi, pane) in leaves.withIndex()) {
                    paneCount++
                    if (pane is TerminalPane) {
                        val obj = JSONObject()
                        obj.put("workspace", wi)
                        obj.put("pane", pi)
                        obj.put("cwd", pane.currentCwd() ?: JSONObject.NULL)
                        val hist = JSONArray()
                        for (line in pane.historyLines(200)) hist.put(line)
                        obj.put("history", hist)
                        terminals.put(obj)
                    }
                }
            }
            File(dir, "terminal-state.json").writeText(
                JSONObject().put("version", 1).put("terminals", terminals).toString()
            )
            File(dir, "meta.txt").writeText(
                "x5 task state\nsaved=${System.currentTimeMillis() / 1000}\n" +
                    "workspaces=${workspaces.size}\nactive=$active\npanes=$paneCount\n"
            )
            // Phase 8 agent task metadata + small log tails for backup/resume.
            val agentsSrc = File(LinuxRuntime.homeDir(this), ".x5/agents")
            val agentsDst = File(dir, "agents")
            var copied = 0
            var logCopied = 0
            if (agentsSrc.isDirectory) {
                agentsSrc.listFiles()
                    ?.filter { it.isFile && it.name.endsWith(".json") && it.length() <= 256L * 1024 }
                    ?.sortedBy { it.name }
                    ?.forEach { src ->
                        agentsDst.mkdirs()
                        src.copyTo(File(agentsDst, src.name), overwrite = true)
                        copied++
                    }
                val logsSrc = File(agentsSrc, "logs")
                if (logsSrc.isDirectory) {
                    val logsDst = File(agentsDst, "logs")
                    logsSrc.listFiles()
                        ?.filter { it.isFile && it.name.endsWith(".log") }
                        ?.sortedBy { it.name }
                        ?.forEach { src ->
                            copyCapped(src, File(logsDst, src.name), 512 * 1024)
                            logCopied++
                        }
                }
            }
            if (copied == 0 && logCopied == 0) {
                File(dir, "agent-sessions.json").writeText(
                    "{\"sessions\":[],\"note\":\"Phase 8 agent metadata: linux-home/.x5/agents/*.json + logs/*.log\"}\n"
                )
            }
            return "ok: state dumped (${workspaces.size} workspaces, ${terminals.length()} terminals, agents=$copied logs=$logCopied)"
        } catch (e: Exception) {
            return "err: state dump failed: ${e.message}"
        }
    }

    private fun restoreTaskState(): String {
        return try {
            val file = File(stateDir(), "layout.json")
            if (!file.isFile) return "err: no task state layout.json"
            val parsed = parseLayoutSpecs(file.readText()) ?: return "err: invalid task state layout.json"
            // Terminal cwd is stored in layout.json via statePath(); histories
            // live in terminal-state.json keyed by workspace/pane index.
            val histories = HashMap<String, List<String>>()
            try {
                val tsFile = File(stateDir(), "terminal-state.json")
                if (tsFile.isFile) {
                    val arr = JSONObject(tsFile.readText()).optJSONArray("terminals")
                    if (arr != null) {
                        for (i in 0 until arr.length()) {
                            val o = arr.optJSONObject(i) ?: continue
                            val key = "${o.optInt("workspace", -1)}:${o.optInt("pane", -1)}"
                            val hist = ArrayList<String>()
                            val ha = o.optJSONArray("history")
                            if (ha != null) {
                                for (j in 0 until ha.length()) hist.add(ha.optString(j, ""))
                            }
                            histories[key] = hist
                        }
                    }
                }
            } catch (_: Exception) {
            }
            clearWorkspaces()
            for ((node, focusIdx) in parsed.first) {
                addWorkspace(node, focusIdx)
            }
            active = parsed.second.coerceIn(0, workspaces.size - 1)
            // Apply restored command histories to the new terminal shells.
            for ((wi, ws) in workspaces.withIndex()) {
                val leaves = Layout.leaves(ws.container.root)
                for ((pi, pane) in leaves.withIndex()) {
                    if (pane is TerminalPane) {
                        histories["$wi:$pi"]?.let { pane.seedHistory(it) }
                    }
                }
            }
            // Restore Phase 8 agent task metadata + log tails if captured.
            try {
                val agentsSrc = File(stateDir(), "agents")
                if (agentsSrc.isDirectory) {
                    val agentsDst = File(LinuxRuntime.homeDir(this), ".x5/agents")
                    agentsDst.mkdirs()
                    agentsSrc.listFiles()
                        ?.filter { it.isFile && it.name.endsWith(".json") && it.length() <= 256L * 1024 }
                        ?.forEach { src ->
                            src.copyTo(File(agentsDst, src.name), overwrite = true)
                        }
                    val logsSrc = File(agentsSrc, "logs")
                    if (logsSrc.isDirectory) {
                        val logsDst = File(agentsDst, "logs")
                        logsSrc.listFiles()
                            ?.filter { it.isFile && it.name.endsWith(".log") }
                            ?.forEach { src ->
                                copyCapped(src, File(logsDst, src.name), 512 * 1024)
                            }
                    }
                }
            } catch (_: Exception) {
            }
            activateWorkspace(active, requestView = true, persist = false)
            rebuildChips()
            postStatusUpdate()
            saveLayout()
            resumeAgentTasksAsync()
            "ok: restored task state (${workspaces.size} workspaces)"
        } catch (e: Exception) {
            "err: state restore failed: ${e.message}"
        }
    }

    // ------------------------- keyboard shortcuts -------------------------

    private fun directionOf(keyCode: Int): Dir? = when (keyCode) {
        KeyEvent.KEYCODE_DPAD_LEFT, KeyEvent.KEYCODE_H -> Dir.LEFT
        KeyEvent.KEYCODE_DPAD_RIGHT, KeyEvent.KEYCODE_L -> Dir.RIGHT
        KeyEvent.KEYCODE_DPAD_UP, KeyEvent.KEYCODE_K -> Dir.UP
        KeyEvent.KEYCODE_DPAD_DOWN, KeyEvent.KEYCODE_J -> Dir.DOWN
        else -> null
    }

    private fun cycleWorkspace(delta: Int) {
        if (workspaces.size < 2) return
        val next = ((active + delta) % workspaces.size + workspaces.size) % workspaces.size
        activateWorkspace(next, requestView = true)
        saveLayout()
    }

    private fun handleShortcut(e: KeyEvent): Boolean {
        val ctrl = e.isCtrlPressed
        val alt = e.isAltPressed
        val shift = e.isShiftPressed
        val dir = directionOf(e.keyCode)

        // Alt + arrows/HJKL: focus pane.
        // Alt + Shift + direction: split focused pane, new terminal on that side.
        if (alt && !ctrl && dir != null) {
            if (shift) {
                if (e.repeatCount == 0) splitFocused(dir, "terminal")
            } else {
                focusDirection(dir)
            }
            return true
        }

        if (alt && !ctrl && !shift) {
            when (e.keyCode) {
                KeyEvent.KEYCODE_P -> {
                    openLauncher(showIme = false)
                    return true
                }
                KeyEvent.KEYCODE_W -> {
                    if (e.repeatCount == 0) closeFocused()
                    return true
                }
                KeyEvent.KEYCODE_X -> {
                    moveNext()
                    return true
                }
                in KeyEvent.KEYCODE_1..KeyEvent.KEYCODE_9 -> {
                    val idx = e.keyCode - KeyEvent.KEYCODE_1
                    if (idx < workspaces.size) {
                        activateWorkspace(idx, requestView = true)
                        saveLayout()
                    }
                    return true
                }
            }
        }

        if (ctrl && alt && dir != null) {
            if (shift) {
                swapFocused(dir)
            } else {
                resizeFocused(dir)
            }
            return true
        }

        if (ctrl && !alt) {
            if (e.keyCode == KeyEvent.KEYCODE_TAB) {
                cycleWorkspace(if (shift) -1 else 1)
                return true
            }
            if (shift) {
                when (e.keyCode) {
                    KeyEvent.KEYCODE_T -> {
                        if (e.repeatCount == 0) newWorkspace()
                        return true
                    }
                    KeyEvent.KEYCODE_W -> {
                        if (e.repeatCount == 0) closeFocused()
                        return true
                    }
                    KeyEvent.KEYCODE_P -> {
                        openLauncher(showIme = false)
                        return true
                    }
                }
            } else {
                val browser = focusedBrowser()
                if (browser != null) {
                    when (e.keyCode) {
                        KeyEvent.KEYCODE_L -> {
                            browser.focusAddress()
                            return true
                        }
                        KeyEvent.KEYCODE_T -> {
                            if (e.repeatCount == 0) {
                                val r = browser.newTab(
                                    null,
                                    focusAddress = true,
                                    showIme = !hasHardwareKeyboard()
                                )
                                if (r.startsWith("err:")) {
                                    showNotice(r.removePrefix("err:").trim())
                                }
                            }
                            return true
                        }
                        KeyEvent.KEYCODE_W -> {
                            if (e.repeatCount == 0) browser.closeActiveTab()
                            return true
                        }
                        KeyEvent.KEYCODE_R -> {
                            if (e.repeatCount == 0) browser.reload()
                            return true
                        }
                        KeyEvent.KEYCODE_PAGE_UP -> {
                            if (e.repeatCount == 0) browser.selectRelativeTab(-1)
                            return true
                        }
                        KeyEvent.KEYCODE_PAGE_DOWN -> {
                            if (e.repeatCount == 0) browser.selectRelativeTab(1)
                            return true
                        }
                        KeyEvent.KEYCODE_LEFT_BRACKET -> {
                            if (e.repeatCount == 0) browser.back()
                            return true
                        }
                        KeyEvent.KEYCODE_RIGHT_BRACKET -> {
                            if (e.repeatCount == 0) browser.forward()
                            return true
                        }
                    }
                }
            }
        }
        if (!ctrl && !alt && !shift && e.keyCode == KeyEvent.KEYCODE_F5) {
            val browser = focusedBrowser()
            if (browser != null) {
                browser.reload()
                return true
            }
        }
        if (!ctrl && !alt && !shift && e.keyCode == KeyEvent.KEYCODE_ESCAPE) {
            val browser = focusedBrowser()
            if (browser != null && !browser.isAddressFocused() && browser.isLoading()) {
                browser.stop()
                return true
            }
        }
        return false
    }

    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (event.action == KeyEvent.ACTION_DOWN) {
            if (launcherOpen) {
                when {
                    event.keyCode == KeyEvent.KEYCODE_BACK ||
                        event.keyCode == KeyEvent.KEYCODE_ESCAPE -> {
                        closeLauncher()
                        return true
                    }
                    event.keyCode == KeyEvent.KEYCODE_ENTER ||
                        event.keyCode == KeyEvent.KEYCODE_NUMPAD_ENTER -> {
                        executeLauncher()
                        return true
                    }
                    event.isAltPressed && event.keyCode == KeyEvent.KEYCODE_P -> {
                        closeLauncher()
                        return true
                    }
                }
                return super.dispatchKeyEvent(event)
            }
            if (handleShortcut(event)) return true
        }
        return super.dispatchKeyEvent(event)
    }

    // ------------------------- lifecycle -------------------------

    override fun onResume() {
        super.onResume()
        resumed = true
        updatePaneActiveState()
        statusHandler.removeCallbacks(statusPollRunnable)
        statusHandler.postDelayed(statusPollRunnable, 2000)
        notifyStoragePermissionChanged()
        if (!launcherOpen) {
            activeWorkspace()?.container?.focusedPane?.requestViewFocus()
        }
        Log.i("X5", "MainActivity resumed at uptime=${SystemClock.uptimeMillis()}ms")
    }

    private fun notifyStoragePermissionChanged() {
        for (ws in workspaces) {
            for (p in Layout.leaves(ws.container.root)) p.onStoragePermissionChanged()
        }
    }

    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (requestCode == StorageAccess.REQ_STORAGE_PERMISSION) {
            notifyStoragePermissionChanged()
        }
    }

    override fun onPause() {
        resumed = false
        statusHandler.removeCallbacks(statusPollRunnable)
        updatePaneActiveState()
        saveLayout()
        try {
            CookieManager.getInstance().flush()
        } catch (_: Throwable) {
        }
        super.onPause()
    }

    override fun onTrimMemory(level: Int) {
        super.onTrimMemory(level)
        Log.i("X5", "onTrimMemory level=$level")
        for (ws in workspaces) {
            for (p in Layout.leaves(ws.container.root)) p.onTrimMemory(level)
        }
    }

    override fun onDestroy() {
        saveLayout()
        statusHandler.removeCallbacks(statusUpdateRunnable)
        statusHandler.removeCallbacks(statusPollRunnable)
        pendingChooserPane = null
        ctlServer?.stop()
        ctlServer = null
        clearWorkspaces()
        super.onDestroy()
    }

    companion object {
        private const val PREFS = "x5_state"
        private const val KEY_LAYOUT = "layout_v1"
        private const val REQ_FILE_CHOOSER = 4101
    }
}
