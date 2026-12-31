package dev.x5.app

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Typeface
import android.os.Handler
import android.os.Looper
import android.text.InputType
import android.util.TypedValue
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.view.inputmethod.BaseInputConnection
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputConnection
import android.view.inputmethod.InputMethodManager
import android.widget.Toast
import java.nio.ByteBuffer
import java.nio.CharBuffer
import java.nio.charset.CodingErrorAction
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.max
import kotlin.math.min

/**
 * Terminal emulator view: char grid, scrollback, ANSI/VT escape parser,
 * alternate screen, colors, keyboard input, copy and paste, mouse wheel and
 * touch scrolling.
 */
class TerminalView(context: Context) : View(context) {
    companion object {
        const val DEFAULT_FG = -1
        const val DEFAULT_BG = -2
        val FG_COLOR: Int get() = Theme.fg
        val BG_COLOR: Int get() = Theme.bg
        val CURSOR_COLOR: Int get() = Theme.cursor
        val SELECTION_BG: Int get() = Theme.selection

        val PALETTE = IntArray(256).also { p ->
            val base = intArrayOf(
                0x000000, 0xCD0000, 0x00CD00, 0xCDCD00, 0x0000EE, 0xCD00CD, 0x00CDCD, 0xE5E5E5,
                0x7F7F7F, 0xFF0000, 0x00FF00, 0xFFFF00, 0x5C5CFF, 0xFF00FF, 0x00FFFF, 0xFFFFFF
            )
            for (i in 0 until 16) p[i] = 0xFF000000.toInt() or base[i]
            val levels = intArrayOf(0, 95, 135, 175, 215, 255)
            for (r in 0 until 6) for (g in 0 until 6) for (b in 0 until 6) {
                val idx = 16 + 36 * r + 6 * g + b
                p[idx] = 0xFF000000.toInt() or (levels[r] shl 16) or (levels[g] shl 8) or levels[b]
            }
            for (i in 0 until 24) {
                val v = 8 + i * 10
                p[232 + i] = 0xFF000000.toInt() or (v shl 16) or (v shl 8) or v
            }
        }
    }

    class Line(cols: Int) {
        var chars = CharArray(cols) { ' ' }
        var fg = IntArray(cols) { DEFAULT_FG }
        var bg = IntArray(cols) { DEFAULT_BG }

        val size: Int get() = chars.size

        fun resized(newCols: Int): Line {
            val n = Line(newCols)
            val ncopy = min(newCols, chars.size)
            System.arraycopy(chars, 0, n.chars, 0, ncopy)
            System.arraycopy(fg, 0, n.fg, 0, ncopy)
            System.arraycopy(bg, 0, n.bg, 0, ncopy)
            return n
        }

        fun copy(): Line {
            val n = Line(chars.size)
            System.arraycopy(chars, 0, n.chars, 0, chars.size)
            System.arraycopy(fg, 0, n.fg, 0, fg.size)
            System.arraycopy(bg, 0, n.bg, 0, bg.size)
            return n
        }
    }

    // Callbacks.
    var onInput: ((ByteArray) -> Unit)? = null
    var onResize: ((Int, Int) -> Unit)? = null
    var onReady: ((Int, Int) -> Unit)? = null

    // Metrics.
    private val density = resources.displayMetrics.scaledDensity
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        typeface = Typeface.MONOSPACE
        textSize = Theme.terminalFontSize * density
    }
    private val bgPaint = Paint().apply { style = Paint.Style.FILL }
    private var drawChars = CharArray(0)
    private var cellW: Int = 1
    private var cellH: Int = 1
    private var baseline: Int = 1
    private val padLeft: Int = dp(6)
    private val padTop: Int = dp(4)
    private val padRight: Int = dp(6)
    private val padBottom: Int = dp(4)

    // Screen state.
    private var cols = 80
    private var rows = 24
    private var grid: Array<Line> = Array(rows) { Line(cols) }
    private var altGrid: Array<Line> = Array(rows) { Line(cols) }
    private var usingAlt = false
    private val scrollback = ArrayDeque<Line>()

    private var cx = 0
    private var cy = 0
    private var savedCx = 0
    private var savedCy = 0
    private var savedFg = DEFAULT_FG
    private var savedBg = DEFAULT_BG
    private var savedBold = false
    private var savedReverse = false
    private var scrollTop = 0
    private var scrollBottom = rows - 1
    private var cursorVisible = true
    private var appCursorKeys = false
    private var autoWrap = true
    private var bracketedPaste = false
    private var tabStops = BooleanArray(cols) { it % 8 == 0 }

    private var curFg = DEFAULT_FG
    private var curBg = DEFAULT_BG
    private var curBold = false
    private var curReverse = false

    private var scrollOffset = 0

    // Parser state.
    private enum class PState { NORMAL, ESC, SKIP1, CSI, OSC, OSC_ESC, STR_ESC }
    private var pState = PState.NORMAL
    private val csiBuf = StringBuilder()
    private val oscBuf = StringBuilder()
    private val decoder = Charsets.UTF_8.newDecoder()
        .onMalformedInput(CodingErrorAction.REPLACE)
        .onUnmappableCharacter(CodingErrorAction.REPLACE)
    private var pendingBytes = ByteArray(0)

    private var readyFired = false

    // Selection (main screen and scrollback): [start, end) linear cells.
    private var selActive = false
    private var selStartLine = 0
    private var selStartCol = 0
    private var selEndLine = 0
    private var selEndCol = 0

    // Touch state.
    private val handler = Handler(Looper.getMainLooper())
    private var downX = 0f
    private var downY = 0f
    private var lastY = 0f
    private var dragging = false
    private var selecting = false
    private var scrolling = false
    private var scrollStartOffset = 0
    private var touchSlop = 0
    private var longPressRunnable: Runnable? = null
    private var selectDragging = false
    private var lastTapTime = 0L

    init {
        isFocusable = true
        isFocusableInTouchMode = true
        defaultFocusHighlightEnabled = false
        setBackgroundColor(BG_COLOR)
        recomputeMetrics()
        touchSlop = TypedValue.applyDimension(
            TypedValue.COMPLEX_UNIT_DIP, 8f, resources.displayMetrics
        ).toInt()
    }

    private fun dp(v: Int): Int = (v * resources.displayMetrics.density).toInt()

    private fun recomputeMetrics() {
        paint.textSize = Theme.terminalFontSize * density
        val fm = paint.fontMetrics
        cellW = max(1, ceil(paint.measureText("MMMMMMMMMM") / 10f).toInt())
        cellH = max(1, ceil(fm.descent - fm.ascent + 2f).toInt())
        baseline = ceil(-fm.ascent).toInt() + 1
    }

    /** Apply Theme colors/font/scrollback to this live terminal without restart. */
    fun applyTheme() {
        setBackgroundColor(BG_COLOR)
        recomputeMetrics()
        var dropped = false
        while (scrollback.size > Theme.scrollback) {
            scrollback.removeFirst()
            dropped = true
        }
        if (dropped) scrollOffset = min(scrollOffset, scrollback.size)
        val w = width
        val h = height
        if (w > 0 && h > 0) {
            val newCols = max(2, (w - padLeft - padRight) / cellW)
            val newRows = max(2, (h - padTop - padBottom) / cellH)
            if (newCols != cols || newRows != rows) {
                resizeGrid(newCols, newRows)
                if (readyFired) onResize?.invoke(cols, rows)
            }
        }
        invalidate()
    }

    // ------------------------- callbacks from shell -------------------------

    fun feed(data: ByteArray) {
        val combined = if (pendingBytes.isEmpty()) data else pendingBytes + data
        val bb = ByteBuffer.wrap(combined)
        val cb = CharBuffer.allocate(combined.size + 4)
        decoder.reset()
        val result = decoder.decode(bb, cb, false)
        if (result.isError) {
            // decode with REPLACE continues in most cases; fall back to lenient decode
        }
        val consumed = combined.size - bb.remaining()
        pendingBytes = if (consumed < combined.size) combined.copyOfRange(consumed, combined.size) else ByteArray(0)
        val n = cb.position()
        cb.flip()
        for (i in 0 until n) {
            feedChar(cb.get())
        }
        clampCursor()
        invalidate()
    }

    fun feedText(text: String) {
        feed(text.toByteArray(Charsets.UTF_8))
    }

    // ------------------------- grid helpers -------------------------

    private fun activeLine(r: Int): Line = if (usingAlt) altGrid[r] else grid[r]

    private fun newLine(): Line = Line(cols)

    private fun scrollUp(n: Int, top: Int, bottom: Int, saveToScrollback: Boolean) {
        if (n <= 0) return
        val count = min(n, bottom - top + 1)
        repeat(count) {
            if (saveToScrollback && top == 0 && bottom == rows - 1 && !usingAlt) {
                scrollback.addLast(grid[0].copy())
                while (scrollback.size > Theme.scrollback) scrollback.removeFirst()
            }
            for (r in top until bottom) {
                if (usingAlt) altGrid[r] = altGrid[r + 1] else grid[r] = grid[r + 1]
            }
            if (usingAlt) altGrid[bottom] = newLine() else grid[bottom] = newLine()
        }
        if (!usingAlt && scrollOffset > scrollback.size) scrollOffset = scrollback.size
    }

    private fun scrollDown(n: Int, top: Int, bottom: Int) {
        if (n <= 0) return
        val count = min(n, bottom - top + 1)
        repeat(count) {
            for (r in bottom downTo top + 1) {
                if (usingAlt) altGrid[r] = altGrid[r - 1] else grid[r] = grid[r - 1]
            }
            if (usingAlt) altGrid[top] = newLine() else grid[top] = newLine()
        }
    }

    private fun lineFeed() {
        if (cy == scrollBottom) {
            scrollUp(1, scrollTop, scrollBottom, scrollTop == 0 && scrollBottom == rows - 1)
        } else if (cy < rows - 1) {
            cy++
        }
    }

    private fun reverseIndex() {
        if (cy == scrollTop) {
            scrollDown(1, scrollTop, scrollBottom)
        } else if (cy > 0) {
            cy--
        }
    }

    private fun putChar(ch: Char) {
        if (cx >= cols) {
            if (autoWrap) {
                cx = 0
                lineFeed()
            } else {
                cx = cols - 1
            }
        }
        val line = activeLine(cy)
        line.chars[cx] = ch
        if (curReverse) {
            val fg = if (curBg == DEFAULT_BG) BG_COLOR else colorOf(curBg, false)
            val bg = if (curFg == DEFAULT_FG) FG_COLOR else colorOf(curFg, true)
            line.fg[cx] = fg
            line.bg[cx] = bg
        } else {
            line.fg[cx] = if (curBold && curFg in 0..7) curFg + 8 else curFg
            line.bg[cx] = curBg
        }
        cx++
    }

    private fun clampCursor() {
        if (cx < 0) cx = 0
        if (cx > cols) cx = cols
        if (cy < 0) cy = 0
        if (cy >= rows) cy = rows - 1
    }

    private fun clearRegionLine(line: Line, from: Int, to: Int) {
        val a = max(0, from)
        val b = min(cols, to)
        for (c in a until b) {
            line.chars[c] = ' '
            line.fg[c] = DEFAULT_FG
            line.bg[c] = DEFAULT_BG
        }
    }

    private fun resetAll() {
        grid = Array(rows) { newLine() }
        altGrid = Array(rows) { newLine() }
        usingAlt = false
        scrollback.clear()
        cx = 0; cy = 0; savedCx = 0; savedCy = 0
        savedFg = DEFAULT_FG; savedBg = DEFAULT_BG; savedBold = false; savedReverse = false
        scrollTop = 0; scrollBottom = rows - 1
        scrollOffset = 0
        curFg = DEFAULT_FG; curBg = DEFAULT_BG; curBold = false; curReverse = false
        cursorVisible = true; appCursorKeys = false; autoWrap = true; bracketedPaste = false
        for (i in tabStops.indices) tabStops[i] = i % 8 == 0
        selActive = false
    }

    private fun resizeGrid(newCols: Int, newRows: Int) {
        val g = Array(newRows) { r ->
            if (r < rows) grid[r].resized(newCols) else Line(newCols)
        }
        val a = Array(newRows) { r ->
            if (r < rows) altGrid[r].resized(newCols) else Line(newCols)
        }
        val oldScroll = scrollback.toList()
        scrollback.clear()
        for (l in oldScroll) scrollback.addLast(l.resized(newCols))
        grid = g
        altGrid = a
        val oldTabs = tabStops
        val newTabs = BooleanArray(newCols)
        for (i in 0 until newCols) newTabs[i] = if (i < oldTabs.size) oldTabs[i] else i % 8 == 0
        tabStops = newTabs
        cols = newCols
        rows = newRows
        scrollTop = 0
        scrollBottom = rows - 1
        if (cx >= cols) cx = cols - 1
        if (cy >= rows) cy = rows - 1
        if (scrollOffset > scrollback.size) scrollOffset = scrollback.size
        selActive = false
    }

    // ------------------------- parser -------------------------

    private fun feedChar(c: Char) {
        when (pState) {
            PState.NORMAL -> {
                when (c) {
                    '\u001b' -> pState = PState.ESC
                    '\r' -> cx = 0
                    '\n', '\u000b', '\u000c' -> lineFeed()
                    '\b' -> if (cx > 0) cx--
                    '\t' -> {
                        pState = PState.NORMAL
                        tabForward()
                    }
                    '\u0007' -> {}
                    else -> {
                        if (c < ' ') return
                        putChar(c)
                    }
                }
            }
            PState.ESC -> {
                when (c) {
                    '[' -> {
                        pState = PState.CSI
                        csiBuf.setLength(0)
                    }
                    ']' -> {
                        pState = PState.OSC
                        oscBuf.setLength(0)
                    }
                    '(', ')', '*', '+', '#', '%' -> pState = PState.SKIP1
                    'P', '^', '_', 'X' -> pState = PState.STR_ESC
                    '7' -> { saveCursor(); pState = PState.NORMAL }
                    '8' -> { restoreCursor(); pState = PState.NORMAL }
                    'D' -> { lineFeed(); pState = PState.NORMAL }
                    'M' -> { reverseIndex(); pState = PState.NORMAL }
                    'E' -> { cx = 0; lineFeed(); pState = PState.NORMAL }
                    'H' -> { if (cx in 0 until cols) tabStops[cx] = true; pState = PState.NORMAL }
                    'Z' -> {
                        val resp = "\u001b[?6c"
                        onInput?.invoke(resp.toByteArray(Charsets.UTF_8))
                        pState = PState.NORMAL
                    }
                    'c' -> { resetAll(); pState = PState.NORMAL }
                    '=', '>' -> pState = PState.NORMAL
                    else -> pState = PState.NORMAL
                }
            }
            PState.SKIP1 -> pState = PState.NORMAL
            PState.CSI -> {
                if (c in '\u0040'..'\u007e') {
                    dispatchCsi(csiBuf.toString(), c)
                    pState = PState.NORMAL
                } else if (csiBuf.length < 256) {
                    csiBuf.append(c)
                }
            }
            PState.OSC -> {
                when (c) {
                    '\u0007' -> pState = PState.NORMAL
                    '\u001b' -> pState = PState.OSC_ESC
                    else -> if (oscBuf.length < 256) oscBuf.append(c)
                }
            }
            PState.OSC_ESC -> {
                if (c == '\\') {
                    pState = PState.NORMAL
                } else {
                    pState = PState.OSC
                }
            }
            PState.STR_ESC -> {
                // DCS/APC/PM/SOS: ignore payload until ST (ESC \).
                if (c == '\u001b') pState = PState.OSC_ESC
            }
        }
    }

    private fun saveCursor() {
        savedCx = cx
        savedCy = cy
        savedFg = curFg
        savedBg = curBg
        savedBold = curBold
        savedReverse = curReverse
    }

    private fun restoreCursor() {
        cx = savedCx.coerceIn(0, cols)
        cy = savedCy.coerceIn(0, rows - 1)
        curFg = savedFg
        curBg = savedBg
        curBold = savedBold
        curReverse = savedReverse
    }

    private fun dispatchCsi(raw: String, final: Char) {
        var s = raw
        var private = false
        if (s.startsWith("?") || s.startsWith(">") || s.startsWith("!")) {
            private = s[0] == '?'
            s = s.substring(1)
        }
        // Remove intermediate bytes (e.g. space in "?1049 h" style not used, but be safe).
        val params = ArrayList<Int>()
        if (s.isNotEmpty()) {
            val parts = s.split(';', ':')
            for (p in parts) {
                val v = p.toIntOrNull()
                params.add(v ?: 0)
            }
        }
        fun p(i: Int, def: Int): Int = if (i < params.size && params[i] > 0) params[i] else def
        fun p0(i: Int): Int = if (i < params.size) params[i] else 0

        when (final) {
            'A' -> cy = max(0, cy - p(0, 1))
            'B' -> cy = min(rows - 1, cy + p(0, 1))
            'C' -> cx = min(cols, cx + p(0, 1))
            'D' -> cx = max(0, cx - p(0, 1))
            'E' -> { cy = min(rows - 1, cy + p(0, 1)); cx = 0 }
            'F' -> { cy = max(0, cy - p(0, 1)); cx = 0 }
            'G' -> cx = (p(0, 1) - 1).coerceIn(0, cols - 1)
            'a' -> cx = min(cols, cx + p(0, 1))
            'e' -> cy = min(rows - 1, cy + p(0, 1))
            '`' -> cx = (p(0, 1) - 1).coerceIn(0, cols - 1)
            'I' -> repeat(p(0, 1)) { tabForward() }
            'Z' -> repeat(p(0, 1)) { tabBackward() }
            'H', 'f' -> {
                cy = (p(0, 1) - 1).coerceIn(0, rows - 1)
                cx = (p(1, 1) - 1).coerceIn(0, cols - 1)
            }
            'd' -> cy = (p(0, 1) - 1).coerceIn(0, rows - 1)
            'J' -> eraseDisplay(p0(0))
            'K' -> eraseLine(p0(0))
            'L' -> insertLines(p(0, 1))
            'M' -> deleteLines(p(0, 1))
            'P' -> deleteChars(p(0, 1))
            '@' -> insertChars(p(0, 1))
            'X' -> eraseChars(p(0, 1))
            'S' -> scrollUp(p(0, 1), scrollTop, scrollBottom, false)
            'T' -> scrollDown(p(0, 1), scrollTop, scrollBottom)
            'r' -> {
                val top = (p(0, 1) - 1).coerceIn(0, rows - 1)
                val bottom = (p(1, rows) - 1).coerceIn(0, rows - 1)
                if (bottom > top) {
                    scrollTop = top
                    scrollBottom = bottom
                } else {
                    scrollTop = 0
                    scrollBottom = rows - 1
                }
                cx = 0
                cy = 0
            }
            'm' -> {
                if (!raw.startsWith(">") && !raw.startsWith("?") && !raw.startsWith("!")) {
                    applySgrRaw(raw)
                }
            }
            'g' -> {
                when (p0(0)) {
                    0 -> if (cx in 0 until cols) tabStops[cx] = false
                    3 -> for (i in tabStops.indices) tabStops[i] = false
                }
            }
            's' -> saveCursor()
            'u' -> restoreCursor()
            'h' -> setModes(private, params, true)
            'l' -> setModes(private, params, false)
            'n' -> {
                if (p0(0) == 6) {
                    val resp = "\u001b[${cy + 1};${cx + 1}R"
                    onInput?.invoke(resp.toByteArray(Charsets.UTF_8))
                } else if (p0(0) == 5) {
                    onInput?.invoke("\u001b[0n".toByteArray(Charsets.UTF_8))
                }
            }
            'c' -> {
                if (!private) {
                    onInput?.invoke("\u001b[?1;2c".toByteArray(Charsets.UTF_8))
                }
            }
            'b' -> {
                // REP: repeat last printed character.
                val line = activeLine(cy)
                if (cx > 0 && cx <= cols) {
                    val ch = line.chars[cx - 1]
                    val n = p(0, 1)
                    repeat(n) { putChar(ch) }
                }
            }
            else -> {}
        }
    }

    private fun tabForward() {
        var next = cols - 1
        for (t in cx + 1 until cols) {
            if (tabStops[t]) {
                next = t
                break
            }
        }
        cx = next
    }

    private fun tabBackward() {
        var prev = 0
        for (t in cx - 1 downTo 0) {
            if (tabStops[t]) {
                prev = t
                break
            }
        }
        cx = prev
    }

    private fun applySgrRaw(raw: String) {
        if (raw.isEmpty()) {
            applySgr(emptyList())
            return
        }
        val out = ArrayList<Int>()
        for (group in raw.split(';')) {
            if (group.contains(':')) {
                val sub = group.split(':').map { it.toIntOrNull() ?: 0 }
                if (sub.isNotEmpty() && (sub[0] == 38 || sub[0] == 48) && sub.size >= 3) {
                    val code = sub[0]
                    val mode = sub[1]
                    if (mode == 5 && sub.size >= 3) {
                        out.add(code); out.add(5); out.add(sub[2])
                    } else if (mode == 2) {
                        // 38:2::r:g:b (ISO with colorspace) or 38:2:r:g:b
                        val off = if (sub.size >= 6) 3 else 2
                        val r = sub.getOrElse(off) { 0 }
                        val g = sub.getOrElse(off + 1) { 0 }
                        val b = sub.getOrElse(off + 2) { 0 }
                        out.add(code); out.add(2); out.add(r); out.add(g); out.add(b)
                    } else {
                        out.add(code)
                    }
                } else if (sub.isNotEmpty()) {
                    out.add(sub[0])
                }
            } else {
                out.add(group.toIntOrNull() ?: 0)
            }
        }
        applySgr(out)
    }

    private fun applySgr(params: List<Int>) {
        if (params.isEmpty()) {
            curFg = DEFAULT_FG; curBg = DEFAULT_BG; curBold = false; curReverse = false
            return
        }
        var i = 0
        while (i < params.size) {
            val v = params[i]
            when {
                v == 0 -> { curFg = DEFAULT_FG; curBg = DEFAULT_BG; curBold = false; curReverse = false }
                v == 1 -> curBold = true
                v == 2 || v == 3 -> {}
                v == 4 || v == 21 || v == 24 || v == 53 || v == 55 -> {}
                v == 7 -> curReverse = true
                v == 22 -> curBold = false
                v == 27 -> curReverse = false
                v == 39 -> curFg = DEFAULT_FG
                v == 49 -> curBg = DEFAULT_BG
                v in 30..37 -> curFg = v - 30
                v in 40..47 -> curBg = v - 40
                v in 90..97 -> curFg = v - 90 + 8
                v in 100..107 -> curBg = v - 100 + 8
                v == 38 || v == 48 -> {
                    val isFg = v == 38
                    if (i + 1 < params.size) {
                        val mode = params[i + 1]
                        if (mode == 5 && i + 2 < params.size) {
                            val idx = params[i + 2].coerceIn(0, 255)
                            if (isFg) curFg = idx else curBg = idx
                            i += 2
                        } else if (mode == 2 && i + 4 < params.size) {
                            val r = params[i + 2].coerceIn(0, 255)
                            val g = params[i + 3].coerceIn(0, 255)
                            val b = params[i + 4].coerceIn(0, 255)
                            val c = 0xFF000000.toInt() or (r shl 16) or (g shl 8) or b
                            if (isFg) curFg = c else curBg = c
                            i += 4
                        }
                    }
                }
            }
            i++
        }
    }

    private fun setModes(private: Boolean, params: List<Int>, on: Boolean) {
        if (!private) return
        for (m in params) {
            when (m) {
                1 -> appCursorKeys = on
                7 -> autoWrap = on
                25 -> cursorVisible = on
                1047, 1049 -> {
                    if (on) enterAltScreen() else exitAltScreen()
                }
                1048 -> if (on) saveCursor() else restoreCursor()
                2004 -> bracketedPaste = on
                else -> {}
            }
        }
    }

    private fun enterAltScreen() {
        saveCursor()
        usingAlt = true
        altGrid = Array(rows) { newLine() }
        scrollOffset = 0
        scrollTop = 0
        scrollBottom = rows - 1
        selActive = false
        cx = 0
        cy = 0
    }

    private fun exitAltScreen() {
        usingAlt = false
        scrollTop = 0
        scrollBottom = rows - 1
        restoreCursor()
        scrollOffset = 0
    }

    private fun eraseDisplay(mode: Int) {
        when (mode) {
            0 -> {
                clearRegionLine(activeLine(cy), cx, cols)
                for (r in cy + 1 until rows) clearRegionLine(activeLine(r), 0, cols)
            }
            1 -> {
                for (r in 0 until cy) clearRegionLine(activeLine(r), 0, cols)
                clearRegionLine(activeLine(cy), 0, cx + 1)
            }
            2 -> for (r in 0 until rows) clearRegionLine(activeLine(r), 0, cols)
            3 -> {
                for (r in 0 until rows) clearRegionLine(activeLine(r), 0, cols)
                scrollback.clear()
                scrollOffset = 0
            }
        }
    }

    private fun eraseLine(mode: Int) {
        val line = activeLine(cy)
        when (mode) {
            0 -> clearRegionLine(line, cx, cols)
            1 -> clearRegionLine(line, 0, cx + 1)
            2 -> clearRegionLine(line, 0, cols)
        }
    }

    private fun insertLines(n: Int) {
        if (cy < scrollTop || cy > scrollBottom) return
        scrollDown(n, cy, scrollBottom)
    }

    private fun deleteLines(n: Int) {
        if (cy < scrollTop || cy > scrollBottom) return
        scrollUp(n, cy, scrollBottom, false)
    }

    private fun insertChars(n: Int) {
        if (cx >= cols) return
        val line = activeLine(cy)
        for (c in cols - 1 downTo cx + n) {
            line.chars[c] = line.chars[c - n]
            line.fg[c] = line.fg[c - n]
            line.bg[c] = line.bg[c - n]
        }
        clearRegionLine(line, cx, min(cols, cx + n))
    }

    private fun deleteChars(n: Int) {
        if (cx >= cols) return
        val line = activeLine(cy)
        for (c in cx until cols - n) {
            line.chars[c] = line.chars[c + n]
            line.fg[c] = line.fg[c + n]
            line.bg[c] = line.bg[c + n]
        }
        clearRegionLine(line, max(cx, cols - n), cols)
    }

    private fun eraseChars(n: Int) {
        val line = activeLine(cy)
        clearRegionLine(line, cx, min(cols, cx + n))
    }

    // ------------------------- drawing -------------------------

    private fun colorOf(spec: Int, isFg: Boolean): Int {
        if (spec == DEFAULT_FG) return FG_COLOR
        if (spec == DEFAULT_BG) return BG_COLOR
        if (spec in 0..15) return Theme.ansi[spec]
        if (spec in 16..255) return PALETTE[spec]
        return spec
    }

    private fun bufferLine(idx: Int): Line? {
        val history = scrollback.size
        return if (idx < history) {
            scrollback[idx]
        } else {
            val r = idx - history
            if (r in 0 until rows) grid[r] else null
        }
    }

    private fun displayLine(bufIdx: Int): Line? {
        if (usingAlt) return null
        return bufferLine(bufIdx)
    }

    private fun lineChar(line: Line?, c: Int): Char =
        if (line == null || c >= line.chars.size) ' ' else line.chars[c]

    private fun lineFg(line: Line?, c: Int): Int =
        if (line == null || c >= line.fg.size) DEFAULT_FG else line.fg[c]

    private fun lineBg(line: Line?, c: Int): Int =
        if (line == null || c >= line.bg.size) DEFAULT_BG else line.bg[c]

    private fun isSelected(bufIdx: Int, c: Int): Boolean {
        if (!selActive) return false
        var sl = selStartLine; var sc = selStartCol
        var el = selEndLine; var ec = selEndCol
        if (el < sl || (el == sl && ec < sc)) {
            val tl = sl; sl = el; el = tl
            val tc = sc; sc = ec; ec = tc
        }
        val afterStart = bufIdx > sl || (bufIdx == sl && c >= sc)
        val beforeEnd = bufIdx < el || (bufIdx == el && c < ec)
        return afterStart && beforeEnd
    }

    override fun onDraw(canvas: Canvas) {
        canvas.drawColor(BG_COLOR)
        if (drawChars.size < cols) drawChars = CharArray(cols)
        val history = scrollback.size
        val topIdx = history - scrollOffset

        for (r in 0 until rows) {
            val yTop = padTop + r * cellH
            val yBase = yTop + baseline
            val line: Line?
            val bufIdx: Int
            if (usingAlt) {
                line = altGrid.getOrNull(r)
                bufIdx = -1
            } else {
                bufIdx = topIdx + r
                line = displayLine(bufIdx)
            }

            // Background runs.
            var c = 0
            while (c < cols) {
                val spec = lineBg(line, c)
                val selected = isSelected(bufIdx, c)
                var e = c + 1
                while (e < cols && lineBg(line, e) == spec && isSelected(bufIdx, e) == selected) e++
                if (selected) {
                    bgPaint.color = SELECTION_BG
                    canvas.drawRect(
                        padLeft + c * cellW.toFloat(), yTop.toFloat(),
                        padLeft + e * cellW.toFloat(), (yTop + cellH).toFloat(), bgPaint
                    )
                } else if (spec != DEFAULT_BG) {
                    bgPaint.color = colorOf(spec, false)
                    canvas.drawRect(
                        padLeft + c * cellW.toFloat(), yTop.toFloat(),
                        padLeft + e * cellW.toFloat(), (yTop + cellH).toFloat(), bgPaint
                    )
                }
                c = e
            }

            // Text runs (group by foreground color).
            c = 0
            while (c < cols) {
                val fgSpec = lineFg(line, c)
                var e = c + 1
                while (e < cols && lineFg(line, e) == fgSpec) e++
                // Trim trailing spaces in the run to skip invisible draws.
                var lastNonSpace = -1
                for (k in c until e) {
                    if (lineChar(line, k) != ' ') lastNonSpace = k
                }
                if (lastNonSpace >= c) {
                    val len = lastNonSpace - c + 1
                    for (k in 0 until len) {
                        val ck = lineChar(line, c + k)
                        drawChars[k] = if (ck == '\u0000') ' ' else ck
                    }
                    paint.color = colorOf(fgSpec, true)
                    canvas.drawText(
                        drawChars, 0, len,
                        padLeft + c * cellW.toFloat(), yBase.toFloat(), paint
                    )
                }
                c = e
            }
        }

        // Cursor block.
        if (cursorVisible && scrollOffset == 0) {
            val cr = cy
            if (cr in 0 until rows && cx in 0 until cols) {
                val cursorCol = min(cx, cols - 1)
                val x = padLeft + cursorCol * cellW
                val y = padTop + cr * cellH
                bgPaint.color = CURSOR_COLOR
                canvas.drawRect(
                    x.toFloat(), y.toFloat(),
                    (x + cellW).toFloat(), (y + cellH).toFloat(), bgPaint
                )
                val line = if (usingAlt) altGrid.getOrNull(cr) else grid.getOrNull(cr)
                val ch = lineChar(line, cursorCol)
                if (ch != ' ' && ch != '\u0000') {
                    paint.color = BG_COLOR
                    drawChars[0] = ch
                    canvas.drawText(drawChars, 0, 1, x.toFloat(), (y + baseline).toFloat(), paint)
                }
            }
        }
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        if (w <= 0 || h <= 0) return
        val newCols = max(2, (w - padLeft - padRight) / cellW)
        val newRows = max(2, (h - padTop - padBottom) / cellH)
        if (newCols != cols || newRows != rows) {
            resizeGrid(newCols, newRows)
        }
        if (!readyFired) {
            readyFired = true
            onReady?.invoke(cols, rows)
        } else {
            onResize?.invoke(cols, rows)
        }
    }

    // ------------------------- input -------------------------

    private fun resetScrollAndEmit(bytes: ByteArray) {
        var changed = false
        if (scrollOffset != 0) {
            scrollOffset = 0
            changed = true
        }
        if (selActive) {
            selActive = false
            changed = true
        }
        if (changed) invalidate()
        onInput?.invoke(bytes)
    }

    private fun emitByte(b: Int) {
        resetScrollAndEmit(byteArrayOf((b and 0xff).toByte()))
    }

    private fun emitString(s: String) {
        resetScrollAndEmit(s.toByteArray(Charsets.UTF_8))
    }

    override fun onKeyDown(keyCode: Int, event: KeyEvent): Boolean {
        val ctrl = event.isCtrlPressed
        val shift = event.isShiftPressed
        val alt = event.isAltPressed

        // Copy / paste shortcuts.
        if (ctrl && shift) {
            when (keyCode) {
                KeyEvent.KEYCODE_C -> {
                    if (copySelectionToClipboard()) return true
                }
                KeyEvent.KEYCODE_V -> {
                    pasteFromClipboard()
                    return true
                }
            }
        }

        // Scrollback shortcuts (Shift+PageUp/PageDown).
        if (shift && keyCode == KeyEvent.KEYCODE_PAGE_UP) {
            scrollByLines(-rows / 2)
            return true
        }
        if (shift && keyCode == KeyEvent.KEYCODE_PAGE_DOWN) {
            scrollByLines(rows / 2)
            return true
        }

        // Ctrl+Left/Right: readline word movement.
        if (ctrl && keyCode == KeyEvent.KEYCODE_DPAD_LEFT) {
            emitString("\u001b[1;5D")
            return true
        }
        if (ctrl && keyCode == KeyEvent.KEYCODE_DPAD_RIGHT) {
            emitString("\u001b[1;5C")
            return true
        }
        if (ctrl && keyCode == KeyEvent.KEYCODE_DEL) {
            emitByte(0x17)
            return true
        }
        if (ctrl && keyCode == KeyEvent.KEYCODE_FORWARD_DEL) {
            emitString("\u001bd")
            return true
        }
        if (alt && !ctrl && keyCode == KeyEvent.KEYCODE_DEL) {
            emitString("\u001b\u007f")
            return true
        }
        if (alt && !ctrl && keyCode == KeyEvent.KEYCODE_FORWARD_DEL) {
            emitString("\u001bd")
            return true
        }
        if (alt && !ctrl && (keyCode == KeyEvent.KEYCODE_ENTER || keyCode == KeyEvent.KEYCODE_NUMPAD_ENTER)) {
            emitString("\u001b\r")
            return true
        }

        // Ctrl+letter -> control byte.
        if (ctrl && keyCode in KeyEvent.KEYCODE_A..KeyEvent.KEYCODE_Z) {
            emitByte(keyCode - KeyEvent.KEYCODE_A + 1)
            return true
        }
        if (ctrl) {
            when (keyCode) {
                KeyEvent.KEYCODE_SPACE, KeyEvent.KEYCODE_2, KeyEvent.KEYCODE_AT -> {
                    emitByte(0)
                    return true
                }
                KeyEvent.KEYCODE_LEFT_BRACKET -> {
                    emitByte(0x1b)
                    return true
                }
                KeyEvent.KEYCODE_BACKSLASH -> {
                    emitByte(0x1c)
                    return true
                }
                KeyEvent.KEYCODE_RIGHT_BRACKET -> {
                    emitByte(0x1d)
                    return true
                }
            }
        }

        when (keyCode) {
            KeyEvent.KEYCODE_ENTER, KeyEvent.KEYCODE_NUMPAD_ENTER -> {
                emitByte('\r'.code)
                return true
            }
            KeyEvent.KEYCODE_DEL -> {
                emitByte(0x7f)
                return true
            }
            KeyEvent.KEYCODE_TAB -> {
                if (shift) emitString("\u001b[Z") else emitByte('\t'.code)
                return true
            }
            KeyEvent.KEYCODE_ESCAPE -> {
                emitByte(0x1b)
                return true
            }
            KeyEvent.KEYCODE_DPAD_UP -> {
                emitString(if (appCursorKeys) "\u001bOA" else "\u001b[A")
                return true
            }
            KeyEvent.KEYCODE_DPAD_DOWN -> {
                emitString(if (appCursorKeys) "\u001bOB" else "\u001b[B")
                return true
            }
            KeyEvent.KEYCODE_DPAD_RIGHT -> {
                emitString(if (appCursorKeys) "\u001bOC" else "\u001b[C")
                return true
            }
            KeyEvent.KEYCODE_DPAD_LEFT -> {
                emitString(if (appCursorKeys) "\u001bOD" else "\u001b[D")
                return true
            }
            KeyEvent.KEYCODE_MOVE_HOME, KeyEvent.KEYCODE_HOME -> {
                emitString(if (appCursorKeys) "\u001bOH" else "\u001b[H")
                return true
            }
            KeyEvent.KEYCODE_MOVE_END -> {
                emitString(if (appCursorKeys) "\u001bOF" else "\u001b[F")
                return true
            }
            KeyEvent.KEYCODE_PAGE_UP -> {
                emitString("\u001b[5~")
                return true
            }
            KeyEvent.KEYCODE_PAGE_DOWN -> {
                emitString("\u001b[6~")
                return true
            }
            KeyEvent.KEYCODE_FORWARD_DEL -> {
                emitString("\u001b[3~")
                return true
            }
            KeyEvent.KEYCODE_INSERT -> {
                emitString("\u001b[2~")
                return true
            }
            KeyEvent.KEYCODE_F1 -> { emitString("\u001bOP"); return true }
            KeyEvent.KEYCODE_F2 -> { emitString("\u001bOQ"); return true }
            KeyEvent.KEYCODE_F3 -> { emitString("\u001bOR"); return true }
            KeyEvent.KEYCODE_F4 -> { emitString("\u001bOS"); return true }
            KeyEvent.KEYCODE_F5 -> { emitString("\u001b[15~"); return true }
            KeyEvent.KEYCODE_F6 -> { emitString("\u001b[17~"); return true }
            KeyEvent.KEYCODE_F7 -> { emitString("\u001b[18~"); return true }
            KeyEvent.KEYCODE_F8 -> { emitString("\u001b[19~"); return true }
            KeyEvent.KEYCODE_F9 -> { emitString("\u001b[20~"); return true }
            KeyEvent.KEYCODE_F10 -> { emitString("\u001b[21~"); return true }
            KeyEvent.KEYCODE_F11 -> { emitString("\u001b[23~"); return true }
            KeyEvent.KEYCODE_F12 -> { emitString("\u001b[24~"); return true }
        }

        val unicode = event.unicodeChar
        if (unicode != 0) {
            val ch = unicode.toChar()
            if (ch >= ' ') {
                emitString((if (alt && !ctrl) "\u001b" else "") + ch)
                return true
            }
        }
        return super.onKeyDown(keyCode, event)
    }

    override fun onCheckIsTextEditor(): Boolean = true

    override fun onCreateInputConnection(outAttrs: EditorInfo): InputConnection {
        outAttrs.inputType = InputType.TYPE_CLASS_TEXT or
            InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD or
            InputType.TYPE_TEXT_FLAG_MULTI_LINE or
            InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS
        outAttrs.imeOptions = EditorInfo.IME_FLAG_NO_ENTER_ACTION or
            EditorInfo.IME_FLAG_NO_EXTRACT_UI or
            EditorInfo.IME_FLAG_NO_FULLSCREEN
        outAttrs.initialCapsMode = 0
        return object : BaseInputConnection(this, false) {
            override fun commitText(text: CharSequence?, newCursorPosition: Int): Boolean {
                if (text != null) {
                    emitString(text.toString())
                }
                return true
            }

            override fun setComposingText(text: CharSequence?, newCursorPosition: Int): Boolean {
                return true
            }

            override fun finishComposingText(): Boolean = true

            override fun deleteSurroundingText(beforeLength: Int, afterLength: Int): Boolean {
                repeat(min(beforeLength, 32)) { emitByte(0x7f) }
                repeat(min(afterLength, 32)) { emitString("\u001b[3~") }
                return true
            }

            override fun performEditorAction(actionCode: Int): Boolean {
                emitByte('\r'.code)
                return true
            }

            override fun sendKeyEvent(event: KeyEvent): Boolean {
                if (event.action == KeyEvent.ACTION_DOWN) {
                    return onKeyDown(event.keyCode, event)
                }
                return true
            }
        }
    }

    fun showKeyboard() {
        requestFocus()
        val imm = context.getSystemService(Context.INPUT_METHOD_SERVICE) as? InputMethodManager
        imm?.showSoftInput(this, InputMethodManager.SHOW_IMPLICIT)
    }

    // ------------------------- clipboard -------------------------

    private fun copySelectionToClipboard(): Boolean {
        if (!selActive) return false
        var sl = selStartLine; var sc = selStartCol
        var el = selEndLine; var ec = selEndCol
        if (el < sl || (el == sl && ec < sc)) {
            val tl = sl; sl = el; el = tl
            val tc = sc; sc = ec; ec = tc
        }
        val sb = StringBuilder()
        for (li in sl..el) {
            val line = bufferLine(li) ?: continue
            val from = if (li == sl) sc else 0
            val to = if (li == el) ec else line.size
            val lineSb = StringBuilder()
            for (c in from until min(to, line.size)) {
                val ch = line.chars[c]
                lineSb.append(if (ch == '\u0000') ' ' else ch)
            }
            sb.append(lineSb.toString().trimEnd(' '))
            if (li < el) sb.append('\n')
        }
        val text = sb.toString()
        if (text.isEmpty()) return false
        val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager ?: return false
        cm.setPrimaryClip(ClipData.newPlainText("x5", text))
        Toast.makeText(context, "Copied", Toast.LENGTH_SHORT).show()
        return true
    }

    private fun pasteFromClipboard() {
        val cm = context.getSystemService(Context.CLIPBOARD_SERVICE) as? ClipboardManager ?: return
        val clip = cm.primaryClip ?: return
        if (clip.itemCount == 0) return
        val text = clip.getItemAt(0).coerceToText(context)?.toString() ?: return
        if (text.isEmpty()) return
        val normalized = text.replace("\r\n", "\r").replace('\n', '\r')
        if (bracketedPaste) {
            emitString("\u001b[200~" + normalized + "\u001b[201~")
        } else {
            emitString(normalized)
        }
    }

    // ------------------------- touch / scroll -------------------------

    private fun scrollByLines(delta: Int) {
        if (usingAlt) return
        val n = (scrollOffset + delta).coerceIn(0, scrollback.size)
        if (n != scrollOffset) {
            scrollOffset = n
            invalidate()
        }
    }

    /** Returns (bufIdx, col) for a screen point, or null when outside text. */
    private fun cellAt(x: Float, y: Float): Pair<Int, Int>? {
        if (usingAlt) return null
        val r = ((y - padTop) / cellH).toInt()
        if (r < 0 || r >= rows) return null
        val c = ((x - padLeft) / cellW).toInt().coerceIn(0, cols - 1)
        val history = scrollback.size
        val bufIdx = history - scrollOffset + r
        if (bufIdx < 0) return null
        if (bufIdx >= history + rows) return null
        return Pair(bufIdx, c)
    }

    private fun startWordSelection(x: Float, y: Float): Boolean {
        val (bufIdx, col) = cellAt(x, y) ?: return false
        val line = bufferLine(bufIdx) ?: return false
        if (col >= line.size) return false
        var s = col
        var e = col
        val ch = line.chars[col]
        if (ch != ' ' && ch != '\u0000') {
            while (s > 0 && line.chars[s - 1] != ' ' && line.chars[s - 1] != '\u0000') s--
            while (e < line.size && line.chars[e] != ' ' && line.chars[e] != '\u0000') e++
        } else {
            s = col
            e = min(line.size, col + 1)
        }
        selActive = true
        selStartLine = bufIdx
        selStartCol = s
        selEndLine = bufIdx
        selEndCol = e
        invalidate()
        return true
    }

    private fun updateSelectionEnd(x: Float, y: Float) {
        if (!selActive) return
        val r = ((y - padTop) / cellH).toInt().coerceIn(0, rows - 1)
        val c = ((x - padLeft) / cellW).toInt().coerceIn(0, cols - 1)
        val history = scrollback.size
        val bufIdx = (history - scrollOffset + r).coerceIn(0, history + rows - 1)
        selEndLine = bufIdx
        selEndCol = c + 1
        invalidate()
    }

    private fun cancelLongPressRunnable() {
        longPressRunnable?.let { handler.removeCallbacks(it) }
        longPressRunnable = null
    }

    override fun performClick(): Boolean {
        return super.performClick()
    }

    override fun onTouchEvent(event: MotionEvent): Boolean {
        when (event.actionMasked) {
            MotionEvent.ACTION_DOWN -> {
                requestFocus()
                downX = event.x
                downY = event.y
                lastY = event.y
                dragging = false
                selecting = false
                selectDragging = false
                scrolling = false
                scrollStartOffset = scrollOffset
                cancelLongPressRunnable()
                if (!usingAlt) {
                    val x = event.x
                    val y = event.y
                    val r = Runnable {
                        longPressRunnable = null
                        if (!dragging && !scrolling) {
                            selecting = startWordSelection(x, y)
                            selectDragging = false
                            if (selecting) {
                                performHapticFeedback(android.view.HapticFeedbackConstants.LONG_PRESS)
                            }
                        }
                    }
                    longPressRunnable = r
                    handler.postDelayed(r, 450)
                }
            }
            MotionEvent.ACTION_MOVE -> {
                val dx = abs(event.x - downX)
                val dy = abs(event.y - downY)
                if (selecting) {
                    // Ignore finger jitter after long-press: only extend the
                    // selection once the touch actually moves past touchSlop.
                    if (!selectDragging &&
                        (dx > touchSlop || dy > touchSlop)
                    ) {
                        selectDragging = true
                    }
                    if (selectDragging) {
                        updateSelectionEnd(event.x, event.y)
                        dragging = true
                    }
                } else if (dy > touchSlop || dx > touchSlop) {
                    dragging = true
                    cancelLongPressRunnable()
                    if (!usingAlt) {
                        if (!scrolling) {
                            scrolling = true
                            scrollStartOffset = scrollOffset
                        }
                        val lines = ((event.y - lastY) / cellH).toInt()
                        if (lines != 0) {
                            scrollByLines(lines)
                            lastY = event.y
                        }
                    }
                }
            }
            MotionEvent.ACTION_UP -> {
                cancelLongPressRunnable()
                if (selecting) {
                    val copied = copySelectionToClipboard()
                    if (!copied) {
                        selActive = false
                        invalidate()
                    }
                    selecting = false
                } else if (!dragging && !scrolling) {
                    performClick()
                    val now = System.currentTimeMillis()
                    if (now - lastTapTime < 300) {
                        // Double tap: clear selection.
                        selActive = false
                        invalidate()
                    }
                    lastTapTime = now
                    showKeyboard()
                }
                dragging = false
                scrolling = false
            }
            MotionEvent.ACTION_CANCEL -> {
                cancelLongPressRunnable()
                dragging = false
                scrolling = false
                selecting = false
                selectDragging = false
            }
        }
        return true
    }

    override fun onGenericMotionEvent(event: MotionEvent): Boolean {
        if (event.action == MotionEvent.ACTION_SCROLL && event.isFromSource(android.view.InputDevice.SOURCE_CLASS_POINTER)) {
            val delta = event.getAxisValue(MotionEvent.AXIS_VSCROLL)
            if (delta != 0f) {
                scrollByLines((delta * 3f).toInt())
                return true
            }
        }
        return super.onGenericMotionEvent(event)
    }
}
