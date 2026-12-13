package os.yaai.tv

import android.content.Context
import android.graphics.drawable.GradientDrawable
import android.icu.text.CompactDecimalFormat
import android.text.TextUtils
import android.view.Gravity
import android.view.MotionEvent
import android.view.PointerIcon
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import androidx.recyclerview.widget.LinearLayoutManager
import androidx.recyclerview.widget.RecyclerView

// screen: docs/screens/livestreams.screen.md
internal fun Context.streamPx(size: Int) = (size * resources.displayMetrics.density).toInt()

// screen: docs/screens/livestreams.screen.md#behaviours
internal class LiveBadge(private val host: Context) {
    private val numbers = CompactDecimalFormat.getInstance(host.resources.configuration.locales[0],
        CompactDecimalFormat.CompactStyle.SHORT)

    fun label(audience: String?, viewers: Long? = null): String =
        audience?.takeIf(String::isNotBlank)
            ?: viewers?.takeIf { it >= 0 }?.let { numbers.format(it) + " " + host.getString(R.string.streams_viewers) }
            ?: host.getString(R.string.live)
}

internal fun Context.streamLabel(size: Float, heading: Boolean = false) = TextView(this).apply {
    setTextAppearance(R.style.Heading)
    setTextColor(context.getColor(if (heading) R.color.foreground else R.color.credit))
    textSize = size
    maxLines = 1
    ellipsize = TextUtils.TruncateAt.END
    isAccessibilityHeading = heading
    if (!heading) fontVariationSettings = "'wght' 480"
}

/** A row mounts only the visible cards. A grid is a list of one-viewport rows. */
internal class StreamsRows(
    private val host: Context,
    private val art: StreamsArt,
    private val scale: Float,
    private val columns: Int,
    private val selected: (StreamSpot) -> Unit,
    private val activate: (StreamSpot) -> Unit,
    private val hold: (StreamSpot) -> Unit,
) : RecyclerView.Adapter<StreamsRows.Line>() {
    private val manager = LinearLayoutManager(host)
    val list = RecyclerView(host).apply {
        layoutManager = manager
        itemAnimator = null
        isFocusable = false
        adapter = this@StreamsRows
    }
    private val liveBadge = LiveBadge(host)
    var rows = emptyList<StreamRow>()
        private set
    private var shelves = false
    private var ticket = 0

    fun update(next: List<StreamRow>, home: Boolean, spot: StreamSpot?) {
        if (rows == next && shelves == home) return
        ticket++
        rows = next
        shelves = home
        notifyDataSetChanged()
        if (spot != null) focus(spot) else manager.scrollToPositionWithOffset(0, 0)
    }

    fun cancelFocus() { ticket++ }

    fun focus(spot: StreamSpot) {
        val request = ++ticket
        val row = rows.getOrNull(spot.row) ?: return
        fun reveal(line: Line) {
            val strip = line.strip
            fun requestCard() {
                if (ticket != request || !list.isAttachedToWindow) return
                strip.findViewHolderForAdapterPosition(spot.column)?.itemView?.requestFocusFromTouch()
            }
            val card = strip.findViewHolderForAdapterPosition(spot.column)?.itemView
            if (card != null && card.left >= 0 && card.right <= strip.width) requestCard()
            else {
                val count = columns + if (row.portrait) 2 else 0
                val start = (spot.column - count + 1).coerceAtLeast(0)
                (strip.layoutManager as LinearLayoutManager).scrollToPositionWithOffset(
                    if (card != null && card.left < 0) spot.column else start, 0)
                strip.afterLayout { requestCard() }
            }
        }
        val visible = list.findViewHolderForAdapterPosition(spot.row) as? Line
        if (visible != null && !list.hasPendingAdapterUpdates() &&
            visible.itemView.top >= 0 && visible.itemView.bottom <= list.height) reveal(visible)
        else {
            manager.scrollToPositionWithOffset(spot.row, 0)
            list.afterLayout {
                if (request == ticket) (list.findViewHolderForAdapterPosition(spot.row) as? Line)?.let { reveal(it) }
            }
        }
    }

    private fun View.afterLayout(action: () -> Unit) {
        addOnLayoutChangeListener(object : View.OnLayoutChangeListener {
            override fun onLayoutChange(view: View, l: Int, t: Int, r: Int, b: Int, ol: Int, ot: Int, or: Int, ob: Int) {
                removeOnLayoutChangeListener(this)
                action()
            }
        })
    }

    override fun getItemCount() = rows.size
    override fun onCreateViewHolder(parent: ViewGroup, viewType: Int) = Line(LinearLayout(host))
    override fun onBindViewHolder(holder: Line, position: Int) = holder.bind(rows[position])

    inner class Line(body: LinearLayout) : RecyclerView.ViewHolder(body) {
        private val heading = host.streamLabel(20 * scale, true)
        private val cards = Cards { column ->
            val row = bindingAdapterPosition
            if (row == RecyclerView.NO_POSITION || column == RecyclerView.NO_POSITION) null
            else StreamSpot(row, column)
        }
        val strip = RecyclerView(host).apply {
            layoutManager = LinearLayoutManager(host, RecyclerView.HORIZONTAL, false)
            itemAnimator = null
            isFocusable = false
            adapter = cards
        }
        init {
            body.orientation = LinearLayout.VERTICAL
            body.layoutParams = RecyclerView.LayoutParams(-1, -2)
            heading.setPadding(host.streamPx(8), 0, 0, host.streamPx(4))
            body.addView(heading, -1, -2)
            body.addView(strip, -1, -2)
        }

        fun bind(row: StreamRow) {
            heading.visibility = if (shelves) View.VISIBLE else View.GONE
            if (shelves) heading.setText(when (row.shelf) {
                StreamShelf.HISTORY -> R.string.streams_history
                StreamShelf.FOLLOWING -> R.string.streams_following
                StreamShelf.GAMES -> R.string.streams_games
                StreamShelf.POPULAR -> R.string.streams_popular
                StreamShelf.DISCOVERY -> R.string.streams_discovery
                StreamShelf.RESULTS -> R.string.live
            })
            if (cards.row?.shelf != row.shelf) strip.scrollToPosition(0)
            cards.row = row
            cards.notifyDataSetChanged()
        }
    }

    private inner class Cards(val spot: (Int) -> StreamSpot?) : RecyclerView.Adapter<Card>() {
        var row: StreamRow? = null
        override fun getItemCount() = row?.cards?.size ?: 0
        override fun onCreateViewHolder(parent: ViewGroup, viewType: Int) = Card(LinearLayout(host), spot)
        override fun onBindViewHolder(holder: Card, position: Int) {
            val line = requireNotNull(row)
            val count = columns + if (line.portrait) 2 else 0
            holder.bind(line.cards[position], list.width / count, line.shelf == StreamShelf.HISTORY)
        }
    }

    private inner class Card(val body: LinearLayout, spot: (Int) -> StreamSpot?) : RecyclerView.ViewHolder(body) {
        val frame = FrameLayout(host)
        val image = ImageView(host)
        val title = host.streamLabel(15 * scale)
        val credit = host.streamLabel(13 * scale)
        val badge = host.streamLabel(12 * scale)
        init {
            body.orientation = LinearLayout.VERTICAL
            body.isFocusableInTouchMode = true
            body.pointerIcon = PointerIcon.getSystemIcon(host, PointerIcon.TYPE_HAND)
            body.defaultFocusHighlightEnabled = false
            body.setPadding(host.streamPx(4), 0, host.streamPx(4), host.streamPx(13))
            frame.setBackgroundResource(R.drawable.portrait_focus)
            val inset = host.streamPx(4)
            frame.setPadding(inset, inset, inset, inset)
            image.setBackgroundResource(R.drawable.feature)
            image.scaleType = ImageView.ScaleType.CENTER_INSIDE
            image.clipToOutline = true
            art.slot(image)
            frame.addView(image, -1, -1)
            badge.setTextColor(host.getColor(R.color.foreground))
            badge.background = GradientDrawable().apply {
                setColor(host.getColor(R.color.live_plate))
                cornerRadius = inset.toFloat()
            }
            badge.setPadding(host.streamPx(5), 0, host.streamPx(5), 0)
            badge.fontFeatureSettings = "tnum"
            frame.addView(badge, FrameLayout.LayoutParams(-2, -2, Gravity.END or Gravity.BOTTOM).apply {
                marginEnd = host.streamPx(5)
                bottomMargin = host.streamPx(5)
            })
            body.addView(frame)
            title.setTextColor(host.getColor(R.color.foreground))
            title.setTextAppearance(R.style.Heading)
            for (line in listOf(title, credit)) {
                line.setPadding(inset, 0, inset, 0)
                body.addView(line, -1, -2)
            }
            for (part in listOf(frame, title, credit)) part.importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
            body.setOnFocusChangeListener { _, focused ->
                frame.isSelected = focused
                if (focused) spot(bindingAdapterPosition)?.let(selected)
            }
            body.setOnHoverListener { view, event ->
                if (event.action == MotionEvent.ACTION_HOVER_ENTER) view.requestFocusFromTouch()
                false
            }
            body.setOnClickListener { spot(bindingAdapterPosition)?.let(activate) }
            body.setOnLongClickListener {
                spot(bindingAdapterPosition)?.let(hold)
                true
            }
            body.accessibilityDelegate = object : View.AccessibilityDelegate() {
                override fun onInitializeAccessibilityNodeInfo(host: View, info: android.view.accessibility.AccessibilityNodeInfo) {
                    super.onInitializeAccessibilityNodeInfo(host, info)
                    info.className = android.widget.Button::class.java.name
                }
            }
        }

        fun bind(item: StreamItem, width: Int, history: Boolean) {
            body.isLongClickable = history
            val portrait = item.category != null
            body.layoutParams = RecyclerView.LayoutParams(width, -2)
            val w = (width - host.streamPx(16)).coerceAtLeast(1)
            frame.layoutParams = LinearLayout.LayoutParams(-1, host.streamPx(8) + if (portrait) w * 4 / 3 else w * 9 / 16)
            art.bind(image, item.image)
            title.text = item.title
            val source = host.getString(if (item.key.startsWith("youtube:")) R.string.youtube else R.string.streams_twitch)
            credit.visibility = if (portrait) View.GONE else View.VISIBLE
            credit.text = listOf(item.author, source, item.game).filter { it.isNotEmpty() }.joinToString("\u2003")
            badge.visibility = if (portrait) View.GONE else View.VISIBLE
            badge.text = liveBadge.label(item.audience, item.viewers)
            body.contentDescription = if (portrait) item.title else listOf(title.text, credit.text, badge.text).joinToString(", ")
        }
    }
}
