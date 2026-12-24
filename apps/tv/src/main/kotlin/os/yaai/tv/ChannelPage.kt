package os.yaai.tv

import android.app.Activity
import android.app.AlertDialog
import android.app.Dialog
import android.graphics.Bitmap
import android.view.View
import android.view.ViewGroup
import android.graphics.drawable.InsetDrawable
import android.view.Gravity
import android.view.KeyEvent
import android.widget.Button
import android.widget.FrameLayout
import androidx.recyclerview.widget.LinearLayoutManager
import android.widget.ImageView
import android.widget.LinearLayout
import androidx.recyclerview.widget.RecyclerView
import android.widget.TextView
import java.util.concurrent.Future
import org.json.JSONArray
import org.json.JSONObject

// screen: docs/screens/youtube-home.screen.md#tv-collections
internal class ChannelVisit(val state: JSONObject, val origin: String, val fromSearch: Boolean) {
    class Row(val title: String?, val items: MutableList<JSONObject>) {
        var first = 0
        var offset = 0
    }
    val ticket = state.getInt("ticket")
    val rows = mutableListOf<Row>()
    val uploads = Row(null, mutableListOf())
    private val seen = mutableSetOf<String>()
    var pending = false
    var more = false
    var playlistPending = false
    var morePlaylists = true
    var playlists = 0
    var focusRow = -1
    var column = 0
    var top = 0

    init {
        val recommended = state.optJSONArray("recommended")
        if (recommended != null && recommended.length() > 0) rows.add(Row(null, items(recommended)))
        append(state)
        if (uploads.items.isNotEmpty()) rows.add(uploads)
    }

    private fun items(array: JSONArray) = MutableList(array.length()) { array.getJSONObject(it) }

    fun append(result: JSONObject) {
        pending = false
        more = result.optBoolean("more")
        val videos = result.optJSONArray("videos") ?: return
        for (i in 0 until videos.length()) {
            val video = videos.getJSONObject(i)
            if (seen.add(video.getString("video"))) uploads.items.add(video)
        }
    }

    // spec: docs/specs/youtube-source.spec.md#channel-page
    fun playlist(result: JSONObject) {
        playlistPending = false
        morePlaylists = result.optBoolean("more")
        val videos = result.optJSONArray("videos") ?: return
        if (videos.length() == 0) return
        rows.add(Row(result.getString("title"), items(videos)))
        playlists++
    }
}

internal class ChannelPage(
    private val host: Activity, val visit: ChannelVisit, private val scale: Float, private val motion: Boolean, private val dearrow: Boolean,
    private val load: (String, Int, (Bitmap, Bitmap?) -> Unit) -> Future<*>?,
    private val request: (Int) -> Boolean,
    private val history: (String, String) -> Unit,
    private val play: (JSONObject, List<JSONObject>) -> Unit
) : Dialog(host, R.style.vision) {
    private fun dp(value: Int) = (value * context.resources.displayMetrics.density).toInt()
    private val stack = LinearLayout(context).apply {
        orientation = LinearLayout.VERTICAL
        layoutParams = RecyclerView.LayoutParams(-1, -2)
    }
    private val subscribe = layoutInflater.inflate(R.layout.collection_label, stack, false) as Button
    private var subscribed = false
    private val pool = RecyclerView.RecycledViewPool()
    private val manager = LinearLayoutManager(context)
    private val scroll = recycler(manager).apply {
        setPadding(dp(42), dp(16), dp(42), dp(28))
        clipToPadding = false
    }

    private fun recycler(layout: LinearLayoutManager) = object : RecyclerView(context) {
        init {
            layoutManager = layout
            itemAnimator = null
            isFocusable = false
            setItemViewCacheSize(0)
        }
        override fun smoothScrollBy(dx: Int, dy: Int) {
            if (motion) super.smoothScrollBy(dx, dy) else scrollBy(dx, dy)
        }
    }

    private val requests = mutableMapOf<View, Future<*>>()
    private val deferred = mutableMapOf<View, () -> Unit>()
    private val attached = object : View.OnAttachStateChangeListener {
        override fun onViewAttachedToWindow(view: View) {
            view.removeOnAttachStateChangeListener(this)
            deferred.remove(view)?.invoke()
        }
        override fun onViewDetachedFromWindow(view: View) = Unit
    }

    private fun cancelArt(target: View) {
        if (deferred.remove(target) != null) target.removeOnAttachStateChangeListener(attached)
        requests.remove(target)?.cancel(false)
    }

    private fun artwork(target: View, url: String, limit: Int, apply: (Bitmap, Bitmap?) -> Unit) {
        cancelArt(target)
        if (url.isBlank()) return
        fun start() {
            load(url, limit) { image, sample -> if (isShowing) apply(image, sample) }?.let { requests[target] = it }
        }
        if (target.isAttachedToWindow) start() else {
            deferred[target] = ::start
            target.addOnAttachStateChangeListener(attached)
        }
    }

    override fun dismiss() {
        deferred.clear()
        requests.values.forEach { it.cancel(false) }
        requests.clear()
        super.dismiss()
    }

    private fun label(value: String, size: Int) = TextView(context).apply {
        text = value
        textSize = size * scale
        useShelfTypeface()
        setTextColor(context.getColor(R.color.foreground))
        maxLines = 1
        ellipsize = android.text.TextUtils.TruncateAt.END
        setPadding(dp(6), dp(8), dp(6), dp(4))
        isAccessibilityHeading = true
    }

    fun subscription(value: Boolean) {
        subscribe.isClickable = true
        subscribed = value
        subscribe.setText(if (value) R.string.yt_unsubscribe else R.string.yt_subscribe)
    }

    fun present() {
        val state = visit.state
        val origin = visit.origin
        val name = state.getString("name")
        setTitle(name)
        val backdrop = ImageView(context).apply {
            scaleType = ImageView.ScaleType.CENTER_CROP
            alpha = 0.22f
        }
        setContentView(FrameLayout(context).apply {
            setBackgroundColor(context.getColor(R.color.background))
            addView(backdrop, -1, -1)
            addView(scroll, -1, -1)
        })
        val backdropUrl = state.opt("backdrop") as? String
        val header = state.opt("banner") as? String
        if (backdropUrl != null && (backdropUrl != header || visit.focusRow > 1)) artwork(backdrop, backdropUrl, 192) { _, sample ->
            if (isShowing) backdrop.setImageBitmap(sample)
        }
        if (header != null) {
            val banner = ImageView(context).apply {
                scaleType = ImageView.ScaleType.CENTER_CROP
                setBackgroundResource(R.drawable.artwork_waiting)
                clipToOutline = true
            }
            stack.addView(banner, LinearLayout.LayoutParams(-1, dp(136)).apply {
                setMargins(dp(6), dp(4), dp(6), dp(4))
            })
            artwork(banner, header, context.resources.displayMetrics.widthPixels.coerceAtMost(1920)) { image, sample ->
                if (isShowing) {
                    banner.setImageBitmap(image)
                    if (backdropUrl == header) backdrop.setImageBitmap(sample)
                }
            }
        }
        val identity = LinearLayout(context).apply {
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(6), dp(12), dp(6), dp(12))
        }
        stack.addView(identity)
        (state.opt("avatar") as? String)?.let { url ->
            val avatar = ImageView(context).apply {
                scaleType = ImageView.ScaleType.CENTER_CROP
                background = android.graphics.drawable.GradientDrawable().apply { shape = android.graphics.drawable.GradientDrawable.OVAL }
                clipToOutline = true
            }
            identity.addView(avatar, dp(58), dp(58))
            artwork(avatar, url, dp(58)) { image, _ -> avatar.setImageBitmap(image) }
        }
        val heading = LinearLayout(context).apply {
            orientation = LinearLayout.VERTICAL
            addView(label(name, 28))
            if (origin.isNotBlank()) addView(label(origin, 15).apply {
                maxLines = 2
                setTextColor(context.getColor(R.color.credit))
                setPadding(dp(6), 0, dp(10), dp(4))
                isAccessibilityHeading = false
            })
        }
        identity.addView(heading, LinearLayout.LayoutParams(0, -2, 1f))
        (state.opt("subscribed") as? Boolean)?.let {
            identity.addView(subscribe, -2, -2)
            subscription(it)
        }
        subscribe.setOnFocusChangeListener { view, focused ->
            view.isSelected = focused
            if (focused) {
                if (motion) scroll.smoothScrollToPosition(0) else manager.scrollToPositionWithOffset(0, 0)
            }
        }
        fun change(kind: Int) {
            if (request(kind)) subscribe.isClickable = false
        }
        subscribe.setOnClickListener {
            if (!subscribed) change(30)
            else AlertDialog.Builder(context).setTitle(host.getString(R.string.yt_confirm_unsubscribe, name))
                .setNegativeButton(R.string.cancel, null)
                .setPositiveButton(R.string.yt_unsubscribe) { _, _ -> change(31) }.show()
        }
        state.optJSONObject("featured")?.let { item ->
            val hero = LinearLayout(context).apply {
                isBaselineAligned = false
                gravity = Gravity.CENTER_VERTICAL
            }
            stack.addView(hero)
            val card = layoutInflater.inflate(R.layout.youtube_card, hero, false) as YouTubeCard
            featured = card
            hero.addView(card)
            tile(card, item, null, 0)
            hero.addView(label(item.recordingTitle(dearrow), 23).apply {
                maxLines = 3
                setPadding(dp(18), 0, dp(12), 0)
            }, LinearLayout.LayoutParams(0, -2, 1f))
        }
        scroll.adapter = Rows()
        val row = visit.focusRow
        if (row >= 0) manager.scrollToPositionWithOffset(row, visit.top)
        scroll.descendantFocusability = ViewGroup.FOCUS_BLOCK_DESCENDANTS
        show()
        scroll.post {
            if (!isShowing) return@post
            scroll.descendantFocusability = ViewGroup.FOCUS_AFTER_DESCENDANTS
            val target = when {
                row == 0 -> featured
                row > 0 -> line(row)?.strip?.findViewHolderForAdapterPosition(visit.column)?.itemView
                subscribe.parent != null -> subscribe
                else -> scroll
            }
            target?.requestFocusFromTouch()
            if (row >= 0) {
                scroll.stopScroll()
                val holder = scroll.findViewHolderForAdapterPosition(row)
                if (holder != null) scroll.scrollBy(0, holder.itemView.top - scroll.paddingTop - visit.top)
            }
            loadPlaylist()
        }
    }

    // Resolve the next card before another key repeat can move its row offscreen.
    override fun dispatchKeyEvent(event: KeyEvent): Boolean {
        if (event.action != KeyEvent.ACTION_DOWN || event.keyCode !in 19..22) return super.dispatchKeyEvent(event)
        val focus = currentFocus ?: return super.dispatchKeyEvent(event)
        val position = scroll.findContainingViewHolder(focus)?.bindingAdapterPosition ?: return true
        val current = line(position)
        val vertical = event.keyCode == KeyEvent.KEYCODE_DPAD_UP || event.keyCode == KeyEvent.KEYCODE_DPAD_DOWN
        val forward = event.keyCode == KeyEvent.KEYCODE_DPAD_DOWN || event.keyCode == KeyEvent.KEYCODE_DPAD_RIGHT
        val step = if (forward) 1 else -1
        if (current == null && (!vertical || !forward || focus === subscribe && featured != null)) {
            if (vertical && forward) featured?.requestFocus()
            else if (vertical) subscribe.requestFocus()
            return true
        }
        val target = if (vertical) position + step else position
        if (target !in 0..visit.rows.size) return true
        scroll.stopScroll()
        if (scroll.findViewHolderForAdapterPosition(target) == null) {
            scroll.scrollBy(0, step * (scroll.focusedChild?.height ?: dp(210)))
        }
        if (target == 0) {
            (featured ?: subscribe).requestFocus()
            return true
        }
        val next = line(target) ?: return true
        val strip = next.strip
        strip.stopScroll()
        val column = if (vertical) {
            val x = if (current == null) 0 else focus.left + focus.width / 2
            val nearest = strip.findChildViewUnder(x.toFloat().coerceAtMost(strip.width - 1f), 1f)
            nearest?.let(strip::getChildAdapterPosition) ?: next.horizontal.findFirstCompletelyVisibleItemPosition().coerceAtLeast(0)
        } else strip.getChildAdapterPosition(focus) + step
        if (column !in visit.rows[target - 1].items.indices) return true
        if (strip.findViewHolderForAdapterPosition(column) == null) strip.scrollBy(step * focus.width, 0)
        val card = strip.findViewHolderForAdapterPosition(column)?.itemView ?: return true
        card.requestFocus()
        strip.stopScroll()
        scroll.stopScroll()
        strip.scrollBy(minOf(0, card.left) + maxOf(0, card.right - strip.width), 0)
        val row = next.itemView
        val dy = minOf(0, row.top - scroll.paddingTop) + maxOf(0, row.bottom - scroll.height + scroll.paddingBottom)
        scroll.scrollBy(0, dy)
        return true
    }

    private var featured: YouTubeCard? = null

    private fun line(position: Int) = scroll.findViewHolderForAdapterPosition(position) as? Line

    private fun loadPlaylist() {
        val nearEnd = visit.playlists < 2 || (scroll.focusedChild?.let(scroll::getChildAdapterPosition) ?: -1) >= visit.rows.size - 1
        if (nearEnd && isShowing && visit.morePlaylists && !visit.playlistPending) visit.playlistPending = request(57)
    }

    fun refreshPlaylists(previous: Int) {
        if (visit.rows.size > previous) scroll.adapter?.notifyItemInserted(visit.rows.size)
        loadPlaylist()
    }

    fun refreshUploads(previous: Int) {
        val position = visit.rows.indexOf(visit.uploads) + 1
        line(position)?.strip?.adapter?.notifyItemRangeInserted(previous, visit.uploads.items.size - previous)
    }

    private inner class Rows : RecyclerView.Adapter<RecyclerView.ViewHolder>() {
        override fun getItemCount() = visit.rows.size + 1
        override fun getItemViewType(position: Int) = if (position == 0) 0 else 1
        override fun onCreateViewHolder(parent: ViewGroup, type: Int) =
            if (type == 0) object : RecyclerView.ViewHolder(stack) {} else Line(LinearLayout(context))
        override fun onBindViewHolder(holder: RecyclerView.ViewHolder, position: Int) {
            if (holder is Line) holder.bind(visit.rows[position - 1])
        }
        override fun onViewRecycled(holder: RecyclerView.ViewHolder) {
            if (holder is Line) holder.strip.adapter = null
        }
    }

    private inner class Line(body: LinearLayout) : RecyclerView.ViewHolder(body) {
        val heading = label("", 20)
        val horizontal = LinearLayoutManager(context, RecyclerView.HORIZONTAL, false)
        val strip = recycler(horizontal)
        init {
            body.orientation = LinearLayout.VERTICAL
            body.layoutParams = RecyclerView.LayoutParams(-1, -2)
            body.addView(heading)
            body.addView(strip, -1, -2)
            strip.setRecycledViewPool(pool)
            strip.addOnScrollListener(object : RecyclerView.OnScrollListener() {
                override fun onScrolled(view: RecyclerView, dx: Int, dy: Int) = remember()
            })
        }

        fun remember() {
            val row = (strip.adapter as? Cards)?.row ?: return
            val first = strip.getChildAt(0) ?: return
            val index = strip.getChildAdapterPosition(first)
            if (index >= 0) {
                row.first = index
                row.offset = first.left
            }
        }

        fun bind(row: ChannelVisit.Row) {
            heading.text = if (row === visit.uploads) host.getString(R.string.channel_videos) else row.title
            heading.visibility = if (heading.text.isEmpty()) View.GONE else View.VISIBLE
            strip.adapter = Cards(row)
            horizontal.scrollToPositionWithOffset(row.first, row.offset)
        }
    }

    private class Card(val button: YouTubeCard) : RecyclerView.ViewHolder(button)

    private inner class Cards(val row: ChannelVisit.Row) : RecyclerView.Adapter<Card>() {
        override fun getItemCount() = row.items.size
        override fun onCreateViewHolder(parent: ViewGroup, type: Int) =
            Card(layoutInflater.inflate(R.layout.youtube_card, parent, false) as YouTubeCard)
        override fun onBindViewHolder(holder: Card, position: Int) = tile(holder.button, row.items[position], row, position)
        override fun onViewRecycled(holder: Card) {
            cancelArt(holder.button)
            holder.button.tag = null
            holder.button.setCompoundDrawables(null, null, null, null)
        }
    }

    private fun tile(card: YouTubeCard, item: JSONObject, row: ChannelVisit.Row?, index: Int) {
        val size = if (row == null) 316 else 204
        val width = dp(size)
        val height = width * 9 / 16
        val title = item.recordingTitle(dearrow)
        card.labels = if (item.optBoolean("live")) null else item.recordingLabels()
        card.isSelected = card.hasFocus()
        card.setOnLongClickListener(null)
        card.isLongClickable = false
        card.describe(title, item.opt("duration") as? String)
        card.setTextColor(context.getColor(R.color.foreground))
        if (size == 204) card.text = title
        card.textSize = 14 * scale
        val caption = card.creditHeight + if (size == 204) (dp(46) * scale).toInt() else 0
        card.background = InsetDrawable(context.getDrawable(R.drawable.portrait_focus), 0, 0, 0, caption)
        card.setPadding(dp(6), dp(6), dp(6), dp(6))
        val placeholder = context.getDrawable(R.drawable.artwork_waiting)?.apply { setBounds(0, 0, width, height) }
        card.setCompoundDrawables(null, placeholder, null, null)
        card.tag = item
        // screen: docs/screens/youtube-home.screen.md#watch-history
        if (!item.optBoolean("live")) card.setOnLongClickListener {
            history(item.getString("id"), title)
            true
        }
        card.setOnClickListener {
            val position = if (row == null) 0 else visit.rows.indexOf(row) + 1
            val holder = scroll.findViewHolderForAdapterPosition(position) ?: return@setOnClickListener
            visit.focusRow = position
            visit.column = index
            visit.top = holder.itemView.top - scroll.paddingTop
            (holder as? Line)?.remember()
            dismiss()
            play(item, row?.items?.toList() ?: listOf(item))
        }
        card.setOnFocusChangeListener { view, focused ->
            view.isSelected = focused
            if (focused && row != null && row === visit.rows.lastOrNull()) loadPlaylist()
            if (focused && row === visit.uploads && visit.more && !visit.pending && index >= visit.uploads.items.size - 3) {
                visit.pending = request(38)
            }
        }
        card.layoutParams = card.layoutParams.apply {
            this.width = width + dp(12)
            this.height = height + dp(12) + caption
            (this as ViewGroup.MarginLayoutParams).setMargins(0, 0, 0, 0)
        }
        val url = item.opt("image") as? String ?: return cancelArt(card)
        loadCard(card, item, url, width, height)
    }

    private fun loadCard(card: Button, item: JSONObject, url: String, width: Int, height: Int) {
        artwork(card, url, width) { bitmap, _ ->
            if (card.tag !== item) return@artwork
            val image = TileArt(context.resources, bitmap, host.viewerPrimary(),
                progress = item.optInt("watchedPercent") / 100f, duration = item.opt("duration") as? String,
                live = item.optBoolean("live"), youtube = true)
            image.setBounds(0, 0, width, height)
            card.setCompoundDrawables(null, image, null, null)
        }
    }
}
