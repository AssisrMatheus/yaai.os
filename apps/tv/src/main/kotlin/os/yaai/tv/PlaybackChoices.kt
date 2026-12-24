package os.yaai.tv

import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import androidx.recyclerview.widget.RecyclerView
import androidx.recyclerview.widget.LinearLayoutManager
import android.widget.ImageView
import android.widget.TextView

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
// screen: docs/screens/now-playing.screen.md#behaviours
internal data class QueuePick(val entry: Long, val title: String, val provider: String, val failed: Boolean,
                              val selected: Boolean = false)
internal data class Upcoming(val items: List<QueuePick>, val next: Int?)

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
/** Provider continuations can append to an earlier row after other rows have arrived. */
internal inline fun shelfNeighbor(current: Int, size: Int, forward: Boolean,
                                  shelf: (Int) -> String?, video: (Int) -> String?): Int? {
    if (current !in 0 until size) return null
    val id = video(current) ?: return null
    val origin = shelf(current)
    val order = if (forward) current + 1 until size else current - 1 downTo 0
    return order.firstOrNull { shelf(it) == origin && video(it)?.let { key -> key != id } == true }
}

// screen: docs/screens/tv-queue.screen.md#behaviours
internal data class DirectSteps(val entry: Long? = null, val previous: Boolean = false, val next: Boolean = false) {
    fun available(forward: Boolean) = if (entry != null) forward else if (forward) next else previous
}

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
internal enum class CompletionAction { WAIT, NEXT, CLOSE }

internal fun directCompletion(steps: DirectSteps?, queueBusy: Boolean, loadingShelf: Boolean): CompletionAction = when {
    queueBusy || steps == null -> CompletionAction.WAIT
    steps.available(true) -> CompletionAction.NEXT
    loadingShelf -> CompletionAction.WAIT
    else -> CompletionAction.CLOSE
}

// screen: docs/screens/tv-queue.screen.md#behaviours
internal fun upcoming(queue: List<QueuePick>, playing: Long, removed: Boolean = false): Upcoming {
    // Removing the playing occurrence selects its successor, which may itself be unavailable.
    val start = when {
        removed -> queue.indexOfFirst { it.selected }.coerceAtLeast(0)
        playing != 0L -> queue.indexOfFirst { it.entry == playing } + 1
        else -> 0
    }
    val items = queue.filter { !it.failed && it.entry != playing }
    val before = queue.subList(0, start).count { !it.failed && it.entry != playing }
    return Upcoming(items, if (items.isEmpty()) null else before.takeIf { it < items.size } ?: 0)
}

// screen: docs/screens/tv-queue.screen.md#behaviours
/** Occurrence to focus once [removed] leaves [entries]: the one after it, else the one before it. */
internal fun focusAfterRemoval(entries: List<Long>, removed: Long): Long? {
    val index = entries.indexOf(removed)
    return if (index < 0) null else entries.getOrNull(index + 1) ?: entries.getOrNull(index - 1)
}

// INV-PRODUCT-001: only a collection, explicit search or the same YouTube channel.
internal fun relatedPlayback(youtube: Boolean, collection: Boolean, search: Boolean, current: String, candidate: String): Boolean =
    if (youtube) current.isNotBlank() && current == candidate else search || collection

internal data class PlaybackChoice(
    val title: String,
    val detail: String,
    val entry: Long = 0,
    val index: Int? = null,
    val source: SearchChoice? = null,
    val video: String? = null,
    val thumbnail: String? = null,
    val sibling: Int? = null,
    val historyVideo: String? = video
)

internal fun android.view.Window.placePlaybackShelf() {
    setGravity(android.view.Gravity.BOTTOM)
    val display = context.resources.displayMetrics
    attributes = attributes.apply {
        y = (display.heightPixels * 0.04f).toInt()
        dimAmount = 0.22f
    }
    setLayout((display.widthPixels * 0.92f).toInt(), (display.heightPixels * 0.55f).toInt())
}

internal class PlaybackChoices(
    private val root: View,
    private val youtube: Boolean,
    private val scale: Float,
    private val history: (String, String) -> Unit,
    private val artwork: (PlaybackChoice, ImageView) -> Unit,
    private val remove: (PlaybackChoice) -> Unit = {},
    private val activate: (PlaybackChoice) -> Unit
) {
    private val queue = root.findViewById<RecyclerView>(R.id.queueShelf)
    private val related = root.findViewById<RecyclerView>(R.id.relatedShelf)
    private var queueReady = false

    init {
        root.findViewById<TextView>(R.id.relatedHeading).setText(if (youtube) R.string.more_from_channel else R.string.related_titles)
        for (id in listOf(R.id.queueHeading, R.id.relatedHeading)) root.findViewById<TextView>(id).textSize = 21 * scale
        for (id in listOf(R.id.queueStatus, R.id.relatedStatus)) root.findViewById<TextView>(id).textSize = 16 * scale
        for (id in listOf(R.id.queuePending, R.id.relatedPending)) {
            root.findViewById<ShelfPlaceholder>(id).slots = shelfSlots(scale)
        }
        for (row in listOf(queue, related)) {
            row.layoutManager = LinearLayoutManager(root.context, RecyclerView.HORIZONTAL, false)
            row.itemAnimator = null
            row.isFocusable = false
        }
    }

    fun queue(items: List<PlaybackChoice>, target: Int?, error: Boolean) {
        queueReady = true
        bind(queue, R.id.queueStatus, items, if (error) R.string.playback_queue_error else R.string.queue_blank)
        if (items.isNotEmpty()) focus(queue, target ?: 0) else focus(related, 0)
    }

    fun related(items: List<PlaybackChoice>, error: Boolean) {
        bind(related, R.id.relatedStatus, items, when { !error -> R.string.playback_empty; youtube -> R.string.channel_error; else -> R.string.library_error })
        if (queueReady && queue.adapter?.itemCount == 0) focus(related, 0)
    }

    private fun focus(row: RecyclerView, position: Int) {
        if ((row.adapter?.itemCount ?: 0) <= position) return
        (row.layoutManager as LinearLayoutManager).scrollToPositionWithOffset(position, 0)
        row.addOnLayoutChangeListener(object : View.OnLayoutChangeListener {
            override fun onLayoutChange(v: View, l: Int, t: Int, r: Int, b: Int, ol: Int, ot: Int, or: Int, ob: Int) {
                row.removeOnLayoutChangeListener(this)
                row.findViewHolderForAdapterPosition(position)?.itemView?.requestFocusFromTouch()
            }
        })
    }

    fun atTop() = queue.hasFocus() || queue.adapter?.itemCount == 0 || !related.hasFocus()

    private fun bind(row: RecyclerView, status: Int, items: List<PlaybackChoice>, empty: Int) {
        root.findViewById<View>(if (row === queue) R.id.queuePending else R.id.relatedPending).visibility = View.GONE
        root.findViewById<TextView>(status).apply {
            visibility = if (items.isEmpty()) View.VISIBLE else View.GONE
            setText(empty)
        }
        row.adapter = object : RecyclerView.Adapter<Holder>() {
            override fun getItemCount() = items.size
            override fun onCreateViewHolder(parent: ViewGroup, type: Int): Holder {
                val view = LayoutInflater.from(parent.context).inflate(R.layout.playback_choice, parent, false)
                val params = view.layoutParams as RecyclerView.LayoutParams
                val slots = shelfSlots(scale)
                params.width = (parent.measuredWidth - parent.paddingLeft - parent.paddingRight) / slots -
                    params.leftMargin - params.rightMargin
                view.setOnFocusChangeListener { target, focused -> target.isSelected = focused }
                return Holder(view)
            }

            override fun onViewRecycled(holder: Holder) {
                holder.image.tag = null
                holder.image.setImageDrawable(null)
                holder.itemView.setOnClickListener(null)
                holder.itemView.setOnLongClickListener(null)
            }

            override fun onBindViewHolder(holder: Holder, position: Int) {
                val item = items[position]
                holder.title.text = item.title
                holder.title.textSize = 16 * scale
                holder.detail.text = item.detail
                holder.detail.textSize = 14 * scale
                holder.detail.visibility = if (item.detail.isBlank()) View.GONE else View.VISIBLE
                holder.image.clipToOutline = true
                holder.image.tag = item
                holder.image.setImageDrawable(null)
                artwork(item, holder.image)
                holder.itemView.setOnClickListener { activate(item) }
                // screen: docs/screens/tv-queue.screen.md#behaviours
                // screen: docs/screens/youtube-home.screen.md#watch-history
                holder.itemView.setOnLongClickListener {
                    if (item.entry != 0L) remove(item)
                    else history(item.historyVideo ?: return@setOnLongClickListener false, item.title)
                    true
                }
                holder.itemView.isLongClickable = item.entry != 0L || item.historyVideo != null
            }
        }
    }

    private class Holder(view: View) : RecyclerView.ViewHolder(view) {
        val title: TextView = view.findViewById(R.id.playbackChoiceTitle)
        val detail: TextView = view.findViewById(R.id.playbackChoiceDetail)
        val image: ImageView = view.findViewById(R.id.playbackChoiceImage)
    }
}
