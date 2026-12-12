package os.yaai.tv

import android.view.LayoutInflater
import android.view.View
import android.view.ViewGroup
import android.widget.BaseAdapter
import android.widget.ImageView
import android.widget.TextView

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
// screen: docs/screens/now-playing.screen.md#behaviours
internal data class QueuePick(val entry: Long, val title: String, val provider: String, val failed: Boolean)
internal data class Upcoming(val items: List<QueuePick>, val next: Int?)

internal fun upcoming(queue: List<QueuePick>, playing: Long): Upcoming {
    val current = queue.indexOfFirst { it.entry == playing }
    val items = queue.filter { !it.failed && it.entry != playing }
    val before = if (current < 0) 0 else queue.subList(0, current).count { !it.failed }
    return Upcoming(items, before.takeIf { it < items.size })
}

// INV-PRODUCT-001: only the open collection, explicit query or matching credits.
private val episode = Regex("^(?:S[0-9]+)?E[0-9]+(?:–[0-9]+)? · ")
internal fun relatedPlayback(youtube: Boolean, collection: Boolean, search: Boolean, current: String, candidate: String): Boolean {
    if (search || collection && !youtube) return true
    if (youtube) return current.isNotBlank() && current == candidate
    val credit = current.replaceFirst(episode, "").substringBefore(" · ").trim()
    return credit.any(Char::isLetter) && credit == candidate.replaceFirst(episode, "").substringBefore(" · ").trim()
}

internal data class PlaybackChoice(val title: String, val detail: String, val entry: Long = 0, val index: Int? = null)

internal class PlaybackChoices(
    private val inflater: LayoutInflater,
    loading: String,
    private val artwork: (Int) -> TileArt?
) : BaseAdapter() {
    private var rows = listOf(PlaybackChoice(loading, ""))

    fun replace(items: List<PlaybackChoice>) {
        rows = items
        notifyDataSetChanged()
    }

    override fun getCount() = rows.size
    override fun getItem(position: Int) = rows[position]
    override fun getItemId(position: Int) = position.toLong()
    override fun areAllItemsEnabled() = false
    override fun isEnabled(position: Int) = rows[position].let { it.entry != 0L || it.index != null }

    override fun getView(position: Int, convertView: View?, parent: ViewGroup): View {
        val view = convertView ?: inflater.inflate(R.layout.playback_choice, parent, false)
        val row = rows[position]
        view.findViewById<TextView>(R.id.playbackChoiceTitle).text = row.title
        view.findViewById<TextView>(R.id.playbackChoiceDetail).apply {
            text = row.detail
            visibility = if (row.detail.isBlank()) View.GONE else View.VISIBLE
        }
        val art = row.index?.let(artwork)
        view.findViewById<ImageView>(R.id.playbackChoiceImage).apply {
            if (art != null) setImageBitmap(art.bitmap)
            else setImageResource(if (row.entry != 0L) R.drawable.player_queue else R.drawable.player_play)
            scaleType = if (art != null) ImageView.ScaleType.FIT_CENTER else ImageView.ScaleType.CENTER_INSIDE
            imageTintList = if (art == null) context.getColorStateList(R.color.label) else null
            visibility = if (isEnabled(position)) View.VISIBLE else View.GONE
        }
        view.pointerIcon = android.view.PointerIcon.getSystemIcon(view.context,
            if (isEnabled(position)) android.view.PointerIcon.TYPE_HAND else android.view.PointerIcon.TYPE_ARROW)
        return view
    }
}
