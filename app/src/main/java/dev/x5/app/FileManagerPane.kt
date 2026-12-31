package dev.x5.app

import android.content.Context
import android.graphics.Color
import android.graphics.Typeface
import android.os.Handler
import android.os.Looper
import android.text.InputType
import android.text.TextUtils
import android.util.TypedValue
import android.view.Gravity
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import android.widget.BaseAdapter
import android.widget.EditText
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.ListView
import android.widget.TextView
import java.io.File
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale
import java.util.concurrent.ExecutorService
import java.util.concurrent.Executors

/**
 * Lightweight GUI file manager panel inside the tiling window.
 * Uses the shared Rust file operations layer via [FileOps] (`libx5fm.so --op`)
 * and accesses real device storage (/storage/emulated/0) when granted.
 */
class FileManagerPane(
    private val activity: MainActivity,
    initialPath: String? = null
) : Pane("files") {
    private enum class PromptMode { NONE, MKDIR, RENAME, DELETE }
    private enum class ClipMode { COPY, MOVE }

    private data class TreeItem(val label: String, val path: String, val indent: Int, val isBookmark: Boolean)

    private val root: LinearLayout
    private lateinit var toolbar: LinearLayout
    private lateinit var actionsScroll: HorizontalScrollView
    private val pathText: TextView
    private val permBtn: TextView
    private val treeList: ListView
    private val fileList: ListView
    private val promptBar: LinearLayout
    private val promptLabel: TextView
    private val promptInput: EditText
    private val statusBar: TextView

    private val mainHandler = Handler(Looper.getMainLooper())
    private val ioExecutor: ExecutorService =
        Executors.newSingleThreadExecutor { r ->
            Thread(r, "x5-fm-io").apply { isDaemon = true }
        }

    var onStateChanged: (() -> Unit)? = null

    private var currentDir: String
    private var showHidden = false
    private var entries: List<FileOps.Entry> = emptyList()
    private var treeItems: List<TreeItem> = emptyList()
    private var selectedIndex = 0
    private var treeIndex = 0
    private var treeFocused = false
    private var destroyed = false

    private var clipPath: String? = null
    private var clipMode: ClipMode = ClipMode.COPY
    private var promptMode: PromptMode = PromptMode.NONE
    private var promptTarget: String? = null
    private var statusHold: Runnable? = null

    private val dateFmt = SimpleDateFormat("yyyy-MM-dd HH:mm", Locale.US)

    override val view: View get() = root

    private val fileAdapter = object : BaseAdapter() {
        override fun getCount(): Int = entries.size
        override fun getItem(position: Int): Any = entries[position]
        override fun getItemId(position: Int): Long = position.toLong()
        override fun getView(position: Int, convertView: View?, parent: ViewGroup?): View {
            val row = (convertView as? LinearLayout) ?: LinearLayout(activity).apply {
                orientation = LinearLayout.HORIZONTAL
                gravity = Gravity.CENTER_VERTICAL
                setPadding(dp(8), dp(5), dp(8), dp(5))
                descendantFocusability = ViewGroup.FOCUS_BLOCK_DESCENDANTS
                val tag = TextView(activity).apply {
                    setTextSize(TypedValue.COMPLEX_UNIT_SP, 10f)
                    typeface = Typeface.MONOSPACE
                    gravity = Gravity.CENTER
                    layoutParams = LinearLayout.LayoutParams(dp(20), ViewGroup.LayoutParams.WRAP_CONTENT)
                }
                val name = TextView(activity).apply {
                    setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f)
                    typeface = Typeface.MONOSPACE
                    maxLines = 1
                    ellipsize = TextUtils.TruncateAt.END
                    layoutParams = LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f).apply {
                        leftMargin = dp(4)
                        rightMargin = dp(6)
                    }
                }
                val meta = TextView(activity).apply {
                    setTextSize(TypedValue.COMPLEX_UNIT_SP, 10f)
                    typeface = Typeface.MONOSPACE
                    setTextColor(Theme.muted)
                    maxLines = 1
                }
                addView(tag)
                addView(name)
                addView(meta)
            }
            val e = entries[position]
            val selected = position == selectedIndex && !treeFocused
            row.setBackgroundColor(
                when {
                    selected -> Theme.selection
                    position == selectedIndex -> Theme.border
                    else -> Color.TRANSPARENT
                }
            )
            val tag = row.getChildAt(0) as TextView
            val name = row.getChildAt(1) as TextView
            val meta = row.getChildAt(2) as TextView

            tag.text = when {
                e.isDir -> "D"
                e.isSymlink -> "L"
                else -> "F"
            }
            tag.setTextColor(
                when {
                    e.isDir -> Theme.accent
                    e.isSymlink -> 0xFF56D4DD.toInt()
                    else -> Theme.muted
                }
            )
            name.text = if (e.isDir) "${e.name}/" else if (e.isSymlink) "${e.name}@" else e.name
            name.setTextColor(
                when {
                    selected -> Theme.fg
                    e.isDir -> Theme.accent
                    else -> Theme.fg
                }
            )
            val sizeStr = if (e.isDir) "<DIR>" else FileOps.formatSize(e.size)
            meta.text = if (e.mtime > 0) {
                "$sizeStr  ${dateFmt.format(Date(e.mtime * 1000L))}"
            } else {
                sizeStr
            }
            return row
        }
    }

    private val treeAdapter = object : BaseAdapter() {
        override fun getCount(): Int = treeItems.size
        override fun getItem(position: Int): Any = treeItems[position]
        override fun getItemId(position: Int): Long = position.toLong()
        override fun getView(position: Int, convertView: View?, parent: ViewGroup?): View {
            val tv = (convertView as? TextView) ?: TextView(activity).apply {
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 11f)
                typeface = Typeface.MONOSPACE
                maxLines = 1
                ellipsize = TextUtils.TruncateAt.END
                setPadding(dp(6), dp(5), dp(6), dp(5))
            }
            val item = treeItems[position]
            val selected = position == treeIndex && treeFocused
            val isCurrent = item.path == currentDir
            tv.setPadding(dp(6 + item.indent * 10), dp(5), dp(6), dp(5))
            tv.text = item.label
            tv.setBackgroundColor(
                when {
                    selected -> Theme.selection
                    isCurrent -> Theme.border
                    else -> Color.TRANSPARENT
                }
            )
            tv.setTextColor(
                when {
                    selected -> Theme.fg
                    item.isBookmark -> Theme.accent
                    isCurrent -> Theme.fg
                    else -> Theme.muted
                }
            )
            return tv
        }
    }

    init {
        val candidate = initialPath?.trim()?.takeIf { it.isNotEmpty() }?.let { File(it) }
        val cfgPath = LayerConfig.filesStartPath.takeIf { it.isNotEmpty() }
        val cfgCandidate = cfgPath?.let { raw ->
            when {
                raw.startsWith("~/") -> File(activity.filesDir, raw.substring(2))
                raw.startsWith("/") -> File(raw)
                else -> File(activity.filesDir, raw)
            }
        }
        showHidden = LayerConfig.filesShowHidden
        currentDir = when {
            candidate != null && candidate.isDirectory && candidate.canRead() -> candidate.absolutePath
            cfgCandidate != null && cfgCandidate.isDirectory && cfgCandidate.canRead() -> cfgCandidate.absolutePath
            else -> StorageAccess.defaultBrowseRoot(activity).absolutePath
        }

        root = LinearLayout(activity).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(TerminalView.BG_COLOR)
            defaultFocusHighlightEnabled = false
            isFocusable = true
            isFocusableInTouchMode = true
        }

        // Toolbar.
        toolbar = LinearLayout(activity).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setBackgroundColor(Theme.panel)
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, dp(32)
            )
        }
        fun tb(label: String, desc: String, action: () -> Unit): TextView =
            TextView(activity).apply {
                text = label
                contentDescription = desc
                gravity = Gravity.CENTER
                setTextSize(TypedValue.COMPLEX_UNIT_SP, 11f)
                setTextColor(Theme.fg)
                setPadding(dp(7), 0, dp(7), 0)
                layoutParams = LinearLayout.LayoutParams(
                    ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.MATCH_PARENT
                )
                isFocusable = false
                isClickable = true
                setOnClickListener { action() }
            }
        toolbar.addView(tb("\u2191", "Parent") { goUp() })
        toolbar.addView(tb("SD", "Device storage") { navigateTo(StorageAccess.sharedStorageRoot().absolutePath) })
        toolbar.addView(tb("DL", "Downloads") { navigateTo(StorageAccess.downloadsDir().absolutePath) })
        toolbar.addView(tb("~", "X5 home") { navigateTo(activity.filesDir.absolutePath) })
        toolbar.addView(tb("+D", "New folder") { beginPrompt(PromptMode.MKDIR, "") })
        toolbar.addView(tb("\u27F3", "Refresh") { refresh() })
        toolbar.addView(tb(".", "Toggle hidden") { toggleHidden() })

        val spacer = View(activity).apply {
            layoutParams = LinearLayout.LayoutParams(0, 1, 1f)
        }
        toolbar.addView(spacer)

        permBtn = TextView(activity).apply {
            text = "Grant Storage"
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 10f)
            setTextColor(Theme.warn)
            setBackgroundColor(Theme.raised)
            setPadding(dp(8), dp(3), dp(8), dp(3))
            isFocusable = false
            isClickable = true
            setOnClickListener { StorageAccess.requestAllFilesAccess(activity) }
        }
        toolbar.addView(permBtn)
        root.addView(toolbar)

        // Path bar.
        pathText = TextView(activity).apply {
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 11f)
            typeface = Typeface.MONOSPACE
            setTextColor(Theme.muted)
            setBackgroundColor(Theme.panelAlt)
            setPadding(dp(8), dp(3), dp(8), dp(3))
            maxLines = 1
            ellipsize = TextUtils.TruncateAt.START
        }
        root.addView(
            pathText,
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
            )
        )

        // Split body: directory tree / bookmarks (left) + file list (right).
        val body = LinearLayout(activity).apply {
            orientation = LinearLayout.HORIZONTAL
            layoutParams = LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, 0, 1f
            )
        }
        treeList = ListView(activity).apply {
            adapter = treeAdapter
            dividerHeight = 0
            setBackgroundColor(Theme.panelAlt)
            isFocusable = false
            defaultFocusHighlightEnabled = false
            setOnItemClickListener { _, _, pos, _ ->
                treeIndex = pos
                treeFocused = false
                treeItems.getOrNull(pos)?.let { navigateTo(it.path) }
            }
        }
        val divider = View(activity).apply {
            setBackgroundColor(Theme.border)
            layoutParams = LinearLayout.LayoutParams(maxOf(1, dp(1)), ViewGroup.LayoutParams.MATCH_PARENT)
        }
        fileList = ListView(activity).apply {
            adapter = fileAdapter
            dividerHeight = 0
            setBackgroundColor(TerminalView.BG_COLOR)
            isFocusable = false
            defaultFocusHighlightEnabled = false
            setOnItemClickListener { _, _, pos, _ ->
                treeFocused = false
                selectedIndex = pos
                fileAdapter.notifyDataSetChanged()
                openSelected(preferBrowser = false)
            }
            setOnItemLongClickListener { _, _, pos, _ ->
                treeFocused = false
                selectedIndex = pos
                fileAdapter.notifyDataSetChanged()
                updateStatus()
                true
            }
        }
        body.addView(treeList, LinearLayout.LayoutParams(dp(128), ViewGroup.LayoutParams.MATCH_PARENT))
        body.addView(divider)
        body.addView(fileList, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.MATCH_PARENT, 1f))
        root.addView(body)

        // Inline prompt bar (mkdir / rename / delete confirmation).
        promptBar = LinearLayout(activity).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setBackgroundColor(Theme.raised)
            setPadding(dp(8), dp(4), dp(8), dp(4))
            visibility = View.GONE
        }
        promptLabel = TextView(activity).apply {
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 11f)
            setTextColor(Theme.accent)
            setPadding(0, 0, dp(6), 0)
        }
        promptInput = EditText(activity).apply {
            setSingleLine(true)
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 12f)
            setTextColor(Theme.fg)
            setHintTextColor(Theme.muted)
            setHighlightColor(TerminalView.SELECTION_BG)
            setBackgroundColor(Theme.bg)
            setPadding(dp(6), dp(3), dp(6), dp(3))
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
            imeOptions = EditorInfo.IME_ACTION_DONE
            defaultFocusHighlightEnabled = false
            setOnEditorActionListener { _, actionId, ev ->
                if (actionId == EditorInfo.IME_ACTION_DONE ||
                    (ev != null && ev.action == KeyEvent.ACTION_DOWN &&
                        (ev.keyCode == KeyEvent.KEYCODE_ENTER || ev.keyCode == KeyEvent.KEYCODE_NUMPAD_ENTER))
                ) {
                    submitPrompt()
                    true
                } else {
                    false
                }
            }
            setOnKeyListener { _, keyCode, ev ->
                if (ev.action != KeyEvent.ACTION_DOWN) return@setOnKeyListener false
                when (keyCode) {
                    KeyEvent.KEYCODE_ENTER, KeyEvent.KEYCODE_NUMPAD_ENTER -> {
                        submitPrompt()
                        true
                    }
                    KeyEvent.KEYCODE_ESCAPE -> {
                        cancelPrompt()
                        true
                    }
                    else -> false
                }
            }
        }
        promptBar.addView(promptLabel)
        promptBar.addView(promptInput, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.WRAP_CONTENT, 1f))
        root.addView(
            promptBar,
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
            )
        )

        // Compact secondary touch action bar.
        actionsScroll = HorizontalScrollView(activity).apply {
            isHorizontalScrollBarEnabled = false
            setBackgroundColor(Theme.panel)
        }
        val actionsRow = LinearLayout(activity).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
        }
        fun ab(label: String, action: () -> Unit) {
            actionsRow.addView(
                TextView(activity).apply {
                    text = label
                    setTextSize(TypedValue.COMPLEX_UNIT_SP, 10f)
                    setTextColor(Theme.fg)
                    setPadding(dp(8), dp(5), dp(8), dp(5))
                    isFocusable = false
                    isClickable = true
                    setOnClickListener { action() }
                }
            )
        }
        ab("Open") { openSelected(preferBrowser = false) }
        ab("Web") { openSelected(preferBrowser = true) }
        ab("Term") { openSelectedInTerminal() }
        ab("Copy") { markClipboard(ClipMode.COPY) }
        ab("Move") { markClipboard(ClipMode.MOVE) }
        ab("Paste") { pasteClipboard() }
        ab("Ren") { beginRename() }
        ab("Mkdir") { beginPrompt(PromptMode.MKDIR, "") }
        ab("Del") { beginDelete() }
        actionsScroll.addView(actionsRow)
        root.addView(
            actionsScroll,
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
            )
        )

        // Status line.
        statusBar = TextView(activity).apply {
            setTextSize(TypedValue.COMPLEX_UNIT_SP, 10f)
            typeface = Typeface.MONOSPACE
            setTextColor(Theme.muted)
            setBackgroundColor(Theme.panelAlt)
            setPadding(dp(8), dp(2), dp(8), dp(3))
            maxLines = 1
            ellipsize = TextUtils.TruncateAt.END
        }
        root.addView(
            statusBar,
            LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
            )
        )

        root.setOnKeyListener { _, keyCode, ev ->
            if (ev.action != KeyEvent.ACTION_DOWN) return@setOnKeyListener false
            handleKey(ev, keyCode)
        }

        updatePermissionBadge()
        rebuildTree()
        refresh()
    }

    private fun dp(v: Int): Int =
        (v * activity.resources.displayMetrics.density + 0.5f).toInt()

    private fun updatePermissionBadge() {
        permBtn.visibility = if (StorageAccess.hasAllFilesAccess(activity)) View.GONE else View.VISIBLE
    }

    override fun applyLayerConfig() {
        root.setBackgroundColor(Theme.bg)
        toolbar.setBackgroundColor(Theme.panel)
        pathText.setTextColor(Theme.muted)
        pathText.setBackgroundColor(Theme.panelAlt)
        treeList.setBackgroundColor(Theme.panelAlt)
        fileList.setBackgroundColor(Theme.bg)
        promptBar.setBackgroundColor(Theme.raised)
        promptLabel.setTextColor(Theme.accent)
        promptInput.setTextColor(Theme.fg)
        promptInput.setHintTextColor(Theme.muted)
        promptInput.setHighlightColor(Theme.selection)
        promptInput.setBackgroundColor(Theme.bg)
        actionsScroll.setBackgroundColor(Theme.panel)
        statusBar.setTextColor(Theme.muted)
        statusBar.setBackgroundColor(Theme.panelAlt)
        permBtn.setTextColor(Theme.warn)
        permBtn.setBackgroundColor(Theme.raised)
        showHidden = LayerConfig.filesShowHidden
        refresh()
    }

    override fun onStoragePermissionChanged() {
        updatePermissionBadge()
        rebuildTree()
        if (currentDir == activity.filesDir.absolutePath && StorageAccess.hasAllFilesAccess(activity)) {
            refresh()
        } else {
            refresh()
        }
    }

    override fun requestViewFocus() {
        if (promptMode != PromptMode.NONE) {
            promptInput.requestFocus()
        } else {
            root.requestFocus()
        }
    }

    override fun statePath(): String = currentDir

    override fun displayName(): String {
        val shared = StorageAccess.sharedStorageRoot().absolutePath
        return when {
            currentDir == shared -> "storage"
            currentDir == activity.filesDir.absolutePath -> "x5home"
            else -> File(currentDir).name.ifEmpty { "/" }
        }
    }

    // ------------------------- navigation & listing -------------------------

    private fun rebuildTree() {
        val list = ArrayList<TreeItem>()
        val hasShared = StorageAccess.hasAllFilesAccess(activity)
        val sd = StorageAccess.sharedStorageRoot()
        val dl = StorageAccess.downloadsDir()
        val docs = StorageAccess.documentsDir()
        val home = activity.filesDir
        list.add(TreeItem(if (hasShared) "Storage" else "Storage*", sd.absolutePath, 0, true))
        list.add(TreeItem("Download", dl.absolutePath, 0, true))
        list.add(TreeItem("Documents", docs.absolutePath, 0, true))
        list.add(TreeItem("X5 Home", home.absolutePath, 0, true))

        val cur = File(currentDir)
        val curLabel = cur.name.ifEmpty { "/" }
        list.add(TreeItem("> $curLabel", cur.absolutePath, 0, false))
        for (e in entries) {
            if (e.isDir) {
                list.add(TreeItem("${e.name}/", File(cur, e.name).absolutePath, 1, false))
            }
        }
        treeItems = list
        if (treeIndex >= treeItems.size) treeIndex = maxOf(0, treeItems.size - 1)
        treeAdapter.notifyDataSetChanged()
    }

    fun navigateTo(path: String, keepName: String? = null) {
        val normalized = try {
            File(path).canonicalPath
        } catch (_: Exception) {
            path
        }
        currentDir = normalized
        selectedIndex = 0
        refresh(keepName)
        onStateChanged?.invoke()
    }

    private fun goUp() {
        val cur = File(currentDir)
        val parent = cur.parentFile ?: return
        if (parent.absolutePath == cur.absolutePath) return
        navigateTo(parent.absolutePath, keepName = cur.name)
    }

    private fun toggleHidden() {
        showHidden = !showHidden
        refresh(selectedEntry()?.name)
        setStatus("Hidden files: ${if (showHidden) "on" else "off"}")
    }

    fun refresh(keepName: String? = null) {
        val dir = currentDir
        val hid = showHidden
        pathText.text = dir
        ioExecutor.execute {
            val (list, err) = FileOps.listDir(activity, dir, hid)
            mainHandler.post {
                if (destroyed || dir != currentDir) return@post
                if (err != null) {
                    entries = emptyList()
                    selectedIndex = 0
                    fileAdapter.notifyDataSetChanged()
                    rebuildTree()
                    val hint = if (!StorageAccess.hasAllFilesAccess(activity) &&
                        dir.startsWith(StorageAccess.sharedStorageRoot().absolutePath)
                    ) {
                        " (tap Grant Storage)"
                    } else {
                        ""
                    }
                    setStatus("Error: $err$hint")
                } else {
                    entries = list
                    if (keepName != null) {
                        val idx = list.indexOfFirst { it.name == keepName }
                        if (idx >= 0) selectedIndex = idx
                    }
                    selectedIndex = if (list.isEmpty()) 0 else selectedIndex.coerceIn(0, list.size - 1)
                    fileAdapter.notifyDataSetChanged()
                    fileList.setSelection(selectedIndex)
                    rebuildTree()
                    updateStatus()
                }
            }
        }
    }

    private fun selectedEntry(): FileOps.Entry? = entries.getOrNull(selectedIndex)

    private fun selectedPath(): String? =
        selectedEntry()?.let { File(currentDir, it.name).absolutePath }

    // ------------------------- actions -------------------------

    private fun openSelected(preferBrowser: Boolean) {
        if (treeFocused) {
            treeItems.getOrNull(treeIndex)?.let {
                treeFocused = false
                navigateTo(it.path)
            }
            return
        }
        val entry = selectedEntry() ?: return
        val full = File(currentDir, entry.name).absolutePath
        if (entry.isDir) {
            navigateTo(full)
            return
        }
        val ext = entry.name.substringAfterLast('.', "").lowercase(Locale.ROOT)
        val browserFriendly = ext in setOf(
            "html", "htm", "svg", "txt", "md", "json", "xml", "css", "js", "log",
            "png", "jpg", "jpeg", "gif", "webp", "pdf"
        )
        if (preferBrowser || browserFriendly) {
            activity.openFileInBrowser(full)
            setStatus("Opened ${entry.name} in browser")
        } else {
            activity.openInTerminal(currentDir)
            setStatus("Opened terminal in $currentDir")
        }
    }

    private fun openSelectedInTerminal() {
        val entry = selectedEntry()
        val dir = if (entry != null && entry.isDir) {
            File(currentDir, entry.name).absolutePath
        } else {
            currentDir
        }
        activity.openInTerminal(dir)
        setStatus("Opened terminal in $dir")
    }

    private fun markClipboard(mode: ClipMode) {
        val p = selectedPath() ?: return
        clipPath = p
        clipMode = mode
        val verb = if (mode == ClipMode.COPY) "Copied" else "Cut"
        setStatus("$verb: ${File(p).name} (press p to paste)")
    }

    private fun pasteClipboard() {
        val src = clipPath ?: run {
            setStatus("Clipboard empty")
            return
        }
        val mode = clipMode
        val dstDir = currentDir
        setStatus(if (mode == ClipMode.COPY) "Copying..." else "Moving...")
        ioExecutor.execute {
            val res = if (mode == ClipMode.COPY) {
                FileOps.copy(activity, src, dstDir)
            } else {
                FileOps.move(activity, src, dstDir)
            }
            mainHandler.post {
                if (destroyed) return@post
                if (res.ok) {
                    val dstName = File(res.output.trim()).name
                    if (mode == ClipMode.MOVE) clipPath = null
                    refresh(keepName = dstName)
                    setStatus("${if (mode == ClipMode.COPY) "Copied" else "Moved"} -> $dstName")
                } else {
                    setStatus("Error: ${res.output}")
                }
            }
        }
    }

    private fun beginRename() {
        val e = selectedEntry() ?: return
        promptTarget = File(currentDir, e.name).absolutePath
        beginPrompt(PromptMode.RENAME, e.name)
    }

    private fun beginDelete() {
        val e = selectedEntry() ?: return
        promptTarget = File(currentDir, e.name).absolutePath
        promptMode = PromptMode.DELETE
        promptLabel.text = "Delete '${e.name}'? (y/n):"
        promptInput.setText("")
        promptBar.visibility = View.VISIBLE
        promptInput.requestFocus()
    }

    private fun beginPrompt(mode: PromptMode, initial: String) {
        promptMode = mode
        promptLabel.text = when (mode) {
            PromptMode.MKDIR -> "New folder:"
            PromptMode.RENAME -> "Rename:"
            PromptMode.DELETE -> "Delete? (y/n):"
            PromptMode.NONE -> ""
        }
        promptInput.setText(initial)
        promptInput.setSelection(initial.length)
        promptBar.visibility = View.VISIBLE
        promptInput.requestFocus()
        promptInput.postDelayed({
            if (!destroyed && promptMode != PromptMode.NONE) {
                val imm = activity.getSystemService(Context.INPUT_METHOD_SERVICE) as InputMethodManager
                imm.showSoftInput(promptInput, InputMethodManager.SHOW_IMPLICIT)
            }
        }, 60)
    }

    private fun cancelPrompt() {
        promptMode = PromptMode.NONE
        promptTarget = null
        promptBar.visibility = View.GONE
        hideIme()
        root.requestFocus()
        updateStatus()
    }

    private fun submitPrompt() {
        val mode = promptMode
        val value = promptInput.text.toString().trim()
        val target = promptTarget
        cancelPrompt()
        when (mode) {
            PromptMode.MKDIR -> {
                if (value.isEmpty()) return
                val dir = currentDir
                ioExecutor.execute {
                    val res = FileOps.mkdir(activity, dir, value)
                    mainHandler.post {
                        if (destroyed) return@post
                        if (res.ok) {
                            refresh(keepName = value)
                            setStatus("Created $value")
                        } else {
                            setStatus("Error: ${res.output}")
                        }
                    }
                }
            }
            PromptMode.RENAME -> {
                if (value.isEmpty() || target == null) return
                ioExecutor.execute {
                    val res = FileOps.rename(activity, target, value)
                    mainHandler.post {
                        if (destroyed) return@post
                        if (res.ok) {
                            refresh(keepName = value)
                            setStatus("Renamed to $value")
                        } else {
                            setStatus("Error: ${res.output}")
                        }
                    }
                }
            }
            PromptMode.DELETE -> {
                if (target == null || !value.equals("y", ignoreCase = true) &&
                    !value.equals("yes", ignoreCase = true)
                ) {
                    setStatus("Delete cancelled")
                    return
                }
                ioExecutor.execute {
                    val res = FileOps.delete(activity, target)
                    mainHandler.post {
                        if (destroyed) return@post
                        if (res.ok) {
                            refresh()
                            setStatus("Deleted ${File(target).name}")
                        } else {
                            setStatus("Error: ${res.output}")
                        }
                    }
                }
            }
            PromptMode.NONE -> {}
        }
    }

    private fun hideIme() {
        val imm = activity.getSystemService(Context.INPUT_METHOD_SERVICE) as InputMethodManager
        imm.hideSoftInputFromWindow(promptInput.windowToken, 0)
    }

    private fun setStatus(msg: String) {
        statusBar.text = msg
        statusHold?.let { mainHandler.removeCallbacks(it) }
        val hold = Runnable {
            statusHold = null
            if (!destroyed) updateStatus()
        }
        statusHold = hold
        mainHandler.postDelayed(hold, 2500)
    }

    private fun updateStatus() {
        // Keep a short operation message (Copied/Moved/Error) on screen.
        if (statusHold != null) return
        val e = selectedEntry()
        val clip = clipPath?.let {
            " | ${if (clipMode == ClipMode.COPY) "C" else "X"}:${File(it).name}"
        }.orEmpty()
        val pos = if (entries.isEmpty()) "0/0" else "${selectedIndex + 1}/${entries.size}"
        val info = if (e != null) "  ${e.name}" else "  (empty)"
        statusBar.text = "$pos$info$clip"
    }

    // ------------------------- keyboard navigation -------------------------

    private fun moveSelection(delta: Int) {
        if (treeFocused) {
            if (treeItems.isEmpty()) return
            treeIndex = (treeIndex + delta).coerceIn(0, treeItems.size - 1)
            treeAdapter.notifyDataSetChanged()
            treeList.setSelection(treeIndex)
        } else {
            if (entries.isEmpty()) return
            selectedIndex = (selectedIndex + delta).coerceIn(0, entries.size - 1)
            fileAdapter.notifyDataSetChanged()
            fileList.setSelection(selectedIndex)
            updateStatus()
        }
    }

    private fun handleKey(e: KeyEvent, keyCode: Int): Boolean {
        if (promptMode != PromptMode.NONE) return false
        val ctrl = e.isCtrlPressed
        val shift = e.isShiftPressed
        if (ctrl && keyCode == KeyEvent.KEYCODE_R) {
            refresh(selectedEntry()?.name)
            return true
        }
        when (keyCode) {
            KeyEvent.KEYCODE_TAB -> {
                treeFocused = !treeFocused
                treeAdapter.notifyDataSetChanged()
                fileAdapter.notifyDataSetChanged()
                return true
            }
            KeyEvent.KEYCODE_DPAD_DOWN, KeyEvent.KEYCODE_J -> {
                moveSelection(1)
                return true
            }
            KeyEvent.KEYCODE_DPAD_UP, KeyEvent.KEYCODE_K -> {
                moveSelection(-1)
                return true
            }
            KeyEvent.KEYCODE_G -> {
                if (shift) {
                    moveSelection(Int.MAX_VALUE / 2)
                } else {
                    moveSelection(-(Int.MAX_VALUE / 2))
                }
                return true
            }
            KeyEvent.KEYCODE_DPAD_RIGHT, KeyEvent.KEYCODE_L, KeyEvent.KEYCODE_ENTER,
            KeyEvent.KEYCODE_NUMPAD_ENTER -> {
                openSelected(preferBrowser = false)
                return true
            }
            KeyEvent.KEYCODE_DPAD_LEFT, KeyEvent.KEYCODE_H, KeyEvent.KEYCODE_DEL -> {
                if (treeFocused) {
                    treeFocused = false
                    treeAdapter.notifyDataSetChanged()
                    fileAdapter.notifyDataSetChanged()
                } else {
                    goUp()
                }
                return true
            }
            KeyEvent.KEYCODE_B -> {
                openSelected(preferBrowser = true)
                return true
            }
            KeyEvent.KEYCODE_T -> {
                openSelectedInTerminal()
                return true
            }
            KeyEvent.KEYCODE_C, KeyEvent.KEYCODE_Y -> {
                markClipboard(ClipMode.COPY)
                return true
            }
            KeyEvent.KEYCODE_X, KeyEvent.KEYCODE_M -> {
                markClipboard(ClipMode.MOVE)
                return true
            }
            KeyEvent.KEYCODE_P, KeyEvent.KEYCODE_V -> {
                pasteClipboard()
                return true
            }
            KeyEvent.KEYCODE_R, KeyEvent.KEYCODE_F2 -> {
                beginRename()
                return true
            }
            KeyEvent.KEYCODE_N, KeyEvent.KEYCODE_F7 -> {
                beginPrompt(PromptMode.MKDIR, "")
                return true
            }
            KeyEvent.KEYCODE_D, KeyEvent.KEYCODE_FORWARD_DEL -> {
                beginDelete()
                return true
            }
            KeyEvent.KEYCODE_PERIOD -> {
                toggleHidden()
                return true
            }
            KeyEvent.KEYCODE_F5 -> {
                refresh(selectedEntry()?.name)
                return true
            }
            KeyEvent.KEYCODE_1 -> {
                navigateTo(StorageAccess.sharedStorageRoot().absolutePath)
                return true
            }
            KeyEvent.KEYCODE_2 -> {
                navigateTo(StorageAccess.downloadsDir().absolutePath)
                return true
            }
            KeyEvent.KEYCODE_3 -> {
                navigateTo(StorageAccess.documentsDir().absolutePath)
                return true
            }
            KeyEvent.KEYCODE_4 -> {
                navigateTo(activity.filesDir.absolutePath)
                return true
            }
        }
        return false
    }

    override fun destroy() {
        destroyed = true
        ioExecutor.shutdownNow()
    }
}
