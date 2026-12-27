package dev.x5.app

import android.graphics.RectF
import kotlin.math.max

enum class Dir { LEFT, RIGHT, UP, DOWN }

enum class SplitOrient { HORIZONTAL, VERTICAL }

sealed class LayoutNode {
    class Leaf(var pane: Pane) : LayoutNode()
    class Split(
        var orientation: SplitOrient,
        var ratio: Float,
        var first: LayoutNode,
        var second: LayoutNode
    ) : LayoutNode()
}

data class DividerInfo(
    val split: LayoutNode.Split,
    val rect: RectF,
    val bounds: RectF
)

class LayoutInfo(
    val leafRects: Map<Pane, RectF>,
    val dividers: List<DividerInfo>
)

/** Split tree for one workspace: leaves are panes, splits hold a ratio. */
object Layout {
    const val MIN_RATIO = 0.08f
    const val MAX_RATIO = 0.92f

    fun leaves(node: LayoutNode, out: MutableList<Pane> = ArrayList()): List<Pane> {
        when (node) {
            is LayoutNode.Leaf -> out.add(node.pane)
            is LayoutNode.Split -> {
                leaves(node.first, out)
                leaves(node.second, out)
            }
        }
        return out
    }

    fun compute(
        root: LayoutNode,
        left: Float,
        top: Float,
        right: Float,
        bottom: Float,
        gap: Float
    ): LayoutInfo {
        val rects = LinkedHashMap<Pane, RectF>()
        val dividers = ArrayList<DividerInfo>()
        if (right <= left || bottom <= top) return LayoutInfo(rects, dividers)

        fun rec(node: LayoutNode, l: Float, t: Float, r: Float, b: Float) {
            when (node) {
                is LayoutNode.Leaf -> rects[node.pane] = RectF(l, t, r, b)
                is LayoutNode.Split -> {
                    val bounds = RectF(l, t, r, b)
                    if (node.orientation == SplitOrient.HORIZONTAL) {
                        val avail = max(1f, r - l - gap)
                        val firstW = avail * node.ratio
                        val dx = l + firstW
                        rec(node.first, l, t, dx, b)
                        rec(node.second, dx + gap, t, r, b)
                        dividers.add(
                            DividerInfo(node, RectF(dx, t, dx + gap, b), bounds)
                        )
                    } else {
                        val avail = max(1f, b - t - gap)
                        val firstH = avail * node.ratio
                        val dy = t + firstH
                        rec(node.first, l, t, r, dy)
                        rec(node.second, l, dy + gap, r, b)
                        dividers.add(
                            DividerInfo(node, RectF(l, dy, r, dy + gap), bounds)
                        )
                    }
                }
            }
        }
        rec(root, left, top, right, bottom)
        return LayoutInfo(rects, dividers)
    }

    fun findLeaf(root: LayoutNode, pane: Pane): LayoutNode.Leaf? = when (root) {
        is LayoutNode.Leaf -> if (root.pane === pane) root else null
        is LayoutNode.Split -> findLeaf(root.first, pane) ?: findLeaf(root.second, pane)
    }

    /** Replace leaf [target] with a split containing [newPane] on direction [dir]. */
    fun split(root: LayoutNode, target: Pane, dir: Dir, newPane: Pane): LayoutNode {
        val orient = if (dir == Dir.LEFT || dir == Dir.RIGHT) {
            SplitOrient.HORIZONTAL
        } else {
            SplitOrient.VERTICAL
        }
        val addFirst = (dir == Dir.LEFT || dir == Dir.UP)
        val newLeaf = LayoutNode.Leaf(newPane)

        fun replace(node: LayoutNode): LayoutNode {
            return when (node) {
                is LayoutNode.Leaf -> {
                    if (node.pane === target) {
                        if (addFirst) {
                            LayoutNode.Split(orient, 0.5f, newLeaf, node)
                        } else {
                            LayoutNode.Split(orient, 0.5f, node, newLeaf)
                        }
                    } else {
                        node
                    }
                }
                is LayoutNode.Split -> {
                    node.first = replace(node.first)
                    node.second = replace(node.second)
                    node
                }
            }
        }
        return replace(root)
    }

    /** Remove [target]. Returns null if the tree was only that leaf. */
    fun close(root: LayoutNode, target: Pane): LayoutNode? {
        fun remove(node: LayoutNode): LayoutNode? {
            return when (node) {
                is LayoutNode.Leaf -> if (node.pane === target) null else node
                is LayoutNode.Split -> {
                    val f = remove(node.first)
                    val s = remove(node.second)
                    when {
                        f == null -> s
                        s == null -> f
                        else -> {
                            node.first = f
                            node.second = s
                            node
                        }
                    }
                }
            }
        }
        return remove(root)
    }

    /** Swap two pane leaves while keeping the split tree unchanged. */
    fun swapPanes(root: LayoutNode, a: Pane, b: Pane): Boolean {
        val la = findLeaf(root, a) ?: return false
        val lb = findLeaf(root, b) ?: return false
        if (la === lb) return false
        val tmp = la.pane
        la.pane = lb.pane
        lb.pane = tmp
        return true
    }

    private fun pathTo(
        node: LayoutNode,
        target: Pane,
        path: MutableList<Pair<LayoutNode.Split, Boolean>>
    ): Boolean {
        return when (node) {
            is LayoutNode.Leaf -> node.pane === target
            is LayoutNode.Split -> {
                path.add(node to true)
                if (pathTo(node.first, target, path)) return true
                path.removeAt(path.size - 1)
                path.add(node to false)
                if (pathTo(node.second, target, path)) return true
                path.removeAt(path.size - 1)
                false
            }
        }
    }

    /**
     * Move the nearest split boundary matching the direction by [step].
     * RIGHT/DOWN increase the first child's share, LEFT/UP decrease it.
     */
    fun adjustResize(root: LayoutNode, target: Pane, dir: Dir, step: Float): Boolean {
        val path = ArrayList<Pair<LayoutNode.Split, Boolean>>()
        if (!pathTo(root, target, path)) return false
        val want = if (dir == Dir.LEFT || dir == Dir.RIGHT) {
            SplitOrient.HORIZONTAL
        } else {
            SplitOrient.VERTICAL
        }
        val delta = if (dir == Dir.RIGHT || dir == Dir.DOWN) step else -step
        for (i in path.indices.reversed()) {
            val split = path[i].first
            if (split.orientation != want) continue
            val old = split.ratio
            split.ratio = (old + delta).coerceIn(MIN_RATIO, MAX_RATIO)
            if (split.ratio != old) return true
        }
        return false
    }
}
