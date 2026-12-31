package dev.x5.app

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.RectF
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min

/**
 * Draws one workspace's split tree with direct child views and cut dividers.
 * Touch/D-pad focus taps, split-handle dragging and focus borders live here.
 */
class PaneContainer(
    context: Context,
    initialRoot: LayoutNode,
    private val onTapFocus: (Pane) -> Unit,
    private val onLayoutCommitted: () -> Unit
) : ViewGroup(context) {
    var root: LayoutNode = initialRoot
        private set
    var focusedPane: Pane? = null
        private set

    private val leafRects = LinkedHashMap<Pane, RectF>()
    private var dividers: List<DividerInfo> = emptyList()
    private val dividerGap = dp(3f)
    private val dividerTouch = dp(12f)
    private val lineWidth = dp(1.5f).coerceAtLeast(1)
    private val borderWidth = dp(1.5f).coerceAtLeast(1)

    private val dividerPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Theme.border
        style = Paint.Style.FILL
    }
    private val dragPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Theme.cursor
        style = Paint.Style.FILL
    }
    private val borderPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Theme.accent
        style = Paint.Style.STROKE
        strokeWidth = borderWidth.toFloat()
    }
    private val dimBorderPaint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = Theme.border
        style = Paint.Style.STROKE
        strokeWidth = 1f
    }

    /** Refresh chrome paints and all panes from the editable-layer theme. */
    fun applyTheme() {
        setBackgroundColor(Theme.bg)
        dividerPaint.color = Theme.border
        dragPaint.color = Theme.cursor
        borderPaint.color = Theme.accent
        dimBorderPaint.color = Theme.border
        for (p in Layout.leaves(root)) p.applyLayerConfig()
        invalidate()
    }

    private var draggingSplit: LayoutNode.Split? = null
    private var dragBounds = RectF()
    private var dragMoved = false

    init {
        setWillNotDraw(false)
        setBackgroundColor(TerminalView.BG_COLOR)
        syncViews()
        focusedPane = Layout.leaves(root).firstOrNull()
    }

    private fun dp(v: Float): Int =
        (v * resources.displayMetrics.density + 0.5f).toInt()

    override fun generateDefaultLayoutParams(): LayoutParams =
        LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT)

    private fun syncViews() {
        val valid = Layout.leaves(root).toSet()
        val remove = ArrayList<View>()
        for (i in 0 until childCount) {
            val v = getChildAt(i)
            val p = v.tag as? Pane
            if (p == null || p !in valid) remove.add(v)
        }
        for (v in remove) {
            val p = v.tag as? Pane
            removeView(v)
            p?.destroy()
        }
        for (p in valid) {
            if (p.view.parent == null) {
                p.view.tag = p
                addView(p.view)
            }
        }
    }

    /** Replace the tree, adding/removing child views and destroying removed panes. */
    fun setRoot(newRoot: LayoutNode) {
        root = newRoot
        syncViews()
        val leaves = Layout.leaves(root)
        if (focusedPane == null || focusedPane !in leaves) {
            focusedPane = leaves.firstOrNull()
        }
        requestLayout()
        invalidate()
    }

    fun setFocusedPane(pane: Pane?) {
        if (pane != null && pane !in Layout.leaves(root)) return
        if (focusedPane === pane) return
        focusedPane = pane
        invalidate()
    }

    fun destroyAll() {
        for (i in 0 until childCount) {
            (getChildAt(i).tag as? Pane)?.destroy()
        }
        removeAllViews()
    }

    private fun computeLayout(w: Int, h: Int) {
        leafRects.clear()
        if (w <= 0 || h <= 0) {
            dividers = emptyList()
            return
        }
        val info = Layout.compute(root, 0f, 0f, w.toFloat(), h.toFloat(), dividerGap.toFloat())
        leafRects.putAll(info.leafRects)
        dividers = info.dividers
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val w = MeasureSpec.getSize(widthMeasureSpec)
        val h = MeasureSpec.getSize(heightMeasureSpec)
        setMeasuredDimension(w, h)
        computeLayout(w, h)
        for ((pane, rect) in leafRects) {
            val cw = max(1, (rect.right - rect.left).toInt())
            val ch = max(1, (rect.bottom - rect.top).toInt())
            pane.view.measure(
                MeasureSpec.makeMeasureSpec(cw, MeasureSpec.EXACTLY),
                MeasureSpec.makeMeasureSpec(ch, MeasureSpec.EXACTLY)
            )
        }
    }

    override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
        computeLayout(r - l, b - t)
        for ((pane, rect) in leafRects) {
            pane.view.layout(
                rect.left.toInt(),
                rect.top.toInt(),
                rect.right.toInt(),
                rect.bottom.toInt()
            )
        }
    }

    // ------------------------- touch / focus -------------------------

    private fun dividerAt(x: Float, y: Float): DividerInfo? {
        var best: DividerInfo? = null
        var bestDist = Float.MAX_VALUE
        for (d in dividers) {
            val b = d.bounds
            if (d.split.orientation == SplitOrient.HORIZONTAL) {
                if (y < b.top || y > b.bottom) continue
                val cx = (d.rect.left + d.rect.right) / 2f
                val dist = abs(x - cx)
                if (dist <= dividerTouch && dist < bestDist) {
                    best = d
                    bestDist = dist
                }
            } else {
                if (x < b.left || x > b.right) continue
                val cy = (d.rect.top + d.rect.bottom) / 2f
                val dist = abs(y - cy)
                if (dist <= dividerTouch && dist < bestDist) {
                    best = d
                    bestDist = dist
                }
            }
        }
        return best
    }

    private fun paneAt(x: Float, y: Float): Pane? {
        for ((pane, rect) in leafRects) {
            if (rect.contains(x, y)) return pane
        }
        return null
    }

    private fun updateDrag(x: Float, y: Float) {
        val split = draggingSplit ?: return
        val b = dragBounds
        if (split.orientation == SplitOrient.HORIZONTAL) {
            val avail = max(1f, b.width() - dividerGap)
            val ratio = (x - b.left - dividerGap / 2f) / avail
            split.ratio = ratio.coerceIn(Layout.MIN_RATIO, Layout.MAX_RATIO)
        } else {
            val avail = max(1f, b.height() - dividerGap)
            val ratio = (y - b.top - dividerGap / 2f) / avail
            split.ratio = ratio.coerceIn(Layout.MIN_RATIO, Layout.MAX_RATIO)
        }
        dragMoved = true
        requestLayout()
        invalidate()
    }

    override fun dispatchTouchEvent(ev: MotionEvent): Boolean {
        val x = ev.x
        val y = ev.y
        val dragging = draggingSplit
        if (dragging != null) {
            when (ev.actionMasked) {
                MotionEvent.ACTION_MOVE -> {
                    updateDrag(x, y)
                    return true
                }
                MotionEvent.ACTION_UP -> {
                    updateDrag(x, y)
                    draggingSplit = null
                    invalidate()
                    if (dragMoved) onLayoutCommitted()
                    dragMoved = false
                    return true
                }
                MotionEvent.ACTION_CANCEL -> {
                    draggingSplit = null
                    invalidate()
                    dragMoved = false
                    return true
                }
                else -> return true
            }
        }
        if (ev.actionMasked == MotionEvent.ACTION_DOWN) {
            val hit = dividerAt(x, y)
            if (hit != null) {
                draggingSplit = hit.split
                dragBounds.set(hit.bounds)
                dragMoved = false
                requestDisallowInterceptTouchEvent(true)
                invalidate()
                return true
            }
            val pane = paneAt(x, y)
            if (pane != null && pane !== focusedPane) {
                onTapFocus(pane)
            }
        }
        return super.dispatchTouchEvent(ev)
    }

    // ------------------------- navigation -------------------------

    fun neighbor(from: Pane, dir: Dir): Pane? {
        val cur = leafRects[from] ?: return null
        val ccx = (cur.left + cur.right) / 2f
        val ccy = (cur.top + cur.bottom) / 2f
        var best: Pane? = null
        var bestScore = Float.MAX_VALUE
        var bestOverlapScore = Float.MAX_VALUE
        var bestOverlap: Pane? = null
        for ((pane, r) in leafRects) {
            if (pane === from) continue
            val cx = (r.left + r.right) / 2f
            val cy = (r.top + r.bottom) / 2f
            val dx = cx - ccx
            val dy = cy - ccy
            val ok = when (dir) {
                Dir.LEFT -> dx < -1f
                Dir.RIGHT -> dx > 1f
                Dir.UP -> dy < -1f
                Dir.DOWN -> dy > 1f
            }
            if (!ok) continue
            val overlap = when (dir) {
                Dir.LEFT, Dir.RIGHT -> min(cur.bottom, r.bottom) - max(cur.top, r.top)
                Dir.UP, Dir.DOWN -> min(cur.right, r.right) - max(cur.left, r.left)
            }
            val primary = if (dir == Dir.LEFT || dir == Dir.RIGHT) abs(dx) else abs(dy)
            val secondary = if (dir == Dir.LEFT || dir == Dir.RIGHT) abs(dy) else abs(dx)
            val score = primary + secondary * 0.25f
            if (overlap > 0f) {
                val oscore = score - min(overlap, 10000f) * 2f
                if (oscore < bestOverlapScore) {
                    bestOverlapScore = oscore
                    bestOverlap = pane
                }
            }
            if (score < bestScore) {
                bestScore = score
                best = pane
            }
        }
        return bestOverlap ?: best
    }

    // ------------------------- drawing -------------------------

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        for (d in dividers) {
            val paint = if (d.split === draggingSplit) dragPaint else dividerPaint
            if (d.split.orientation == SplitOrient.HORIZONTAL) {
                val cx = (d.rect.left + d.rect.right) / 2f
                canvas.drawRect(
                    cx - lineWidth / 2f, d.bounds.top,
                    cx + lineWidth / 2f, d.bounds.bottom,
                    paint
                )
            } else {
                val cy = (d.rect.top + d.rect.bottom) / 2f
                canvas.drawRect(
                    d.bounds.left, cy - lineWidth / 2f,
                    d.bounds.right, cy + lineWidth / 2f,
                    paint
                )
            }
        }
    }

    override fun dispatchDraw(canvas: Canvas) {
        super.dispatchDraw(canvas)
        val focus = focusedPane
        val inset = borderWidth / 2f
        for ((pane, r) in leafRects) {
            val paint = if (pane === focus) borderPaint else dimBorderPaint
            canvas.drawRect(
                r.left + inset, r.top + inset,
                r.right - inset, r.bottom - inset,
                paint
            )
        }
    }
}
