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

private var shelfTypeface: android.graphics.Typeface? = null

internal fun TextView.useShelfTypeface() {
    val face = shelfTypeface
    if (face != null) typeface = face else {
        typeface = resources.getFont(R.font.allo)
        fontVariationSettings = "'wght' 720"
        shelfTypeface = typeface
    }
}

private fun shelfHeading(context: android.content.Context, title: String, scale: Float): TextView = TextView(context).apply {
    val density = resources.displayMetrics.density
    text = title
    setTextColor(context.getColor(R.color.foreground))
    useShelfTypeface()
    textSize = 19 * scale
    isAccessibilityHeading = true
    maxLines = 1
    ellipsize = android.text.TextUtils.TruncateAt.END
    val pad = (5 * density).toInt()
    setPadding(pad, pad, pad, 0)
}

// screen: docs/screens/tv-home.screen.md#for-you
// Retain the entering edge and the outgoing card during a one-column scroll.
internal fun shelfWindow(first: Int?, column: Int, width: Int, count: Int): IntRange {
    // During remount the focused card may land at either edge. Retain both possible windows until layout.
    if (first == null) return (column - width).coerceAtLeast(0) until minOf(count, column + width + 2)
    val start = first.coerceIn(column - width + 1, column).coerceIn(0, (count - width).coerceAtLeast(0))
    return (start - 1).coerceAtLeast(0) until minOf(count, start + width + 2)
}

// The edge previews are outside the full columns, even after the sidebar changes the pitch.
internal fun shelfOffset(current: Int, column: Int, columns: Int, pitch: Int): Int =
    current.coerceIn((column - columns + 1).coerceAtLeast(0) * pitch, column * pitch)

// screen: docs/screens/tv-home.screen.md#for-you
internal fun videoFrame(start: Int, count: Int, columns: Int) = start until minOf(count, start + columns)

private fun HorizontalScrollView.pitch(columns: Int): Int {
    val line = getChildAt(0)
    return (width - line.paddingStart - line.paddingEnd) / columns
}

// The focused row first, then the rows that share its viewport.
private val unfilledOrder = listOf(0, 1, -1, 2)

internal fun shelfId(name: String) = java.util.UUID.nameUUIDFromBytes(name.toByteArray()).toString().take(13)

internal class BrowseShelves {
    var order = emptyList<String>()
    var videos = false
    var discovered: MutableMap<String, KnownShelf>? = null
    val lead get() = rows.firstOrNull()?.indices?.firstOrNull() ?: 0
    // Keep variable-length provider headings out of profile storage.
    private val Shelf.preferenceKey get() = when {
        key.startsWith("yt:") -> shelfId("yt:$title")
        key.startsWith("tv:") -> shelfId(key)
        else -> key
    }
    private val Shelf.rank get() = order.rank(preferenceKey, shelfFamily(key, videos))
    private class Body(val view: LinearLayout, val strip: HorizontalScrollView)
    private class Row(val shelf: Shelf, var ordinal: Int, val heading: Boolean) {
        var body: Body? = null
        val view get() = checkNotNull(body).view
        val strip get() = checkNotNull(body).strip
        var top = 0
        val indices = mutableListOf<Int>()
        var gap: android.widget.Space? = null
    }
    private val visible = mutableSetOf<Row>()
    private var makeRow: ((Row, Int) -> Unit)? = null
    private var headingHeight = 0
    private var totalHeight = 0
    private var firstOutside = false
    private val rows = mutableListOf<Row>()
    private val tails = mutableMapOf<Shelf, Row>()
    private val positions = mutableMapOf<String, Int>()
    private val original = mutableMapOf<Button, GridLayout.LayoutParams>()
    private class Position(val row: Row, val column: Int)
    private val byIndex = mutableListOf<Position>()
    val enabled get() = rows.isNotEmpty()
    fun first(index: Int) = (row(index)?.ordinal ?: 0) == 0
    fun leading(index: Int) = row(index)?.indices?.firstOrNull() == index
    private fun row(index: Int) = byIndex.getOrNull(index)?.row
    fun nearBottom(index: Int) = (row(index)?.ordinal ?: 0) >= rows.size - 2
    fun nearEnd(index: Int, columns: Int): Boolean {
        val position = byIndex.getOrNull(index) ?: return false
        return tails[position.row.shelf] === position.row && position.row.indices.size - position.column <= columns
    }
    fun key(index: Int) = row(index)?.shelf?.key

    // screen: docs/screens/tv-home.screen.md#for-you
    /** Each mounted shelf from top to bottom, with the card that holds its remembered position. */
    fun headings(): List<Pair<Shelf, Int>> = rows.distinctBy { it.shelf }.map { row ->
        row.shelf to row.indices[(positions[row.shelf.key] ?: 0).coerceIn(0, row.indices.lastIndex)]
    }
    fun ordinal(index: Int) = row(index)?.let { current -> rows.distinctBy { it.shelf }.indexOfFirst { it.shelf == current.shelf } } ?: 0

    // screen: docs/screens/tv-home.screen.md#for-you
    // The closest carousel that still has no card to clip at the trailing edge.
    fun unfilled(index: Int, columns: Int, pageable: (String) -> Boolean): String? {
        val anchor = row(index)?.ordinal ?: 0
        return unfilledOrder.firstNotNullOfOrNull { delta ->
            val row = rows.getOrNull(anchor + delta) ?: return@firstNotNullOfOrNull null
            row.shelf.key.takeIf { row.shelf.horizontal && tails[row.shelf] === row && row.indices.size <= columns && pageable(it) }
        }
    }

    fun visibleRow(y: Int, old: Int, height: Int): Int? {
        fun at(top: Int): Row? {
            if (makeRow == null) return rows.lastOrNull { it.view.top <= top + height / 2 }
            val found = rows.binarySearchBy(top + height / 2) { it.top }
            return rows.getOrNull(if (found < 0) -found - 2 else found)
        }
        val visible = at(y) ?: return null
        if (visible === at(old)) return null
        return visible.indices.getOrNull(positions[visible.shelf.key] ?: 0) ?: visible.indices.first()
    }

    // A late provider can move the featured item without moving focus off its action.
    fun reveal(index: Int) {
        val target = row(index) ?: return
        val column = byIndex[index].column
        positions[target.shelf.key] = column
        target.strip.post {
            if (row(index) !== target || target.strip.hasFocus()) return@post
            val line = target.strip.getChildAt(0) as LinearLayout
            val card = line.getChildAt(column) ?: return@post
            target.strip.scrollTo((card.left + card.right - target.strip.width) / 2, 0)
        }
    }

    fun move(index: Int, direction: Int): Int? {
        if (index < 0 && direction == 20 && enabled) return lead
        val row = row(index) ?: return null
        val current = row.ordinal
        val column = byIndex[index].column
        positions[row.shelf.key] = column
        if (direction == 21 || direction == 22) return row.indices.getOrNull(column + if (direction == 21) -1 else 1) ?: index
        val other = rows.getOrNull(current + if (direction == 19) -1 else 1) ?: return if (direction == 19) -1 else index
        val desired = if (other.shelf.horizontal) positions[other.shelf.key] ?: 0 else column
        return other.indices[desired.coerceAtMost(other.indices.lastIndex)]
    }

    fun nearby(index: Int, width: Int): List<Int> {
        val anchor = row(index)?.ordinal ?: 0
        return listOf(0, 1, -1, 2, -2).flatMap { delta ->
            val row = rows.getOrNull(anchor + delta) ?: return@flatMap emptyList()
            val column = if (delta == 0) byIndex.getOrNull(index)?.column ?: 0 else positions[row.shelf.key] ?: 0
            val strip = row.body?.strip
            val pitch = strip?.pitch(width) ?: 0
            val first = if (strip != null && pitch > 0) strip.scrollX / pitch else null
            row.indices.slice(shelfWindow(first, column, width, row.indices.size))
        }
    }

    private var extended: View? = null

    // screen: docs/screens/tv-home.screen.md#library
    // Keep the clipping frame beside the sidebar from the first frame of its return.
    private fun extend(view: View, start: Int, end: Int) {
        val params = view.layoutParams as ViewGroup.MarginLayoutParams
        params.marginStart = -start
        params.marginEnd = -end
        view.layoutParams = params
    }

    fun detach() {
        extended?.let { extend(it, 0, 0) }
        extended = null
        original.forEach { (card, params) ->
            (card.parent as? ViewGroup)?.removeView(card)
            card.layoutParams = params
        }
        original.clear()
        reservedRows = 0
        visible.clear()
        makeRow = null
        byIndex.clear()
        tails.clear()
        rows.clear()
    }

    fun clear() {
        detach()
        positions.clear()
    }

    fun mount(grid: GridLayout, cards: List<Button>, scale: Float, motion: Boolean, firstHeadingOutside: Boolean, browse: (Int) -> Unit) {
        detach()
        grid.removeAllViews()
        append(grid, cards, scale, motion, firstHeadingOutside, browse)
    }

    // A continuation only attaches its new cards. Their action indices follow provider arrival,
    // even when a page extends an older shelf above a newer one.
    fun append(grid: GridLayout, cards: List<Button>, scale: Float, motion: Boolean, firstHeadingOutside: Boolean,
               browse: (Int) -> Unit) = append(grid, cards, scale, motion, firstHeadingOutside, browse, null)

    fun append(grid: GridLayout, cards: List<Button>, scale: Float, motion: Boolean, firstHeadingOutside: Boolean,
               browse: (Int) -> Unit, models: List<Shelf>?) {
        val root = grid.rootView.findViewById<ViewGroup>(R.id.home_content)
        val pane = root.findViewById<View>(R.id.collection_pane)
        // Reserve edge previews before the first short page grows past the viewport.
        val start = if (pane.visibility == View.GONE && root.findViewById<View>(R.id.catalog_pane)?.isShown != true) root.paddingStart else 0
        val end = root.paddingEnd
        if (extended == null) {
            extended = (pane.parent as View).also { extend(it, start, end) }
        }
        fun create(row: Row, slot: Int) {
            val container = LinearLayout(grid.context).apply { orientation = LinearLayout.VERTICAL }
            if (row.heading) container.addView(shelfHeading(grid.context, row.shelf.title, scale).apply {
                if (firstHeadingOutside && row.ordinal == 0) visibility = View.GONE
            }, LinearLayout.LayoutParams(
                ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.WRAP_CONTENT
            ).apply { marginStart = start; marginEnd = end })
            val strip = HorizontalScrollView(grid.context).apply {
                isHorizontalScrollBarEnabled = false
                isSmoothScrollingEnabled = false
                isFocusable = false
                addView(LinearLayout(context).apply { setPaddingRelative(start, 0, end, 0) })
            }
            container.addView(strip)
            grid.addView(container, slot, GridLayout.LayoutParams().apply {
                columnSpec = GridLayout.spec(0, grid.columnCount, GridLayout.FILL, 1f)
                width = 0
                height = ViewGroup.LayoutParams.WRAP_CONTENT
            })
            row.body = Body(container, strip)
            if (row.shelf.horizontal) trackStrip(grid, row, motion, browse)
        }
        if (models != null && makeRow == null) {
            firstOutside = firstHeadingOutside
            makeRow = ::create
            headingHeight = shelfHeading(grid.context, " ", scale).apply { measure(0, 0) }.measuredHeight
        }
        for (offset in 0 until (models?.size ?: cards.size)) {
            val shelf = models?.get(offset) ?: cards[offset].getTag(R.id.browse_shelf) as Shelf
            val tail = tails[shelf]
            val target = if (tail != null && (shelf.horizontal || tail.indices.size < grid.columnCount)) tail else {
                val key = shelf.preferenceKey
                if (key != shelf.key || key == "videos" || (videos && (key == "later" || key.startsWith(LENGTH_SHELF)))) {
                    discovered?.takeIf { it.size < 64 }?.put(key, KnownShelf(shelf.title, shelfFamily(shelf.key, videos)))
                }
                val rank = shelf.rank
                val ordinal = tail?.let { it.ordinal + 1 } ?: shelfSlot(rows.map { it.shelf.rank }, rank)
                if (ordinal == 0 && firstHeadingOutside) {
                    (rows.firstOrNull()?.body?.view?.getChildAt(0) as? TextView)?.visibility = View.VISIBLE
                }
                val heading = tail == null && shelf.title.isNotEmpty()
                val next = Row(shelf, ordinal, heading)
                if (models == null) create(next, ordinal)
                rows.add(ordinal, next)
                for (i in ordinal + 1 until rows.size) rows[i].ordinal = i
                tails[shelf] = next
                next
            }
            val index = byIndex.size
            byIndex.add(Position(target, target.indices.size))
            target.indices.add(index)
            if (models == null) attach(target, cards[offset], -1)
        }
    }

    private fun attach(row: Row, card: Button, at: Int) {
        val params = card.layoutParams as GridLayout.LayoutParams
        original[card] = params
        val line = row.strip.getChildAt(0) as LinearLayout
        line.addView(card, at, LinearLayout.LayoutParams(params.width, params.height).apply {
            setMargins(params.leftMargin, params.topMargin, params.rightMargin, params.bottomMargin)
        })
    }

    fun recycle(card: Button) {
        (card.parent as? ViewGroup)?.removeView(card)
        original.remove(card)?.let { card.layoutParams = it }
    }

    // Keep the strip's real insets for pitch calculations. Only the unmounted prefix needs a spacer.
    private var reservedRows = 0

    fun display(grid: GridLayout, cards: Map<Int, YouTubeCard>, range: List<Int>, reserve: (Int, Int) -> Unit) {
        val groups = range.groupBy { byIndex[it].row }
        val orderedRows = groups.keys.sortedBy { it.ordinal }
        if (reservedRows != rows.size) {
            val sample = cards.getValue(range.first())
            val params = original[sample] ?: sample.layoutParams as GridLayout.LayoutParams
            val pitch = params.height + params.topMargin + params.bottomMargin
            totalHeight = 0
            for (row in rows) {
                row.top = totalHeight
                if (row.heading && (!firstOutside || row.ordinal != 0)) totalHeight += headingHeight
                totalHeight += pitch
            }
            reservedRows = rows.size
        }
        visible.removeIf { row ->
            if (row in groups) return@removeIf false
            grid.removeView(row.view)
            row.body = null
            row.gap = null
            true
        }
        val top = orderedRows.first().top
        val end = rows.getOrNull(orderedRows.last().ordinal + 1)?.top ?: totalHeight
        reserve(top, totalHeight - end)
        for ((slot, row) in orderedRows.withIndex()) {
            if (visible.add(row)) checkNotNull(makeRow)(row, slot + if (top > 0) 1 else 0)
            val indices = groups.getValue(row)
            val line = row.strip.getChildAt(0) as LinearLayout
            val ordered = indices.sortedBy { byIndex[it].column }
            val sample = cards.getValue(ordered.first())
            val params = original[sample] ?: sample.layoutParams as GridLayout.LayoutParams
            val pitch = params.width + params.leftMargin + params.rightMargin
            val gap = row.gap ?: android.widget.Space(line.context).also {
                row.gap = it
                line.addView(it, 0, LinearLayout.LayoutParams(0, 0))
            }
            val space = byIndex[ordered.first()].column * pitch
            if (gap.layoutParams.width != space) gap.layoutParams = LinearLayout.LayoutParams(space, 0)
            val width = line.paddingLeft + line.paddingRight + row.indices.size * pitch
            if (line.minimumWidth != width) line.minimumWidth = width
            val height = params.height + params.topMargin + params.bottomMargin
            if (line.minimumHeight != height) line.minimumHeight = height
            for ((offset, index) in ordered.withIndex()) {
                val card = cards.getValue(index)
                if (card.parent == null) attach(row, card, offset + 1)
            }
        }
    }

    private fun trackStrip(grid: GridLayout, row: Row, motion: Boolean, browse: (Int) -> Unit) {
        val strip = row.strip
        strip.setOnScrollChangeListener { _, x, _, old, _ ->
            if (!strip.isInTouchMode || strip.width == 0 || row.body?.view?.parent !== grid) return@setOnScrollChangeListener
            val pitch = strip.pitch(grid.columnCount).coerceAtLeast(1)
            if (x / pitch == old / pitch) return@setOnScrollChangeListener
            val column = (x / pitch + grid.columnCount / 2).coerceAtMost(row.indices.lastIndex)
            positions[row.shelf.key] = column
            browse(row.indices[column])
        }
        // A remounted strip can receive focus before it has a width. Restore before the first draw.
        strip.addOnLayoutChangeListener { _, _, _, _, _, oldLeft, _, oldRight, _ ->
            if (oldRight != oldLeft) return@addOnLayoutChangeListener
            strip.isSmoothScrollingEnabled = motion
            val column = positions[row.shelf.key] ?: 0
            if (column in 1..row.indices.lastIndex) {
                val pitch = strip.pitch(grid.columnCount)
                val offset = if (strip.hasFocus()) shelfOffset(0, column, grid.columnCount, pitch) else column * pitch
                strip.scrollTo(offset, 0)
            }
        }
    }

    fun align(grid: GridLayout, index: Int, motion: Boolean) {
        val row = row(index) ?: return
        val column = byIndex[index].column
        positions[row.shelf.key] = column
        if (row.shelf.horizontal) {
            val strip = row.strip
            if (strip.isLaidOut) {
                val target = shelfOffset(strip.scrollX, column, grid.columnCount, strip.pitch(grid.columnCount))
                if (motion) strip.smoothScrollTo(target, 0) else strip.scrollTo(target, 0)
            }
        }
        val scroll = grid.parent as ScrollView
        if (row.view.isLaidOut) settleScroll(scroll, row.view.top, motion)
        else row.view.post { if (row(index) === row && row.body?.view?.hasFocus() == true) settleScroll(scroll, row.view.top, false) }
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
