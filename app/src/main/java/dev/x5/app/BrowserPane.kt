package dev.x5.app

import android.app.Activity
import android.content.ComponentCallbacks2
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Color
import android.net.Uri
import android.os.Build
import android.os.Handler
import android.os.Looper
import android.text.InputType
import android.text.TextUtils
import android.util.Base64
import android.util.Log
import android.util.TypedValue
import android.view.Gravity
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import android.webkit.CookieManager
import android.webkit.MimeTypeMap
import android.webkit.WebChromeClient
import android.webkit.WebResourceError
import android.webkit.WebResourceRequest
import android.webkit.WebSettings
import android.webkit.WebView
import android.webkit.WebViewClient
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.TextView
import java.io.BufferedOutputStream
import java.io.File
import java.io.FileOutputStream
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLDecoder
import java.util.Locale
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors

/**
 * Browser pane: tabs, toolbar (back/forward/stop/reload), URL bar,
 * WebView with downloads into X5 storage, cookies and file access.
 * WebViews are created lazily and paused when hidden to keep RAM low.
 */
class BrowserPane(
    private val activity: MainActivity,
    initialUrls: List<String?> = emptyList(),
    initialActive: Int = 0
) : Pane("browser") {
    private inner class Tab {
        var web: WebView? = null
        var url: String = ""
        var isHome: Boolean = true
        var title: String = "New tab"
        var loading: Boolean = false
        var progress: Int = 0
    }

    private val root: LinearLayout
    private lateinit var toolbar: LinearLayout
    private val urlBar: EditText
    private val tabsRow: LinearLayout
    private val tabScroll: HorizontalScrollView
    private val webHost: FrameLayout
    private val backBtn: TextView
    private val fwdBtn: TextView
    private val reloadBtn: TextView
    private val progressBar: View
    private val statusBar: TextView

    var onStateChanged: (() -> Unit)? = null

    private val tabs = ArrayList<Tab>()
    private var active = 0
    private var paneActive = false
    private var pendingWebFocus = false
    private var destroyed = false
    private var fileCallback: android.webkit.ValueCallback<Array<Uri>>? = null
    private var downloadSerial = 0

    private val mainHandler = Handler(Looper.getMainLooper())
    private var statusHide: Runnable? = null
    private val downloadExecutor: ExecutorService =
        Executors.newSingleThreadExecutor { r ->
            Thread(r, "x5-download").apply { isDaemon = true }
        }

    override val view: View get() = root

    init {
        fun dp(v: Int): Int =
            (v * activity.resources.displayMetrics.density + 0.5f).toInt()

        root = LinearLayout(activity).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(TerminalView.BG_COLOR)
            defaultFocusHighlightEnabled = false
        }

        toolbar = LinearLayout(activity).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setBackgroundColor(Theme.panel)
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(34)
            )
        }
        fun toolButton(label: String, desc: String, action: () -> Unit): TextView =
            TextView(activity).apply {
                text = label
                contentDescription = desc
                gravity = Gravity.CENTER
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 13f)
                setTextColor(Theme.fg)
                setPadding(dp(4), 0, dp(4), 0)
                layoutParams = LinearLayout.LayoutParams(dp(30), ViewGroup.LayoutParams.MATCH_PARENT)
                isFocusable = false
                isClickable = true
                setOnClickListener { action() }
            }
        backBtn = toolButton("\u25C0", "Back") { back() }
        fwdBtn = toolButton("\u25B6", "Forward") { forward() }
        reloadBtn = toolButton("\u27F3", "Reload") {
            val t = activeTab()
            if (t?.loading == true) stop() else reload()
        }
        toolbar.addView(backBtn)
        toolbar.addView(fwdBtn)
        toolbar.addView(reloadBtn)

        urlBar = EditText(activity).apply {
            setSingleLine(true)
            hint = "Search or URL"
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f)
            setTextColor(Theme.fg)
            setHintTextColor(Theme.muted)
            setHighlightColor(TerminalView.SELECTION_BG)
            setBackgroundColor(Theme.bg)
            defaultFocusHighlightEnabled = false
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_URI
            imeOptions = EditorInfo.IME_ACTION_GO
            setPadding(dp(8), dp(2), dp(8), dp(2))
            isFocusable = true
            isFocusableInTouchMode = true
            setOnEditorActionListener { _, actionId, ev ->
                if (actionId == EditorInfo.IME_ACTION_GO ||
                    (ev != null && ev.action == KeyEvent.ACTION_DOWN &&
                        (ev.keyCode == KeyEvent.KEYCODE_ENTER ||
                            ev.keyCode == KeyEvent.KEYCODE_NUMPAD_ENTER))
                ) {
                    navigate(urlBar.text.toString())
                    true
                } else {
                    false
                }
            }
            setOnKeyListener { _, keyCode, ev ->
                if (ev.action != KeyEvent.ACTION_DOWN) return@setOnKeyListener false
                when (keyCode) {
                    KeyEvent.KEYCODE_ENTER, KeyEvent.KEYCODE_NUMPAD_ENTER -> {
                        navigate(urlBar.text.toString())
                        true
                    }
                    KeyEvent.KEYCODE_ESCAPE -> {
                        requestViewFocus()
                        hideIme()
                        true
                    }
                    else -> false
                }
            }
        }
        toolbar.addView(
            urlBar,
            LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.MATCH_PARENT, 1f)
        )
        root.addView(toolbar)

        progressBar = View(activity).apply {
            setBackgroundColor(TerminalView.CURSOR_COLOR)
            pivotX = 0f
            scaleX = 0f
            visibility = View.INVISIBLE
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, maxOf(2, dp(2))
            )
        }
        root.addView(progressBar)

        tabScroll = HorizontalScrollView(activity).apply {
            isHorizontalScrollBarEnabled = false
            setBackgroundColor(Theme.panelAlt)
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(28)
            )
        }
        tabsRow = LinearLayout(activity).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }
        tabScroll.addView(
            tabsRow,
            FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.MATCH_PARENT
            )
        )
        root.addView(tabScroll)

        statusBar = TextView(activity).apply {
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 10f)
            setTextColor(Theme.muted)
            setBackgroundColor(Theme.panel)
            setPadding(dp(8), dp(2), dp(8), dp(2))
            maxLines = 1
            ellipsize = TextUtils.TruncateAt.END
            visibility = View.GONE
        }
        root.addView(
            statusBar,
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
            )
        )

        webHost = FrameLayout(activity).apply {
            setBackgroundColor(TerminalView.BG_COLOR)
        }
        root.addView(
            webHost,
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f
            )
        )

        val urls = if (initialUrls.isEmpty()) listOf<String?>(null) else initialUrls
        for (u in urls.take(MAX_TABS)) {
            val tab = Tab()
            val raw = u?.trim().orEmpty()
            if (raw.isNotEmpty()) {
                val resolved = resolveUrl(raw)
                if (!resolved.isNullOrEmpty()) {
                    tab.isHome = false
                    tab.url = resolved
                    tab.title = hostLabel(resolved)
                }
            }
            tabs.add(tab)
        }
        active = initialActive.coerceIn(0, tabs.size - 1)
        updateTabStrip()
        urlBar.setText(displayUrl(tabs[active]))
        updateNavigationUi()
    }

    // ------------------------- WebView lifecycle -------------------------

    @Suppress("DEPRECATION")
    private fun enableDarkMode(settings: WebSettings) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            settings.setAlgorithmicDarkeningAllowed(true)
        } else if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            settings.forceDark = WebSettings.FORCE_DARK_ON
        }
    }

    private fun activeTab(): Tab? = tabs.getOrNull(active)

    private fun tabFor(web: WebView): Tab? = tabs.firstOrNull { it.web === web }

    override fun setActive(active: Boolean) {
        if (paneActive == active) return
        paneActive = active
        if (active) {
            val tab = activeTab() ?: return
            for ((i, t) in tabs.withIndex()) {
                if (i == this.active) {
                    val w = ensureWeb(t)
                    w.visibility = View.VISIBLE
                    w.onResume()
                } else {
                    t.web?.let {
                        it.visibility = View.GONE
                        it.onPause()
                    }
                }
            }
            updateNavigationUi()
            applyPendingFocus()
        } else {
            for (t in tabs) t.web?.onPause()
            try {
                CookieManager.getInstance().flush()
            } catch (_: Throwable) {
            }
        }
    }

    private fun loadHomeContent(web: WebView) {
        val home = LayerConfig.browserHome.trim()
        if (home.isEmpty()) {
            web.loadDataWithBaseURL(null, HOME_HTML, "text/html", "utf-8", null)
            return
        }
        val url = when {
            home.startsWith("http://") || home.startsWith("https://") ||
                home.startsWith("file:") || home.startsWith("about:") ||
                home.startsWith("data:") || home.startsWith("content:") -> home
            home.startsWith("~/") -> {
                val f = File(activity.filesDir, home.substring(2))
                "file://" + f.absolutePath
            }
            home.startsWith("/") -> "file://$home"
            else -> "https://$home"
        }
        web.loadUrl(url)
    }

    override fun applyLayerConfig() {
        root.setBackgroundColor(Theme.bg)
        toolbar.setBackgroundColor(Theme.panel)
        urlBar.setTextColor(Theme.fg)
        urlBar.setHintTextColor(Theme.muted)
        urlBar.setHighlightColor(Theme.selection)
        urlBar.setBackgroundColor(Theme.bg)
        tabScroll.setBackgroundColor(Theme.panelAlt)
        statusBar.setTextColor(Theme.muted)
        statusBar.setBackgroundColor(Theme.panel)
        progressBar.setBackgroundColor(Theme.accent)
        webHost.setBackgroundColor(Theme.bg)
        backBtn.setTextColor(Theme.fg)
        fwdBtn.setTextColor(Theme.fg)
        reloadBtn.setTextColor(Theme.fg)
        for (t in tabs) {
            val w = t.web ?: continue
            try {
                val ua = LayerConfig.browserUserAgent
                w.settings.userAgentString = if (ua.isNotBlank()) ua else WebSettings.getDefaultUserAgent(activity)
            } catch (_: Throwable) {
            }
            if (t.isHome) loadHomeContent(w)
        }
        updateTabStrip()
        updateNavigationUi()
    }

    private fun ensureWeb(tab: Tab): WebView {
        tab.web?.let { return it }
        val web = WebView(activity)
        web.setBackgroundColor(TerminalView.BG_COLOR)
        web.defaultFocusHighlightEnabled = false
        web.isFocusable = true
        web.isFocusableInTouchMode = true
        web.settings.apply {
            javaScriptEnabled = true
            domStorageEnabled = true
            databaseEnabled = true
            allowFileAccess = true
            allowContentAccess = true
            @Suppress("DEPRECATION")
            allowFileAccessFromFileURLs = false
            @Suppress("DEPRECATION")
            allowUniversalAccessFromFileURLs = false
            loadWithOverviewMode = true
            useWideViewPort = true
            setSupportZoom(true)
            builtInZoomControls = true
            displayZoomControls = false
            mediaPlaybackRequiresUserGesture = true
            setGeolocationEnabled(false)
            setSupportMultipleWindows(false)
            enableDarkMode(this)
            val ua = LayerConfig.browserUserAgent
            if (ua.isNotBlank()) {
                userAgentString = ua
            } else {
                try {
                    userAgentString = WebSettings.getDefaultUserAgent(activity)
                } catch (_: Throwable) {
                }
            }
        }
        try {
            CookieManager.getInstance().apply {
                setAcceptCookie(true)
                setAcceptThirdPartyCookies(web, true)
            }
        } catch (_: Throwable) {
        }
        web.webViewClient = object : WebViewClient() {
            override fun shouldOverrideUrlLoading(view: WebView, request: WebResourceRequest): Boolean {
                val uri = request.url ?: return true
                val scheme = uri.scheme?.lowercase(Locale.ROOT).orEmpty()
                if (scheme == "file") {
                    if (!isInsideX5Storage(uri)) {
                        showStatus("Blocked file outside X5 storage")
                        return true
                    }
                    return false
                }
                if (scheme == "http" || scheme == "https" ||
                    scheme == "content" || scheme == "data" || scheme == "about"
                ) {
                    return false
                }
                showStatus("Blocked link: $scheme")
                return true
            }

            override fun onPageStarted(view: WebView, url: String?, favicon: Bitmap?) {
                val tab = tabFor(view) ?: return
                val prevUrl = tab.url
                val prevHome = tab.isHome
                tab.loading = true
                tab.progress = 10
                if (url != null) {
                    if (url == "about:blank" && !tab.url.startsWith("data:")) {
                        tab.isHome = true
                        tab.url = ""
                        tab.title = "New tab"
                    } else if (url != "about:blank" && !url.startsWith("data:")) {
                        tab.isHome = false
                        tab.url = url
                    }
                }
                if (tab === activeTab()) {
                    updateNavigationUi()
                    updateTabStrip()
                    if (!urlBar.hasFocus()) urlBar.setText(displayUrl(tab))
                }
                if (prevUrl != tab.url || prevHome != tab.isHome) {
                    onStateChanged?.invoke()
                }
            }

            override fun onPageFinished(view: WebView, url: String?) {
                val tab = tabFor(view) ?: return
                val prevUrl = tab.url
                val prevHome = tab.isHome
                tab.loading = false
                tab.progress = 100
                if (url != null) {
                    if (url == "about:blank" && !tab.url.startsWith("data:")) {
                        tab.isHome = true
                        tab.url = ""
                        tab.title = "New tab"
                    } else if (url != "about:blank" && !url.startsWith("data:")) {
                        if (!tab.isHome) tab.url = url
                    }
                }
                if (tab === activeTab()) {
                    updateNavigationUi()
                    updateTabStrip()
                    if (!urlBar.hasFocus()) urlBar.setText(displayUrl(tab))
                }
                if (prevUrl != tab.url || prevHome != tab.isHome) {
                    onStateChanged?.invoke()
                }
            }

            override fun doUpdateVisitedHistory(view: WebView, url: String?, isReload: Boolean) {
                val tab = tabFor(view) ?: return
                if (url == "about:blank" && !tab.isHome && !tab.url.startsWith("data:")) {
                    tab.isHome = true
                    tab.url = ""
                    tab.title = "New tab"
                    if (tab === activeTab()) {
                        updateNavigationUi()
                        updateTabStrip()
                    }
                    onStateChanged?.invoke()
                }
            }

            override fun onReceivedError(
                view: WebView,
                request: WebResourceRequest,
                error: WebResourceError
            ) {
                if (!request.isForMainFrame) return
                val tab = tabFor(view) ?: return
                tab.loading = false
                if (tab === activeTab()) updateNavigationUi()
                showStatus("Error: ${error.description}")
            }

            override fun onReceivedSslError(
                view: WebView,
                handler: android.webkit.SslErrorHandler,
                error: android.net.http.SslError
            ) {
                handler.cancel()
                showStatus("SSL error: ${error.primaryError}")
            }
        }
        web.webChromeClient = object : WebChromeClient() {
            override fun onReceivedTitle(view: WebView, title: String?) {
                val tab = tabFor(view) ?: return
                val t = title?.trim().orEmpty()
                if (t.isNotEmpty() && t != tab.title) {
                    tab.title = t
                    updateTabStrip()
                }
            }

            override fun onProgressChanged(view: WebView, newProgress: Int) {
                val tab = tabFor(view) ?: return
                tab.progress = newProgress
                if (tab === activeTab()) {
                    updateProgressBar(tab)
                }
            }

            override fun onShowFileChooser(
                view: WebView,
                filePathCallback: android.webkit.ValueCallback<Array<Uri>>,
                fileChooserParams: FileChooserParams
            ): Boolean {
                fileCallback?.onReceiveValue(null)
                fileCallback = filePathCallback
                return try {
                    activity.openFileChooser(this@BrowserPane, fileChooserParams.createIntent())
                    true
                } catch (e: Exception) {
                    fileCallback = null
                    filePathCallback.onReceiveValue(null)
                    showStatus("No file picker")
                    false
                }
            }
        }
        web.setDownloadListener { url, userAgent, contentDisposition, mimetype, contentLength ->
            startDownload(url, userAgent, contentDisposition, mimetype, contentLength)
        }
        val visible = paneActive && tab === activeTab()
        web.visibility = if (visible) View.VISIBLE else View.GONE
        tab.web = web
        webHost.addView(
            web,
            FrameLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT
            )
        )
        if (tab.isHome) {
            loadHomeContent(web)
        } else if (tab.url.isNotEmpty()) {
            web.loadUrl(tab.url)
        }
        if (!visible) web.onPause()
        return web
    }

    // ------------------------- URL / toolbar -------------------------

    private fun displayUrl(tab: Tab?): String =
        if (tab == null || tab.isHome) "" else tab.url

    private fun hostLabel(raw: String): String {
        return try {
            val u = URL(raw)
            val host = u.host.orEmpty()
            if (host.isNotEmpty()) host else raw.take(40)
        } catch (_: Exception) {
            raw.take(40)
        }
    }

    private fun isInsideX5Storage(uri: Uri): Boolean {
        val rawPath = uri.path ?: return false
        return StorageAccess.isAllowedFilePath(activity, File(rawPath))
    }

    private fun resolveUrl(raw: String): String? {
        val s = raw.trim()
        if (s.isEmpty()) return null
        val lower = s.lowercase(Locale.ROOT)
        if (lower.startsWith("file:")) {
            val uri = Uri.parse(s)
            return if (isInsideX5Storage(uri)) {
                "file://" + File(uri.path ?: return null).canonicalPath
            } else {
                showStatus("Path outside X5/device storage")
                null
            }
        }
        if (lower.startsWith("http://") || lower.startsWith("https://") ||
            lower.startsWith("about:") || lower.startsWith("data:") ||
            lower.startsWith("content:")
        ) {
            return s
        }
        if (s.startsWith("~/")) {
            val rel = s.substring(2)
            return try {
                val base = activity.filesDir.canonicalFile
                val f = File(base, rel).canonicalFile
                if (StorageAccess.isAllowedFilePath(activity, f)) {
                    "file://" + f.path
                } else {
                    showStatus("Path outside X5 storage")
                    null
                }
            } catch (_: Exception) {
                null
            }
        }
        if (s.startsWith("/")) {
            return try {
                val abs = File(s).canonicalFile
                if (StorageAccess.isAllowedFilePath(activity, abs)) {
                    return "file://" + abs.path
                }
                val rel = s.trimStart('/')
                val f = File(activity.filesDir.canonicalFile, rel).canonicalFile
                if (StorageAccess.isAllowedFilePath(activity, f)) {
                    "file://" + f.path
                } else {
                    showStatus("Path outside X5/device storage")
                    null
                }
            } catch (_: Exception) {
                null
            }
        }
        if (!s.any { it.isWhitespace() }) {
            val hostPart = s.substringBefore('/').substringBefore(':')
            if (hostPart.equals("localhost", true) ||
                hostPart.matches(Regex("\\d{1,3}(\\.\\d{1,3}){3}"))
            ) {
                return "http://$s"
            }
        }
        if (s.any { it.isWhitespace() } || !s.contains('.')) {
            return LayerConfig.browserSearch.replace("{q}", Uri.encode(s))
        }
        return "https://$s"
    }

    private fun navigate(raw: String) {
        val input = raw.trim()
        if (input.isEmpty()) return
        val u = resolveUrl(input) ?: return
        val tab = activeTab() ?: return
        tab.isHome = false
        tab.url = u
        tab.title = hostLabel(u)
        tab.loading = true
        tab.progress = 10
        urlBar.setText(u)
        val existing = tab.web
        if (existing == null) {
            ensureWeb(tab)
        } else {
            existing.loadUrl(u)
        }
        hideIme()
        updateTabStrip()
        updateNavigationUi()
        onStateChanged?.invoke()
        val w = tab.web
        w?.post {
            if (!destroyed && activeTab()?.web === w) w.requestFocus()
        }
    }

    private fun updateProgressBar(tab: Tab?) {
        val loading = tab?.loading == true
        val p = tab?.progress ?: 0
        if (loading && p in 1..99) {
            progressBar.visibility = View.VISIBLE
            progressBar.scaleX = (p / 100f).coerceIn(0.05f, 1f)
        } else {
            progressBar.visibility = View.INVISIBLE
            progressBar.scaleX = 0f
        }
    }

    private fun updateNavigationUi() {
        val tab = activeTab()
        val web = tab?.web
        val canBack = web?.canGoBack() == true
        val canFwd = web?.canGoForward() == true
        backBtn.isEnabled = canBack
        backBtn.setTextColor(if (canBack) Theme.fg else Theme.border)
        fwdBtn.isEnabled = canFwd
        fwdBtn.setTextColor(if (canFwd) Theme.fg else Theme.border)
        val loading = tab?.loading == true
        reloadBtn.text = if (loading) "\u2715" else "\u27F3"
        reloadBtn.contentDescription = if (loading) "Stop" else "Reload"
        updateProgressBar(tab)
        if (!urlBar.hasFocus()) urlBar.setText(displayUrl(tab))
    }

    private fun dp(v: Int): Int =
        (v * activity.resources.displayMetrics.density + 0.5f).toInt()

    private fun tabLabel(tab: Tab): String {
        val t = tab.title.trim()
        if (t.isNotEmpty() && t != "New tab") return t
        if (!tab.isHome && tab.url.isNotEmpty()) return hostLabel(tab.url)
        return "New tab"
    }

    private fun updateTabStrip() {
        tabsRow.removeAllViews()
        var activeChip: View? = null
        for ((i, tab) in tabs.withIndex()) {
            val isActive = i == active
            val chip = LinearLayout(activity).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                setBackgroundColor(if (isActive) Theme.border else Theme.panel)
                setPadding(dp(8), 0, if (tabs.size > 1) dp(2) else dp(8), 0)
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.MATCH_PARENT
                )
                isClickable = true
                isFocusable = false
                setOnClickListener { selectTab(i, focusWeb = true) }
            }
            val label = TextView(activity).apply {
                text = tabLabel(tab)
                maxWidth = dp(150)
                maxLines = 1
                ellipsize = TextUtils.TruncateAt.END
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 11f)
                setTextColor(if (isActive) Color.WHITE else Theme.muted)
                isFocusable = false
            }
            chip.addView(label)
            if (tabs.size > 1) {
                val close = TextView(activity).apply {
                    text = "\u00D7"
                    contentDescription = "Close tab"
                    gravity = Gravity.CENTER
                    setTextSize(TypedValue.COMPLEX_UNIT_SP, 13f)
                    setTextColor(Theme.muted)
                    setPadding(dp(6), 0, dp(6), 0)
                    layoutParams = LinearLayout.LayoutParams(
                        ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.MATCH_PARENT
                    )
                    isFocusable = false
                    isClickable = true
                    setOnClickListener { closeTab(i) }
                }
                chip.addView(close)
            }
            tabsRow.addView(chip)
            if (isActive) activeChip = chip
        }
        val plus = TextView(activity).apply {
            text = "+"
            contentDescription = "New tab"
            gravity = Gravity.CENTER
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 14f)
            setTextColor(Theme.fg)
            setBackgroundColor(Theme.panel)
            setPadding(dp(10), 0, dp(10), 0)
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.MATCH_PARENT
            )
            isFocusable = false
            isClickable = true
            setOnClickListener { newTab(null, focusAddress = true, showIme = true) }
        }
        tabsRow.addView(plus)
        activeChip?.let { c ->
            tabScroll.post { tabScroll.smoothScrollTo(maxOf(0, c.left - dp(24)), 0) }
        }
    }

    // ------------------------- tabs -------------------------

    private fun showActiveTab(focusWeb: Boolean, setAddressText: Boolean = true) {
        val tab = activeTab() ?: return
        if (paneActive) {
            for ((i, t) in tabs.withIndex()) {
                if (i == active) {
                    val w = ensureWeb(t)
                    w.visibility = View.VISIBLE
                    w.onResume()
                } else {
                    t.web?.let {
                        it.visibility = View.GONE
                        it.onPause()
                    }
                }
            }
        }
        if (setAddressText) urlBar.setText(displayUrl(tab))
        updateTabStrip()
        updateNavigationUi()
        if (focusWeb) {
            pendingWebFocus = true
            applyPendingFocus()
        }
    }

    fun selectTab(index: Int, focusWeb: Boolean = true) {
        if (index !in tabs.indices) return
        if (index == active) {
            if (focusWeb) {
                pendingWebFocus = true
                applyPendingFocus()
            }
            return
        }
        active = index
        showActiveTab(focusWeb)
        onStateChanged?.invoke()
    }

    fun selectRelativeTab(delta: Int) {
        if (tabs.size < 2) return
        val next = ((active + delta) % tabs.size + tabs.size) % tabs.size
        selectTab(next, focusWeb = true)
    }

    fun newTab(
        url: String? = null,
        focusAddress: Boolean = false,
        showIme: Boolean = false
    ): String {
        if (destroyed) return "err: pane closed"
        if (tabs.size >= MAX_TABS) {
            showStatus("Tab limit reached ($MAX_TABS)")
            return "err: tab limit ($MAX_TABS)"
        }
        val tab = Tab()
        val raw = url?.trim().orEmpty()
        if (raw.isNotEmpty()) {
            val resolved = resolveUrl(raw) ?: return "err: bad URL"
            tab.isHome = false
            tab.url = resolved
            tab.title = hostLabel(resolved)
        }
        tabs.add(tab)
        active = tabs.size - 1
        showActiveTab(focusWeb = !focusAddress)
        if (focusAddress) {
            focusAddress(showIme)
        } else if (paneActive) {
            tab.web?.requestFocus()
        }
        onStateChanged?.invoke()
        return "ok: new tab (${tabs.size})"
    }

    fun closeActiveTab(): String = closeTab(active)

    private fun closeTab(index: Int): String {
        if (index !in tabs.indices) return "err: no tab"
        if (tabs.size <= 1) {
            showStatus("Last tab (Alt+W closes pane)")
            return "err: last tab"
        }
        val wasActive = index == active
        val tab = tabs.removeAt(index)
        tab.web?.let { w ->
            try {
                webHost.removeView(w)
                w.stopLoading()
                w.onPause()
                w.destroy()
            } catch (_: Throwable) {
            }
        }
        tab.web = null
        if (wasActive) {
            active = index.coerceAtMost(tabs.size - 1)
            showActiveTab(focusWeb = paneActive)
        } else {
            if (index < active) active -= 1
            updateTabStrip()
            updateNavigationUi()
        }
        onStateChanged?.invoke()
        return "ok: closed tab (${tabs.size})"
    }

    // ------------------------- navigation / focus / state -------------------------

    fun back(): Boolean {
        val web = activeTab()?.web ?: return false
        if (!web.canGoBack()) return false
        web.goBack()
        return true
    }

    fun forward(): Boolean {
        val web = activeTab()?.web ?: return false
        if (!web.canGoForward()) return false
        web.goForward()
        return true
    }

    fun reload(): Boolean {
        val tab = activeTab() ?: return false
        val web = tab.web
        if (web == null) {
            if (!paneActive) return false
            ensureWeb(tab)
        } else {
            tab.loading = true
            tab.progress = 10
            web.reload()
        }
        updateNavigationUi()
        return true
    }

    fun stop(): Boolean {
        val tab = activeTab() ?: return false
        val web = tab.web ?: return false
        web.stopLoading()
        tab.loading = false
        tab.progress = 0
        updateNavigationUi()
        return true
    }

    fun home(): Boolean {
        val tab = activeTab() ?: return false
        tab.isHome = true
        tab.url = ""
        tab.title = "New tab"
        tab.loading = true
        tab.progress = 10
        urlBar.setText("")
        val web = tab.web
        if (web == null) {
            if (paneActive) ensureWeb(tab)
        } else {
            loadHomeContent(web)
        }
        updateTabStrip()
        updateNavigationUi()
        onStateChanged?.invoke()
        if (paneActive) {
            val w = tab.web
            w?.post { if (!destroyed && activeTab()?.web === w) w.requestFocus() }
        }
        return true
    }

    override fun requestViewFocus() {
        pendingWebFocus = true
        if (paneActive) {
            val tab = activeTab() ?: return
            ensureWeb(tab)
            applyPendingFocus()
        }
    }

    private fun applyPendingFocus() {
        if (!pendingWebFocus || !paneActive) return
        val tab = activeTab() ?: return
        val w = tab.web ?: return
        pendingWebFocus = false
        w.post { if (!destroyed && activeTab()?.web === w) w.requestFocus() }
    }

    fun focusAddress(showIme: Boolean = true) {
        pendingWebFocus = false
        urlBar.requestFocus()
        urlBar.selectAll()
        if (showIme) {
            urlBar.postDelayed({
                if (!destroyed && urlBar.hasFocus()) {
                    val imm = activity.getSystemService(Context.INPUT_METHOD_SERVICE) as InputMethodManager
                    imm.showSoftInput(urlBar, InputMethodManager.SHOW_IMPLICIT)
                }
            }, 80)
        }
    }

    fun isAddressFocused(): Boolean = urlBar.hasFocus()

    fun isLoading(): Boolean = activeTab()?.loading == true

    private fun hideIme() {
        val imm = activity.getSystemService(Context.INPUT_METHOD_SERVICE) as InputMethodManager
        imm.hideSoftInputFromWindow(urlBar.windowToken, 0)
    }

    override fun showSoftKeyboard() {
        focusAddress(true)
    }

    override fun displayName(): String = "web"

    override fun stateUrl(): String? {
        val tab = activeTab() ?: return null
        return if (!tab.isHome && tab.url.isNotEmpty()) tab.url else null
    }

    override fun stateUrls(): List<String> =
        tabs.map { if (it.isHome) "" else it.url }

    override fun stateActiveTab(): Int = active

    override fun onTrimMemory(level: Int) {
        val critical = level == ComponentCallbacks2.TRIM_MEMORY_RUNNING_CRITICAL ||
            level >= ComponentCallbacks2.TRIM_MEMORY_MODERATE
        if (level >= ComponentCallbacks2.TRIM_MEMORY_RUNNING_LOW) {
            val cur = activeTab()
            var hidden = 0
            var evicted = 0
            for (t in tabs) {
                if (t !== cur && t.web != null) {
                    val w = t.web
                    if (critical && w != null) {
                        try {
                            webHost.removeView(w)
                            w.stopLoading()
                            w.onPause()
                            w.destroy()
                        } catch (_: Throwable) {
                        }
                        t.web = null
                        t.loading = false
                        evicted++
                    } else {
                        try {
                            w?.clearCache(true)
                        } catch (_: Throwable) {
                        }
                    }
                    hidden++
                }
            }
            Log.i(
                "X5",
                "browser trim level=$level tabs=${tabs.size} hiddenWebViews=$hidden evicted=$evicted"
            )
        }
        if (level >= ComponentCallbacks2.TRIM_MEMORY_UI_HIDDEN) {
            try {
                CookieManager.getInstance().flush()
            } catch (_: Throwable) {
            }
        }
    }

    fun onFileChooserResult(resultCode: Int, data: Intent?) {
        val cb = fileCallback ?: return
        fileCallback = null
        val uris = if (resultCode == Activity.RESULT_OK) {
            WebChromeClient.FileChooserParams.parseResult(resultCode, data)
        } else {
            null
        }
        cb.onReceiveValue(uris)
    }

    private fun showStatus(msg: String, holdMs: Long = 3500) {
        statusHide?.let { mainHandler.removeCallbacks(it) }
        statusHide = null
        statusBar.text = msg
        statusBar.visibility = View.VISIBLE
        if (holdMs > 0) {
            val r = Runnable {
                statusHide = null
                if (!destroyed) {
                    statusBar.visibility = View.GONE
                    statusBar.text = ""
                }
            }
            statusHide = r
            mainHandler.postDelayed(r, holdMs)
        }
    }

    // ------------------------- downloads -------------------------

    private fun startDownload(
        rawUrl: String,
        userAgent: String?,
        contentDisposition: String?,
        mimetype: String?,
        contentLength: Long
    ) {
        val url = rawUrl.trim()
        if (url.isEmpty()) return
        val lower = url.lowercase(Locale.ROOT)
        if (!lower.startsWith("http://") && !lower.startsWith("https://") &&
            !lower.startsWith("data:")
        ) {
            showStatus("Download not supported: ${url.take(40)}")
            return
        }
        val fallbackExt = run {
            val mime = mimetype?.substringBefore(';')?.trim()?.lowercase(Locale.ROOT)
                ?.ifEmpty { null }
                ?: if (lower.startsWith("data:")) {
                    lower.substringAfter("data:").substringBefore(',')
                        .substringBefore(';').trim().ifEmpty { null }
                } else {
                    null
                }
            if (mime != null) MimeTypeMap.getSingleton().getExtensionFromMimeType(mime) else null
        }
        val fallbackName = if (!fallbackExt.isNullOrBlank()) "download.$fallbackExt" else "download.bin"
        val rawName = filenameFromDisposition(contentDisposition)
            ?: filenameFromUrl(url)
            ?: fallbackName
        val name = sanitizeName(rawName)
        val dir = StorageAccess.writableDownloadsDir(activity)
        val usePublicPosix = dir.absolutePath == StorageAccess.downloadsDir().absolutePath
        val dest = uniqueFile(dir, name)
        val serial = ++downloadSerial
        val tmp = File(activity.cacheDir, ".x5dl-$serial.part")
        if (contentLength > 0) {
            showStatus("Downloading ${dest.name} ($contentLength bytes)...", 0)
        } else {
            showStatus("Downloading ${dest.name}...", 0)
        }
        downloadExecutor.execute {
            try {
                val total = if (lower.startsWith("data:")) {
                    writeDataUrl(url, tmp)
                } else {
                    fetchHttp(url, userAgent, tmp, dest.name)
                }
                val savedLabel = if (usePublicPosix) {
                    if (!tmp.renameTo(dest)) {
                        tmp.copyTo(dest, overwrite = true)
                        tmp.delete()
                    }
                    "Download/${dest.name}"
                } else if (android.os.Build.VERSION.SDK_INT >= android.os.Build.VERSION_CODES.Q) {
                    val values = android.content.ContentValues().apply {
                        put(android.provider.MediaStore.Downloads.DISPLAY_NAME, name)
                        if (!mimetype.isNullOrBlank()) {
                            put(android.provider.MediaStore.Downloads.MIME_TYPE, mimetype.substringBefore(';').trim())
                        }
                        put(android.provider.MediaStore.Downloads.IS_PENDING, 1)
                    }
                    val resolver = activity.contentResolver
                    val uri = resolver.insert(
                        android.provider.MediaStore.Downloads.EXTERNAL_CONTENT_URI, values
                    )
                    if (uri != null) {
                        resolver.openOutputStream(uri)?.use { out ->
                            tmp.inputStream().use { input -> input.copyTo(out) }
                        }
                        values.clear()
                        values.put(android.provider.MediaStore.Downloads.IS_PENDING, 0)
                        resolver.update(uri, values, null, null)
                        tmp.delete()
                        "Download/$name"
                    } else {
                        tmp.copyTo(dest, overwrite = true)
                        tmp.delete()
                        "Downloads/${dest.name}"
                    }
                } else {
                    if (!tmp.renameTo(dest)) {
                        tmp.copyTo(dest, overwrite = true)
                        tmp.delete()
                    }
                    "Downloads/${dest.name}"
                }
                activity.runOnUiThread {
                    if (!destroyed) {
                        showStatus("Saved $savedLabel ($total bytes)", 4000)
                    }
                }
            } catch (e: Exception) {
                tmp.delete()
                val msg = e.message ?: e.javaClass.simpleName
                activity.runOnUiThread {
                    if (!destroyed) showStatus("Download failed: $msg", 4000)
                }
            }
        }
    }

    private fun fetchHttp(
        urlStr: String,
        userAgent: String?,
        out: File,
        displayName: String
    ): Long {
        var current = urlStr
        for (hop in 0..5) {
            val conn = URL(current).openConnection() as HttpURLConnection
            try {
                conn.instanceFollowRedirects = false
                conn.connectTimeout = 15000
                conn.readTimeout = 30000
                conn.requestMethod = "GET"
                if (!userAgent.isNullOrEmpty()) {
                    conn.setRequestProperty("User-Agent", userAgent)
                }
                CookieManager.getInstance().getCookie(current)?.let {
                    conn.setRequestProperty("Cookie", it)
                }
                val code = conn.responseCode
                if (code in 300..399) {
                    val loc = conn.getHeaderField("Location")
                    if (loc.isNullOrBlank()) throw IllegalStateException("HTTP $code")
                    current = URL(URL(current), loc).toString()
                    continue
                }
                if (code !in 200..299) throw IllegalStateException("HTTP $code")
                val totalLen = conn.contentLengthLong
                var written = 0L
                var lastPct = -1
                conn.inputStream.use { input ->
                    BufferedOutputStream(FileOutputStream(out), 16384).use { os ->
                        val buf = ByteArray(16384)
                        while (true) {
                            val n = input.read(buf)
                            if (n <= 0) break
                            os.write(buf, 0, n)
                            written += n
                            if (totalLen > 0) {
                                val pct = ((written * 100) / totalLen).toInt().coerceIn(0, 100)
                                if (pct != lastPct && (pct == 100 || pct >= lastPct + 10)) {
                                    lastPct = pct
                                    activity.runOnUiThread {
                                        if (!destroyed) {
                                            showStatus("Downloading $displayName $pct%", 0)
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                return written
            } finally {
                conn.disconnect()
            }
        }
        throw IllegalStateException("too many redirects")
    }

    private fun writeDataUrl(url: String, out: File): Long {
        val comma = url.indexOf(',')
        if (comma < 0) throw IllegalArgumentException("bad data URL")
        val meta = url.substring(5, comma)
        val payload = url.substring(comma + 1)
        val bytes = if (meta.contains(";base64", ignoreCase = true)) {
            Base64.decode(payload, Base64.DEFAULT)
        } else {
            URLDecoder.decode(payload, "UTF-8").toByteArray(Charsets.UTF_8)
        }
        FileOutputStream(out).use { it.write(bytes) }
        return bytes.size.toLong()
    }

    private fun filenameFromDisposition(cd: String?): String? {
        if (cd.isNullOrBlank()) return null
        val star = Regex("filename\\*\\s*=\\s*([^;]+)", RegexOption.IGNORE_CASE)
            .find(cd)?.groupValues?.getOrNull(1)?.trim()?.trim('"')
        if (!star.isNullOrEmpty()) {
            val parts = star.split("''", limit = 2)
            val encoded = if (parts.size == 2) parts[1] else star
            try {
                return URLDecoder.decode(encoded, "UTF-8")
            } catch (_: Exception) {
            }
        }
        val m = Regex("filename\\s*=\\s*(\"([^\"]*)\"|[^;]+)", RegexOption.IGNORE_CASE).find(cd)
            ?: return null
        val quoted = m.groupValues.getOrNull(2).orEmpty()
        val value = if (quoted.isNotEmpty()) quoted else m.groupValues[1]
        return value.trim().trim('"').ifEmpty { null }
    }

    private fun filenameFromUrl(url: String): String? {
        return try {
            val u = URL(url)
            val seg = u.path.orEmpty().trimEnd('/').substringAfterLast('/')
            if (seg.isEmpty()) null else URLDecoder.decode(seg, "UTF-8")
        } catch (_: Exception) {
            null
        }
    }

    private fun sanitizeName(raw: String): String {
        var name = raw.trim().trim('"')
        name = name.substringAfterLast('/').substringAfterLast('\\')
        name = name.replace(Regex("[\\x00-\\x1f\\\\/:*?\"<>|]"), "_")
        name = name.trim().trim('.')
        if (name.isEmpty()) name = "download.bin"
        if (name.length > 100) {
            val dot = name.lastIndexOf('.')
            name = if (dot > 0 && dot > name.length - 12) {
                name.substring(0, 90) + name.substring(dot)
            } else {
                name.take(100)
            }
        }
        return name
    }

    private fun uniqueFile(dir: File, name: String): File {
        var f = File(dir, name)
        if (!f.exists()) return f
        val dot = name.lastIndexOf('.')
        val base = if (dot > 0) name.substring(0, dot) else name
        val ext = if (dot > 0) name.substring(dot) else ""
        var i = 1
        while (true) {
            f = File(dir, "$base-$i$ext")
            if (!f.exists()) return f
            i++
        }
    }

    override fun destroy() {
        if (destroyed) return
        destroyed = true
        statusHide?.let { mainHandler.removeCallbacks(it) }
        statusHide = null
        try {
            fileCallback?.onReceiveValue(null)
        } catch (_: Throwable) {
        }
        fileCallback = null
        activity.cancelFileChooser(this)
        for (t in tabs) {
            t.web?.let { w ->
                try {
                    webHost.removeView(w)
                    w.stopLoading()
                    w.onPause()
                    w.destroy()
                } catch (_: Throwable) {
                }
            }
            t.web = null
        }
        tabs.clear()
        downloadExecutor.shutdownNow()
        try {
            CookieManager.getInstance().flush()
        } catch (_: Throwable) {
        }
    }

    companion object {
        const val MAX_TABS = 6
        private const val HOME_HTML = """
<!doctype html><html><head><title>X5 Browser</title>
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta name="color-scheme" content="dark">
<style>
body{margin:0;background:#0b0f14;color:#e6edf3;font-family:sans-serif;display:flex;
align-items:center;justify-content:center;height:100vh;text-align:center}
.box{padding:20px;max-width:520px}
h1{font-size:21px;margin:0 0 10px;color:#58a6ff}
p{font-size:13px;color:#8b949e;line-height:1.55;margin:6px 0}
code{background:#161b22;padding:2px 5px;border-radius:3px;color:#e6edf3}
</style></head><body><div class="box">
<h1>X5 Browser</h1>
<p>Type a URL or search in the bar above, or press <code>Ctrl+L</code>.
Local X5 files open from <code>~/path</code> or <code>/path</code>
(for example <code>/Downloads/file.txt</code>).</p>
<p>Keyboard: <code>Ctrl+T</code> new tab, <code>Ctrl+W</code> close tab,
<code>Ctrl+PageUp/PageDown</code> switch tab, <code>Ctrl+R</code> reload,
<code>Ctrl+[</code> / <code>Ctrl+]</code> back / forward.</p>
</div></body></html>
"""
    }
}
