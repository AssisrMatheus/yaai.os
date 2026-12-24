package os.yaai.tv

import android.app.Activity
import android.app.AlertDialog
import android.app.Dialog
import android.graphics.Bitmap
import android.graphics.Rect
import android.graphics.drawable.InsetDrawable
import android.view.Gravity
import android.widget.Button
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import org.json.JSONArray
import org.json.JSONObject

// screen: docs/screens/youtube-home.screen.md#tv-collections
internal class ChannelPage(
    private val host: Activity, val ticket: Int, private val scale: Float, private val motion: Boolean, private val dearrow: Boolean,
    private val load: (String, (Bitmap, Bitmap?) -> Unit) -> Unit,
    private val request: (Int) -> Boolean,
    private val history: (String, String) -> Unit,
    private val play: (JSONObject, List<JSONObject>) -> Unit
) : Dialog(host, R.style.vision) {
    private fun dp(value: Int) = (value * context.resources.displayMetrics.density).toInt()
    private val stack = LinearLayout(context).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(dp(42), dp(16), dp(42), dp(36))
    }
    private val subscribe = layoutInflater.inflate(R.layout.collection_label, stack, false) as Button
    private var subscribed = false
    private var more = false
    private var pending = false
    private val uploads = LinearLayout(context)
    private val seen = mutableSetOf<String>()

    private fun artwork(url: String, apply: (Bitmap) -> Unit) {
        if (url.isNotBlank()) load(url) { image, _ -> if (isShowing) apply(image) }
    }

    private fun label(value: String, size: Int) = TextView(context).apply {
        text = value
        textSize = size * scale
        typeface = resources.getFont(R.font.allo)
        fontVariationSettings = "'wght' 720"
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

    fun present(state: JSONObject, origin: String) {
        val name = state.getString("name")
        setTitle(name)
        val backdrop = ImageView(context).apply {
            scaleType = ImageView.ScaleType.CENTER_CROP
            alpha = 0.22f
        }
        val scroll = object : ScrollView(context) {
            override fun computeScrollDeltaToGetChildRectOnScreen(rect: Rect): Int {
                val padded = Rect(rect)
                padded.top = (rect.top - dp(46)).coerceAtLeast(0)
                padded.bottom += dp(28)
                return super.computeScrollDeltaToGetChildRectOnScreen(padded)
            }
        }.apply {
            isSmoothScrollingEnabled = motion
            isVerticalScrollBarEnabled = false
            addView(stack)
        }
        setContentView(FrameLayout(context).apply {
            setBackgroundColor(context.getColor(R.color.background))
            addView(backdrop, -1, -1)
            addView(scroll, -1, -1)
        })
        val backdropUrl = state.opt("backdrop") as? String
        val header = state.opt("banner") as? String
        if (backdropUrl != null && backdropUrl != header) load(backdropUrl) { _, sample ->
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
            load(header) { image, sample ->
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
            artwork(url, avatar::setImageBitmap)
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
                if (motion) scroll.smoothScrollTo(0, 0) else scroll.scrollTo(0, 0)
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
            tile(hero, item, 316)
            hero.addView(label(item.recordingTitle(dearrow), 23).apply {
                maxLines = 3
                setPadding(dp(18), 0, dp(12), 0)
            }, LinearLayout.LayoutParams(0, -2, 1f))
        }
        val recommended = state.optJSONArray("recommended") ?: JSONArray()
        if (recommended.length() > 0) {
            val line = shelf()
            for (i in 0 until recommended.length()) tile(line, recommended.getJSONObject(i))
        }
        if (state.optJSONArray("videos")?.length() != 0) shelf(host.getString(R.string.channel_videos), uploads)
        append(state)
        show()
        if (subscribe.parent != null) subscribe.requestFocusFromTouch() else stack.requestFocus()
        loadPlaylist()
    }

    private fun shelf(title: String? = null, line: LinearLayout = LinearLayout(context)): LinearLayout {
        if (title != null) stack.addView(label(title, 20))
        stack.addView(HorizontalScrollView(context).apply {
            isSmoothScrollingEnabled = motion
            isHorizontalScrollBarEnabled = false
            addView(line)
        })
        return line
    }

    // spec: docs/specs/youtube-source.spec.md#channel-page
    private val playlistRows = mutableListOf<LinearLayout>()
    private var playlistPending = false
    private var morePlaylists = true

    private fun loadPlaylist() {
        if (isShowing && morePlaylists && !playlistPending) playlistPending = request(57)
    }

    /** Keep two shelves ahead without fetching every playlist on entry. */
    fun playlist(state: JSONObject) {
        playlistPending = false
        morePlaylists = state.optBoolean("more")
        val items = state.optJSONArray("videos") ?: return
        if (items.length() > 0) {
            val line = shelf(state.getString("title"))
            playlistRows.add(line)
            for (i in 0 until items.length()) tile(line, items.getJSONObject(i))
            if (stack.findFocus() == null) line.getChildAt(0).requestFocus()
        }
        if (playlistRows.size < 2 || playlistRows.takeLast(2).any { it.hasFocus() }) loadPlaylist()
    }

    fun retry(kind: Int) { if (kind == 38) pending = false else subscribe.isClickable = true }

    fun append(state: JSONObject) {
        pending = false
        more = state.optBoolean("more")
        val items = state.optJSONArray("videos") ?: return
        for (i in 0 until items.length()) {
            val item = items.getJSONObject(i)
            if (seen.add(item.getString("video"))) tile(uploads, item)
        }
    }

    private fun tile(line: LinearLayout, item: JSONObject, size: Int = 204) {
        val card = layoutInflater.inflate(R.layout.youtube_card, line, false) as YouTubeCard
        val width = dp(size)
        val height = width * 9 / 16
        val title = item.recordingTitle(dearrow)
        if (!item.optBoolean("live")) card.labels = item.recordingLabels()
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
            val row = (0 until line.childCount).mapNotNull { line.getChildAt(it).tag as? JSONObject }
            dismiss()
            play(item, row)
        }
        card.setOnFocusChangeListener { view, focused ->
            view.isSelected = focused
            if (focused && playlistRows.lastOrNull() === line) loadPlaylist()
            if (focused && line === uploads && more && !pending && line.indexOfChild(view) >= line.childCount - 3) {
                pending = request(38)
            }
        }
        line.addView(card, width + dp(12), height + dp(12) + caption)
        val url = item.opt("image") as? String ?: return
        val loadVisible = object : android.view.ViewTreeObserver.OnScrollChangedListener {
            override fun onScrollChanged() {
                if (!card.getLocalVisibleRect(android.graphics.Rect())) return
                card.viewTreeObserver.removeOnScrollChangedListener(this)
                loadCard(card, item, url, width, height)
            }
        }
        card.addOnLayoutChangeListener(object : android.view.View.OnLayoutChangeListener {
            override fun onLayoutChange(v: android.view.View, l: Int, t: Int, r: Int, b: Int, ol: Int, ot: Int, or: Int, ob: Int) {
                v.removeOnLayoutChangeListener(this)
                v.viewTreeObserver.addOnScrollChangedListener(loadVisible)
                loadVisible.onScrollChanged()
            }
        })
    }

    private fun loadCard(card: Button, item: JSONObject, url: String, width: Int, height: Int) {
        artwork(url) { bitmap ->
            val image = TileArt(context.resources, bitmap, host.viewerPrimary(),
                progress = item.optInt("watchedPercent") / 100f, duration = item.opt("duration") as? String,
                live = item.optBoolean("live"), youtube = true)
            image.setBounds(0, 0, width, height)
            card.setCompoundDrawables(null, image, null, null)
        }
    }
}
