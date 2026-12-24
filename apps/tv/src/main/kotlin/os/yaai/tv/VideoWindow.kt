package os.yaai.tv

import android.view.ViewGroup
import android.widget.GridLayout
import android.widget.Space
import org.json.JSONObject

// screen: docs/screens/youtube-home.screen.md#tv-collections
/** Arrival indices belong to the provider. A recycled button only represents an index while mounted. */
internal class VideoWindow(
    private val grid: GridLayout,
    private val shelves: BrowseShelves,
    private val bind: (Int, Entry, YouTubeCard?) -> YouTubeCard,
    private val release: (YouTubeCard) -> Unit
) {
    class Entry(val video: JSONObject, val shelf: Shelf?) {
        val id = video.getString("id")
        var creditRequested = false
        var replacement: String? = null
        fun title(dearrow: Boolean) = replacement ?: video.recordingTitle(dearrow)
    }

    val entries = mutableListOf<Entry>()
    val mounted = mutableMapOf<Int, YouTubeCard>()
    fun indexOf(card: android.widget.Button) = mounted.entries.firstOrNull { it.value === card }?.key
    private var rendered = emptyList<Int>()
    private var renderedCount = 0
    private val pool = ArrayDeque<YouTubeCard>()
    private val before = Space(grid.context)
    private val after = Space(grid.context)
    var pitch = 0
        private set

    fun reset() {
        mounted.values.forEach(release)
        mounted.clear()
        pool.clear()
        rendered = emptyList()
        pitch = 0
    }

    private fun spacer(view: Space, height: Int) {
        if (height == 0) {
            grid.removeView(view)
            return
        }
        if (view.parent != null && view.layoutParams.height == height) return
        val params = GridLayout.LayoutParams().apply {
            columnSpec = GridLayout.spec(0, grid.columnCount)
            this.height = height
            width = 0
        }
        if (view.parent == null) grid.addView(view, if (view === before) 0 else -1, params)
        else view.layoutParams = params
    }

    fun display(range: List<Int>, selected: Int) {
        if (range.isEmpty()) return
        if (range == rendered && renderedCount == entries.size && (selected < 0 || selected in range) && mounted.size == range.size) return
        rendered = range
        renderedCount = entries.size
        val grouped = shelves.enabled
        val keep = range.toMutableSet()
        if (selected in entries.indices) keep.add(selected)
        mounted.entries.removeIf { (index, card) ->
            if (index in keep) return@removeIf false
            release(card)
            if (grouped) shelves.recycle(card) else grid.removeView(card)
            pool.addLast(card)
            true
        }
        for (index in keep) mounted.getOrPut(index) {
            bind(index, entries[index], pool.removeFirstOrNull())
        }
        while (pool.size > grid.columnCount * 2) pool.removeLast()
        if (grouped) {
            if (selected !in range) mounted[selected]?.let(shelves::recycle)
            shelves.display(grid, mounted, range) { top, bottom ->
                spacer(before, top)
                spacer(after, bottom)
            }
            return
        }
        // The selected remote card can be outside the touch viewport. Keep its identity, not its layout.
        if (selected !in range) mounted[selected]?.let { grid.removeView(it) }
        val sample = mounted.getValue(range.first())
        val params = sample.layoutParams as GridLayout.LayoutParams
        pitch = params.height + params.topMargin + params.bottomMargin
        val columns = grid.columnCount
        val first = range.first() / columns
        spacer(before, first * pitch)
        val start = if (first == 0) 0 else 1
        for ((position, index) in range.withIndex()) {
            val card = mounted.getValue(index)
            if (card.parent == null) grid.addView(card, start + position)
        }
        val remaining = entries.size - range.last() - 1
        spacer(after, (remaining + columns - 1) / columns * pitch)
    }
}
