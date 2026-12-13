package os.yaai.tv

import android.view.View
import android.view.ViewGroup
import android.view.animation.PathInterpolator
import android.widget.Button
import android.widget.GridLayout
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView

// screen: docs/screens/tv-home.screen.md#for-you
// screen: docs/screens/youtube-home.screen.md#tv-collections
internal val browseEase = PathInterpolator(0.215f, 0.61f, 0.355f, 1f)

internal data class Shelf(val key: String, val title: String, val horizontal: Boolean = true)

private fun shelfHeading(context: android.content.Context, title: String, scale: Float): TextView = TextView(context).apply {
    val density = resources.displayMetrics.density
    text = title
    setTextColor(context.getColor(R.color.foreground))
    typeface = resources.getFont(R.font.allo)
    fontVariationSettings = "'wght' 720"
    textSize = 19 * scale
    isAccessibilityHeading = true
    maxLines = 1
    ellipsize = android.text.TextUtils.TruncateAt.END
    val pad = (5 * density).toInt()
    setPadding(pad, pad, pad, 0)
}

// screen: docs/screens/tv-home.screen.md#for-you
// Retain the entering edge and the outgoing card during a one-column scroll.
internal fun shelfWindow(first: Int, column: Int, width: Int, count: Int): IntRange {
    val start = first.coerceIn(column - width + 1, column).coerceIn(0, (count - width).coerceAtLeast(0))
    return (start - 1).coerceAtLeast(0) until minOf(count, start + width + 2)
}

internal class BrowseShelves {
    private data class Row(val shelf: Shelf, val indices: List<Int>, val view: LinearLayout, val strip: HorizontalScrollView)
    private val rows = mutableListOf<Row>()
    private val positions = mutableMapOf<String, Int>()
    private val original = mutableMapOf<Button, GridLayout.LayoutParams>()
    private val byIndex = mutableMapOf<Int, Int>()
    val enabled get() = rows.isNotEmpty()
    fun first(index: Int) = (byIndex[index] ?: 0) == 0
    fun leading(index: Int) = row(index)?.indices?.firstOrNull() == index
    private fun row(index: Int) = byIndex[index]?.let(rows::get)
    fun nearBottom(index: Int) = (byIndex[index] ?: 0) >= rows.size - 2
    fun nearEnd(index: Int) = row(index)?.indices?.takeLast(3)?.contains(index) == true
    fun key(index: Int) = row(index)?.shelf?.key

    fun visibleRow(y: Int, old: Int, height: Int): Int? {
        fun at(top: Int) = rows.lastOrNull { it.view.top <= top + height / 2 }
        val visible = at(y) ?: return null
        if (visible === at(old)) return null
        return visible.indices.getOrNull(positions[visible.shelf.key] ?: 0) ?: visible.indices.first()
    }

    // A late provider can move the featured item without moving focus off its action.
    fun reveal(index: Int) {
        val target = row(index) ?: return
        val column = target.indices.indexOf(index)
        positions[target.shelf.key] = column
        target.strip.post {
            if (row(index) !== target || target.strip.hasFocus()) return@post
            val line = target.strip.getChildAt(0) as LinearLayout
            val card = line.getChildAt(column) ?: return@post
            target.strip.scrollTo((card.left + card.right - target.strip.width) / 2, 0)
        }
    }

    fun move(index: Int, direction: Int): Int? {
        val current = byIndex[index] ?: return null
        val row = rows[current]
        val column = row.indices.indexOf(index)
        positions[row.shelf.key] = column
        if (direction == 21 || direction == 22) return row.indices.getOrNull(column + if (direction == 21) -1 else 1) ?: index
        val other = rows.getOrNull(current + if (direction == 19) -1 else 1) ?: return if (direction == 19) -1 else index
        val desired = if (other.shelf.horizontal) positions[other.shelf.key] ?: 0 else column
        return other.indices[desired.coerceAtMost(other.indices.lastIndex)]
    }

    fun nearby(index: Int, width: Int): List<Int> {
        val anchor = byIndex[index] ?: 0
        return listOf(0, 1, -1, 2, -2).flatMap { delta ->
            val row = rows.getOrNull(anchor + delta) ?: return@flatMap emptyList()
            val column = if (delta == 0) row.indices.indexOf(index).coerceAtLeast(0) else positions[row.shelf.key] ?: 0
            val line = row.strip.getChildAt(0) as LinearLayout
            val pitch = (row.strip.width - line.paddingEnd) / width
            val first = if (pitch > 0) row.strip.scrollX / pitch else column
            row.indices.slice(shelfWindow(first, column, width, row.indices.size))
        }
    }

    private var extended: View? = null

    // screen: docs/screens/tv-home.screen.md#library
    // Only the shelf viewport uses the trailing safe inset. Card pitch stays on the content grid.
    private fun extend(view: View, inset: Int) {
        val params = view.layoutParams as ViewGroup.MarginLayoutParams
        params.marginEnd = -inset
        view.layoutParams = params
    }

    fun detach() {
        extended?.let { extend(it, 0) }
        extended = null
        original.forEach { (card, params) ->
            (card.parent as? ViewGroup)?.removeView(card)
            card.layoutParams = params
        }
        original.clear()
        byIndex.clear()
        rows.clear()
    }

    fun clear() {
        detach()
        positions.clear()
    }

    fun mount(grid: GridLayout, cards: List<Button>, scale: Float, motion: Boolean, firstHeadingOutside: Boolean, browse: (Int) -> Unit) {
        detach()
        grid.removeAllViews()
        val context = grid.context
        val groups = cards.indices.groupBy { cards[it].getTag(R.id.browse_shelf) as Shelf }
        val root = grid.rootView.findViewById<ViewGroup>(R.id.home_content)
        val inset = root.paddingEnd
        if (groups.any { (shelf, group) -> shelf.horizontal && group.size > grid.columnCount }) {
            extended = root.findViewById<View>(R.id.collection_pane).parent as View
            extend(requireNotNull(extended), inset)
        }
        for ((shelf, group) in groups) {
            val chunks = if (shelf.horizontal) listOf(group) else group.chunked(grid.columnCount)
            chunks.forEachIndexed { part, indices ->
                val container = LinearLayout(context).apply { orientation = LinearLayout.VERTICAL }
                if (part == 0 && shelf.title.isNotEmpty() && !(firstHeadingOutside && rows.isEmpty())) {
                    container.addView(shelfHeading(context, shelf.title, scale))
                }
                val strip = HorizontalScrollView(context).apply {
                    isHorizontalScrollBarEnabled = false
                    isSmoothScrollingEnabled = motion
                    isFocusable = false
                }
                val line = LinearLayout(context)
                if (shelf.horizontal && indices.size > grid.columnCount) line.setPaddingRelative(0, 0, inset, 0)
                strip.addView(line)
                container.addView(strip)
                indices.forEach { index ->
                    byIndex[index] = rows.size
                    val card = cards[index]
                    val params = card.layoutParams as GridLayout.LayoutParams
                    original[card] = params
                    line.addView(card, LinearLayout.LayoutParams(params.width, params.height).apply {
                        setMargins(params.leftMargin, params.topMargin, params.rightMargin, params.bottomMargin)
                    })
                }
                grid.addView(container, GridLayout.LayoutParams().apply {
                    columnSpec = GridLayout.spec(0, grid.columnCount, GridLayout.FILL, 1f)
                    width = 0
                    height = ViewGroup.LayoutParams.WRAP_CONTENT
                })
                rows.add(Row(shelf, indices, container, strip))
                if (shelf.horizontal) strip.setOnScrollChangeListener { _, x, _, old, _ ->
                    if (!strip.isInTouchMode || strip.width == 0 || container.parent !== grid) return@setOnScrollChangeListener
                    val pitch = ((strip.width - line.paddingEnd) / grid.columnCount).coerceAtLeast(1)
                    if (x / pitch == old / pitch) return@setOnScrollChangeListener
                    val column = (x / pitch + grid.columnCount / 2).coerceAtMost(indices.lastIndex)
                    positions[shelf.key] = column
                    browse(indices[column])
                }
                val remembered = positions[shelf.key] ?: 0
                if (remembered > 0) strip.post {
                    if (!strip.hasFocus()) strip.scrollTo(line.getChildAt(remembered)?.left ?: 0, 0)
                }
            }
        }
    }

    fun align(grid: GridLayout, index: Int, motion: Boolean) {
        val row = row(index) ?: return
        val column = row.indices.indexOf(index)
        positions[row.shelf.key] = column
        if (row.shelf.horizontal) {
            val strip = row.strip
            val line = strip.getChildAt(0) as LinearLayout
            val card = line.getChildAt(column)
            if (card.isLaidOut) {
                val margin = (card.layoutParams as LinearLayout.LayoutParams).marginEnd
                val right = card.right + margin + line.paddingEnd - strip.width
                val left = card.left - margin
                val target = strip.scrollX.coerceIn(right.coerceAtMost(left), left)
                if (motion) strip.smoothScrollTo(target, 0) else strip.scrollTo(target, 0)
            }
        }
        val scroll = grid.parent as ScrollView
        if (row.view.isLaidOut) settleScroll(scroll, row.view.top, motion)
        else row.view.post { if (row(index) === row && row.view.hasFocus()) settleScroll(scroll, row.view.top, false) }
    }
}

// screen: docs/screens/tv-home.screen.md#library
// spec: docs/architecture/vision.md#collection-navigation
// A grid row is identified by its leading card in the current column layout.
internal data class RowAnchor(val lead: Any, val columns: Int)

// Only travel to another row of the same attached grid replays the vertical settle.
// Horizontal moves, late layout passes, column changes and a replaced collection keep or snap the position.
internal fun replaysSettle(previous: RowAnchor?, current: RowAnchor, previousAttached: Boolean) =
    previous != null && previousAttached && previous.columns == current.columns && previous.lead !== current.lead

// The focused row meets the top of the viewport, so the preceding row's captions leave the view.
internal fun rowTop(cardTop: Int, topMargin: Int) = (cardTop - topMargin).coerceAtLeast(0)

// The final scroll position owns focus immediately. Only the remaining distance animates.
// An unchanged position leaves any running settle alone so horizontal input never restarts it.
internal fun settleScroll(scroll: ScrollView, target: Int, motion: Boolean) {
    val content = scroll.getChildAt(0) ?: return
    val old = scroll.scrollY
    scroll.scrollTo(0, target.coerceAtLeast(0))
    if (old == scroll.scrollY) return
    content.animate().cancel()
    val limit = scroll.height / 2f
    content.translationY = if (motion) (content.translationY + scroll.scrollY - old).coerceIn(-limit, limit) else 0f
    if (motion) content.animate().translationY(0f)
        .setDuration(scroll.resources.getInteger(R.integer.row_settle).toLong()).setInterpolator(browseEase).start()
}
