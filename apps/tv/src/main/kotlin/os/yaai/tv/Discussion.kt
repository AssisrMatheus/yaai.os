package os.yaai.tv

import android.app.Activity
import android.app.Dialog
import android.content.res.ColorStateList
import android.graphics.Typeface
import android.graphics.drawable.ColorDrawable
import android.text.SpannableStringBuilder
import android.text.Spanned
import android.text.style.ForegroundColorSpan
import android.text.style.RelativeSizeSpan
import android.text.style.StyleSpan
import android.text.style.TextAppearanceSpan
import android.view.Gravity
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.PointerIcon
import android.view.View
import android.view.ViewGroup
import android.view.Window
import android.view.WindowManager
import android.widget.AbsListView
import android.widget.BaseAdapter
import android.widget.FrameLayout
import android.widget.ImageButton
import android.widget.ListView
import android.widget.TextView
import org.json.JSONObject

// screen: docs/screens/youtube-home.screen.md#tv-discussion
internal data class DiscussionEntry(val reply: Boolean, val index: Int)

/** Horizontal actions never insert extra stops between comments. */
internal fun discussionEntries(top: Int, expanded: Int, replies: Int): List<DiscussionEntry> = buildList {
    repeat(top) { index ->
        add(DiscussionEntry(false, index))
        if (index == expanded) repeat(replies) { add(DiscussionEntry(true, it)) }
    }
}

internal fun commentVoteAction(reply: Boolean, like: Boolean): Int =
    (if (like) 24 else 26) + (if (reply) 1 else 0)

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
internal fun chatAnchor(size: Int, removed: Int, selected: Int, follow: Boolean): Int =
    if (follow || size == 0) size - 1 else (selected - removed).coerceIn(0, size - 1)

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
internal fun chatSelection(size: Int, removed: Int, selected: Int, previousLast: Int): Int =
    chatAnchor(size, removed, selected, selected < 0 || selected == previousLast)

// screen: docs/screens/youtube-home.screen.md#tv-discussion
internal fun moreAfterFailure(action: Int, more: Boolean) = action in 24..27 && more

/** Where a remote key goes while live chat owns focus. Chat never lets focus search escape to the page. */
internal enum class ChatRoute { NATIVE, MESSAGES, TRANSPORT, STAY }

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
internal fun chatRoute(key: Int, onPlacement: Boolean, hasMessages: Boolean): ChatRoute = when {
    key == KeyEvent.KEYCODE_MENU -> ChatRoute.TRANSPORT
    !onPlacement -> ChatRoute.NATIVE
    key == KeyEvent.KEYCODE_DPAD_LEFT -> ChatRoute.TRANSPORT
    key == KeyEvent.KEYCODE_DPAD_DOWN -> if (hasMessages) ChatRoute.MESSAGES else ChatRoute.STAY
    key == KeyEvent.KEYCODE_DPAD_UP || key == KeyEvent.KEYCODE_DPAD_RIGHT -> ChatRoute.STAY
    else -> ChatRoute.NATIVE
}

/** Hosts live chat in the playback layer. It consumes clicks so the picture keeps its pause action. */
private class ChatFrame(context: android.content.Context, private val wake: () -> Unit) : FrameLayout(context) {
    init {
        isClickable = true
    }

    override fun dispatchTouchEvent(event: MotionEvent): Boolean {
        wake()
        return super.dispatchTouchEvent(event)
    }

    override fun dispatchGenericMotionEvent(event: MotionEvent): Boolean {
        if (event.actionMasked == MotionEvent.ACTION_HOVER_MOVE || event.actionMasked == MotionEvent.ACTION_SCROLL) wake()
        return super.dispatchGenericMotionEvent(event)
    }
}

// screen: docs/screens/youtube-home.screen.md#tv-discussion
// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
internal class Discussion(
    private val host: Activity,
    private val loadBadges: (String, (JSONObject) -> Unit) -> Unit = { _, done -> done(JSONObject()) },
    private val send: (Int, Int, Long, String) -> Unit
) {
    private class Page {
        val rows = mutableListOf<JSONObject>()
        var more = false
    }

    private var top = Page()
    private var replies = Page()
    private var expanded = -1
    private var voteFocus: DiscussionEntry? = null
    private var sheet: Dialog? = null
    val visible get() = sheet?.isShowing == true
    private var frame: ChatFrame? = null
    private var placement: ImageButton? = null
    private var wake: () -> Unit = {}
    private var release: () -> Unit = {}
    private var heading: View? = null
    private var headingEnd = 0

    /** Live chat shares the playback layer and stays open beside the transport. */
    val chatOpen get() = frame != null
    val chatFocused get() = frame?.hasFocus() == true
    private val opened get() = sheet != null || frame != null
    private var picture: View? = null
    private var originalWidth = 0
    private var panelWidth = 0
    private var video = ""
    private var ticket = 0L
    private var pending: Pair<Int, Int>? = null
    private var overlay = false
    private var live = false
    private var readingPosition = -1
    private var animateChat = false
    private var textScale = 1f
    private val authors = intArrayOf(R.color.sky, R.color.lilac, R.color.rose, R.color.amber, R.color.sea_glass)
    private var emotes: ChatEmotes? = null
    private var twitch: TwitchChat? = null
    private var rows = emptyList<DiscussionEntry>()
    private lateinit var list: ListView
    private lateinit var status: TextView
    private val poll = Runnable { if (live && opened) request(37, 1) }

    fun close() {
        ticket++
        twitch?.close()
        twitch = null
        if (::list.isInitialized) {
            list.removeCallbacks(poll)
            list.setOnScrollListener(null)
            list.adapter = null
        }
        emotes?.close()
        emotes = null
        fit(false)
        frame?.let { chat -> (chat.parent as? ViewGroup)?.removeView(chat) }
        frame = null
        release()
        release = {}
        placement = null
        wake = {}
        indentHeading(false)
        heading = null
        picture = null
        sheet?.dismiss()
        sheet = null
        video = ""
        pending = null
        top = Page()
        replies = Page()
        expanded = -1
        voteFocus = null
        rows = emptyList()
    }

    /** Resize the actual media viewport, including captions. The decoder stays attached. */
    private fun fit(beside: Boolean) {
        val layer = picture ?: return
        val params = layer.layoutParams
        val width = if (beside) (host.resources.displayMetrics.widthPixels - panelWidth) else originalWidth
        if (params.width != width) {
            params.width = width
            layer.layoutParams = params
        }
    }

    /** Keep the playback title clear of an overlaid chat panel. */
    private fun indentHeading(indent: Boolean) {
        val title = heading ?: return
        val end = headingEnd + if (indent) panelWidth else 0
        if (title.paddingEnd != end) title.setPaddingRelative(title.paddingStart, title.paddingTop, end, title.paddingBottom)
    }

    /**
     * Overlaid chat sits inside the playback layer, above the picture and below the transport strip.
     * Side by side it follows the narrowed layer. Moving between the two keeps focus on placement.
     */
    private fun mount(over: Boolean) {
        val chat = frame ?: return
        val layer = picture as? ViewGroup ?: return
        val refocus = placement?.hasFocus() == true
        (chat.parent as? ViewGroup)?.removeView(chat)
        val bounds = FrameLayout.LayoutParams(panelWidth, ViewGroup.LayoutParams.MATCH_PARENT, Gravity.END)
        if (over) layer.addView(chat, layer.indexOfChild(layer.findViewById(R.id.strip)).coerceAtLeast(0), bounds)
        else (layer.parent as? ViewGroup)?.addView(chat, bounds)
        indentHeading(over)
        fit(!over)
        if (refocus) placement?.requestFocus()
    }

    /** Give remote focus to the reader, or to placement until a message arrives. */
    fun focusChat() {
        if (frame == null) return
        if (rows.isNotEmpty()) list.requestFocus() else placement?.requestFocus()
    }

    /** Route a remote key that reached chat. Native routes go back to the window for the focused view. */
    fun chatKey(event: KeyEvent): ChatRoute {
        if (frame == null) return ChatRoute.STAY
        if (event.action == KeyEvent.ACTION_DOWN) wake()
        val route = chatRoute(event.keyCode, placement?.hasFocus() == true, rows.isNotEmpty())
        if (route == ChatRoute.MESSAGES && event.action == KeyEvent.ACTION_DOWN) list.requestFocus()
        return route
    }

    fun open(id: String, layer: View? = null, chat: Boolean = false, glass: Boolean = true,
             scale: Float = 1f, motion: Boolean = true, dismissed: () -> Unit = {}) {
        present(id, layer, chat, glass, scale, motion, null, dismissed)
    }

    // spec: docs/specs/twitch-chat.spec.md#reader
    fun openTwitch(login: String, broadcasterId: String, layer: View? = null, glass: Boolean = true,
                   scale: Float = 1f, motion: Boolean = true, dismissed: () -> Unit = {}) {
        present("twitch:$login", layer, true, glass, scale, motion, TwitchChat(login, broadcasterId), dismissed)
    }

    private fun present(id: String, layer: View?, chat: Boolean, glass: Boolean, scale: Float,
                        motion: Boolean, room: TwitchChat?, dismissed: () -> Unit) {
        close()
        twitch = room
        video = id
        live = chat
        overlay = false
        animateChat = motion
        textScale = scale
        readingPosition = -1
        picture = layer
        originalWidth = layer?.layoutParams?.width ?: 0
        panelWidth = (host.resources.displayMetrics.widthPixels * 0.36f * scale.coerceIn(0.9f, 1.1f)).toInt()
        val panel = host.layoutInflater.inflate(R.layout.discussion, null)
        val placement = panel.findViewById<ImageButton>(R.id.chatPlacement)
        this.placement = placement
        val tip = panel.findViewById<TextView>(R.id.chatTip)
        val hideTip = Runnable { tip.visibility = View.INVISIBLE }
        val showTip = Runnable {
            if (placement.isShown && placement.hasWindowFocus() && (placement.hasFocus() || placement.isHovered)) {
                tip.text = placement.contentDescription
                tip.visibility = View.VISIBLE
                tip.postDelayed(hideTip, 2000)
            }
        }
        fun hint(show: Boolean) {
            tip.removeCallbacks(showTip)
            tip.removeCallbacks(hideTip)
            hideTip.run()
            if (show) tip.postDelayed(showTip, 700)
        }
        panel.findViewById<TextView>(R.id.discussionTitle).setText(if (live) R.string.chat else R.string.comments)
        status = panel.findViewById(R.id.discussionStatus)
        list = panel.findViewById(R.id.discussionList)
        val adapter = Messages()
        list.adapter = adapter
        // spec: docs/specs/twitch-chat.spec.md#badges
        if (room != null) {
            val images = readerImages(adapter, room.broadcasterId)
            emotes = images
            loadBadges(room.broadcasterId, images::acceptBadges)
        }
        if (layer != null) {
            if (!live) {
                val header = placement.parent as ViewGroup
                header.removeView(placement)
                header.addView(placement)
                (tip.layoutParams as android.widget.FrameLayout.LayoutParams).gravity = Gravity.END
            }
            placement.visibility = View.VISIBLE
            if (!glass) tip.setBackgroundResource(R.drawable.player_label_solid)
            placement.setOnFocusChangeListener { view, focused ->
                view.isSelected = focused
                hint(focused)
            }
            placement.setOnHoverListener { _, event ->
                when (event.actionMasked) {
                    MotionEvent.ACTION_HOVER_ENTER -> hint(true)
                    MotionEvent.ACTION_HOVER_EXIT -> hint(false)
                }
                false
            }
            list.setOnFocusChangeListener { view, focused ->
                if (view === list && !list.isInTouchMode) {
                    if (!focused) readingPosition = list.selectedItemPosition
                    else if (readingPosition in rows.indices) list.setSelection(readingPosition)
                }
            }
        }
        if (live) {
            list.isStackFromBottom = true
            list.setOnKeyListener { _, key, event ->
                if (layer == null || key != KeyEvent.KEYCODE_DPAD_LEFT && key != KeyEvent.KEYCODE_DPAD_RIGHT) false
                else {
                    if (event.action == KeyEvent.ACTION_DOWN) placement.requestFocus()
                    true
                }
            }
        } else {
            // Keep remote focus on the message. Right explicitly selects its touchable vote.
            list.descendantFocusability = ViewGroup.FOCUS_BLOCK_DESCENDANTS
            list.setOnKeyListener { _, key, event ->
                if (key == KeyEvent.KEYCODE_DPAD_CENTER || key == KeyEvent.KEYCODE_ENTER ||
                    key == KeyEvent.KEYCODE_NUMPAD_ENTER || key == KeyEvent.KEYCODE_BUTTON_A) {
                    if (event.action == KeyEvent.ACTION_DOWN && event.repeatCount == 0) {
                        rows.getOrNull(list.selectedItemPosition)?.let { entry ->
                            if (entry == voteFocus) vote(entry) else activate(entry)
                        }
                    }
                    return@setOnKeyListener true
                }
                if (event.action != KeyEvent.ACTION_DOWN) return@setOnKeyListener false
                when (key) {
                    KeyEvent.KEYCODE_DPAD_RIGHT -> {
                        val entry = rows.getOrNull(list.selectedItemPosition) ?: return@setOnKeyListener false
                        if (message(entry).isNull("vote")) return@setOnKeyListener false
                        focusVote(entry)
                        true
                    }
                    KeyEvent.KEYCODE_DPAD_LEFT -> {
                        val focused = voteFocus != null
                        focusVote(null)
                        focused
                    }
                    KeyEvent.KEYCODE_DPAD_UP, KeyEvent.KEYCODE_DPAD_DOWN -> {
                        focusVote(null)
                        key == KeyEvent.KEYCODE_DPAD_UP && list.selectedItemPosition == 0 &&
                            !list.canScrollVertically(-1) && placement.isShown && placement.requestFocus()
                    }
                    else -> false
                }
            }
            list.setOnScrollListener(object : AbsListView.OnScrollListener {
                override fun onScrollStateChanged(view: AbsListView, state: Int) = Unit
                override fun onScroll(view: AbsListView, start: Int, count: Int, total: Int) {
                    if (view === list && count > 0 && pending == null && opened) {
                        prefetch(start, start + count)
                    }
                }
            })
        }
        val header = placement.parent as View
        val params = header.layoutParams as ViewGroup.MarginLayoutParams
        val gap = params.bottomMargin
        fun headerVisible(visible: Boolean) {
            // Collapse the footprint without transferring remote focus to the first message.
            params.height = if (visible) ViewGroup.LayoutParams.WRAP_CONTENT else 0
            params.bottomMargin = if (visible) gap else 0
            header.layoutParams = params
            if (!visible) hint(false)
        }
        val idle = Runnable { headerVisible(false) }
        fun activity() {
            if (!chat) return
            if (params.height == 0) headerVisible(true)
            panel.removeCallbacks(idle)
            panel.postDelayed(idle, host.resources.getInteger(R.integer.chat_header_idle).toLong())
        }
        fun place() {
            val over = overlay
            panel.setBackgroundColor(if (over && glass) host.getColor(R.color.track_shadow)
                else host.getColor(R.color.background))
            placement.contentDescription = host.getString(if (over) R.string.chat_side else R.string.chat_overlay)
            placement.setImageResource(if (over) R.drawable.chat_beside else R.drawable.chat_overlay)
            if (frame != null) mount(over) else fit(!over)
        }
        placement.setOnClickListener { hint(false); overlay = !overlay; place() }
        val stage = layer as? ViewGroup
        if (live && stage != null) {
            // Live chat stays in the playback window so the transport keeps working beside it.
            heading = stage.findViewById(R.id.videoHeading)
            headingEnd = heading?.paddingEnd ?: 0
            frame = ChatFrame(host) { activity() }.also { it.addView(panel) }
            wake = { activity() }
            release = { panel.removeCallbacks(idle); hint(false) }
            place()
            activity()
            placement.requestFocusFromTouch()
            request(37, 0)
            return
        }
        val dialog = object : Dialog(host, R.style.Sheet) {
            override fun dispatchKeyEvent(event: KeyEvent): Boolean {
                if (event.action == KeyEvent.ACTION_DOWN) activity()
                return super.dispatchKeyEvent(event)
            }

            override fun dispatchTouchEvent(event: MotionEvent): Boolean {
                if (event.actionMasked == MotionEvent.ACTION_DOWN) focusVote(null)
                activity()
                return super.dispatchTouchEvent(event)
            }

            override fun dispatchGenericMotionEvent(event: MotionEvent): Boolean {
                if (event.actionMasked == MotionEvent.ACTION_HOVER_MOVE || event.actionMasked == MotionEvent.ACTION_SCROLL) activity()
                return super.dispatchGenericMotionEvent(event)
            }
        }
        sheet = dialog
        dialog.requestWindowFeature(Window.FEATURE_NO_TITLE)
        dialog.setContentView(panel)
        dialog.setCanceledOnTouchOutside(true)
        dialog.setOnCancelListener { if (sheet === dialog) close() }
        dialog.setOnDismissListener {
            panel.removeCallbacks(idle)
            hint(false)
            if (sheet == null) dismissed()
        }
        dialog.setOnKeyListener { _, key, event ->
            if (key != KeyEvent.KEYCODE_BACK) false else {
                if (event.action == KeyEvent.ACTION_UP) {
                    if (expanded >= 0) {
                        list.requestFocusFromTouch()
                        collapse()
                    } else close()
                }
                true
            }
        }
        dialog.window?.apply {
            setBackgroundDrawable(ColorDrawable(android.graphics.Color.TRANSPARENT))
            clearFlags(WindowManager.LayoutParams.FLAG_DIM_BEHIND)
            setGravity(Gravity.END)
            setLayout(panelWidth, ViewGroup.LayoutParams.MATCH_PARENT)
            setWindowAnimations(0)
        }
        place()
        dialog.show()
        activity()
        if (live) list.requestFocusFromTouch()
        request(if (live) 37 else 20, 0)
    }

    private fun show(message: Int?) {
        status.visibility = if (message == null) View.GONE else View.VISIBLE
        if (message != null) status.setText(message)
    }

    private fun request(action: Int, index: Int) {
        pending = action to index
        if (action != 37 || index == 0) show(R.string.comments_loading)
        val room = twitch
        if (room == null) {
            send(action, index, ++ticket, video)
            return
        }
        val batch = room.page()
        if (batch.optBoolean("error")) {
            room.close()
            twitch = null
        } else if (index == 1 && batch.optJSONArray("rows")?.length() == 0) {
            pending = null
            list.postDelayed(poll, batch.getLong("delay"))
            return
        }
        receive(++ticket, action, batch)
    }

    private fun prefetch(start: Int, end: Int) {
        for (position in start until minOf(end, rows.size)) {
            val entry = rows[position]
            val page = if (entry.reply) replies else top
            if (page.more && entry.index >= page.rows.size - 3) {
                request(if (entry.reply) 23 else 21, 0)
                return
            }
        }
    }

    private fun message(entry: DiscussionEntry) = (if (entry.reply) replies else top).rows[entry.index]

    private fun focusVote(entry: DiscussionEntry?) {
        if (voteFocus == entry) return
        voteFocus = entry
        val button = list.selectedView?.findViewById<ImageButton>(R.id.comment_vote) ?: return
        val selected = rows.getOrNull(list.selectedItemPosition) ?: return
        styleVote(button, selected)
        if (entry != null) button.requestRectangleOnScreen(android.graphics.Rect(0, 0, button.width, button.height))
    }

    private fun styleVote(button: ImageButton, entry: DiscussionEntry) {
        val like = message(entry).opt("vote") as? Boolean
        button.visibility = if (like == null) View.GONE else View.VISIBLE
        if (like == null) return
        button.isActivated = voteFocus == entry
        val tint = when {
            button.isActivated -> host.getColor(R.color.on_selected)
            like -> host.getColor(R.color.credit)
            else -> host.viewerPrimary()
        }
        button.imageTintList = android.content.res.ColorStateList.valueOf(tint)
        button.contentDescription = host.getString(if (like) R.string.yt_like else R.string.yt_unlike)
        button.tooltipText = button.contentDescription
        button.setOnClickListener { vote(entry) }
    }

    private fun vote(entry: DiscussionEntry) {
        if (pending != null || entry !in rows) return
        val like = message(entry).opt("vote") as? Boolean ?: return
        request(commentVoteAction(entry.reply, like), entry.index)
    }

    private fun activate(entry: DiscussionEntry) {
        if (entry.reply) return
        if (expanded == entry.index) {
            collapse()
            return
        }
        if (pending == null && message(entry).optBoolean("replies")) {
            expanded = entry.index
            replies = Page()
            request(22, entry.index)
            project(entry)
        }
    }

    private fun collapse() {
        val parent = DiscussionEntry(false, expanded)
        expanded = -1
        voteFocus = null
        replies = Page()
        if (pending?.first in listOf(22, 23, 25, 27)) {
            ticket++
            pending = null
            show(null)
        }
        project(parent)
    }

    fun receive(id: Long, action: Int, result: JSONObject) {
        if (ticket != id || video.isEmpty()) return
        val (operation, index) = pending ?: return
        if (operation != action) return
        pending = null
        val thread = action in listOf(22, 23, 25, 27)
        val page = if (thread) replies else top
        if (result.optBoolean("error")) {
            page.more = moreAfterFailure(action, page.more)
            show(if (live) R.string.chat_failed else R.string.comments_failed)
            return
        }
        show(null)
        if (result.has("liked")) {
            voteFocus = null
            page.rows.getOrNull(index)?.remove("vote")
            project()
            return
        }
        val incoming = result.optJSONArray("rows")
        val offset = page.rows.size
        val touch = live && list.isInTouchMode && rows.isNotEmpty()
        val follow = touch && list.lastVisiblePosition == rows.lastIndex
        val anchor = when {
            touch -> list.firstVisiblePosition
            list.hasFocus() -> list.selectedItemPosition
            else -> readingPosition
        }
        val topOffset = if (touch) list.getChildAt(0)?.top ?: 0 else 0
        if (incoming != null) for (i in 0 until incoming.length()) {
            val row = incoming.getJSONObject(i)
            if (!live || page.rows.none { it.optString("id") == row.optString("id") }) page.rows.add(row)
        }
        page.more = result.optBoolean("more") && (live || page.rows.size > offset)
        if (emotes == null && (live || page.rows.any { it.has("runs") })) {
            emotes = readerImages(list.adapter as Messages, youtubeChannel = result.optString("channel"))
        }
        if (live) {
            val arrivals = page.rows.size - offset
            val trim = (page.rows.size - 100).coerceAtLeast(0)
            if (trim > 0) page.rows.subList(0, trim).clear()
            if (page.more) list.postDelayed(poll, result.optLong("delay", 5000).coerceIn(1000, Int.MAX_VALUE.toLong()))
            else show(R.string.chat_disabled)
            if (page.rows.isEmpty() && page.more) show(R.string.chat_wait)
            val target = if (touch) chatAnchor(page.rows.size, trim, anchor, follow)
                else chatSelection(page.rows.size, trim, anchor, rows.lastIndex)
            if (arrivals == 0) return
            readingPosition = target
            val latest = if (touch) follow else target == page.rows.lastIndex
            list.transcriptMode = if (latest) AbsListView.TRANSCRIPT_MODE_ALWAYS_SCROLL else AbsListView.TRANSCRIPT_MODE_DISABLED
            project(DiscussionEntry(false, target))
            if (offset == 0 && sheet != null && !list.isInTouchMode) list.requestFocus()
            if (touch && !follow) list.setSelectionFromTop(target, topOffset)
            if (latest && offset > 0 && animateChat && arrivals in 1..2) animateArrival(list, arrivals)
        } else {
            if (page.rows.isEmpty()) show(if (result.optBoolean("disabled")) R.string.comments_disabled
                else R.string.comments_empty)
            project()
            if (action == 20 && rows.isNotEmpty()) list.requestFocusFromTouch()
            if (action == 22 && rows.getOrNull(list.selectedItemPosition) == DiscussionEntry(false, expanded)) {
                list.setSelectionFromTop(list.selectedItemPosition, list.paddingTop)
            }
        }
    }

    private fun animateArrival(view: ListView, count: Int) {
        view.viewTreeObserver.addOnPreDrawListener(object : android.view.ViewTreeObserver.OnPreDrawListener {
            override fun onPreDraw(): Boolean {
                view.viewTreeObserver.removeOnPreDrawListener(this)
                if (view !== list || !opened || view.lastVisiblePosition != rows.lastIndex) return true
                val first = view.getChildAt(view.childCount - count) ?: return true
                view.animate().cancel()
                view.translationY = (view.height - first.top).coerceIn(0, view.height / 5).toFloat()
                view.animate().translationY(0f).setInterpolator(browseEase)
                    .setDuration(view.resources.getInteger(R.integer.chat_arrival).toLong()).start()
                return true
            }
        })
    }

    private fun project(anchor: DiscussionEntry? = rows.getOrNull(list.selectedItemPosition)) {
        rows = discussionEntries(top.rows.size, expanded, replies.rows.size)
        (list.adapter as Messages).notifyDataSetChanged()
        if (anchor != null) {
            val position = rows.indexOf(anchor)
            if (position >= 0 && position != list.selectedItemPosition) list.setSelection(position)
        }
    }

    private fun readerImages(adapter: Messages, broadcasterId: String? = null, youtubeChannel: String? = null) =
        ChatEmotes(betterTtv = live, broadcasterId = broadcasterId,
            youtubeChannel = youtubeChannel, motion = live && animateChat && android.animation.ValueAnimator.areAnimatorsEnabled()) {
            if (live) list.transcriptMode = AbsListView.TRANSCRIPT_MODE_DISABLED
            adapter.notifyDataSetChanged()
        }

    private inner class Messages : BaseAdapter() {
        override fun getCount() = rows.size
        override fun getItem(position: Int) = rows[position]
        override fun getItemId(position: Int) = position.toLong()

        override fun getView(position: Int, recycled: View?, parent: ViewGroup): View {
            val view = recycled ?: host.layoutInflater.inflate(
                if (live) R.layout.choice else R.layout.comment_row, parent, false)
            val entry = rows[position]
            val row = message(entry)
            val toggle = !entry.reply && row.optBoolean("replies")
            val label = if (live) view as TextView else view.findViewById<TextView>(R.id.comment_text)
            val spacing = label.resources.getDimensionPixelSize(R.dimen.chat_spacing)
            label.setTextSize(android.util.TypedValue.COMPLEX_UNIT_PX, label.resources.getDimension(R.dimen.chat_text) * textScale)
            if (live) {
                label.minHeight = 0
                label.minimumHeight = 0
                label.setPadding(label.paddingLeft, spacing, label.paddingRight, spacing)
            } else {
                view.findViewById<View>(R.id.thread_line).visibility = if (entry.reply) View.VISIBLE else View.GONE
                styleVote(view.findViewById(R.id.comment_vote), entry)
                view.setOnClickListener(if (toggle) View.OnClickListener { activate(entry) } else null)
                view.isClickable = toggle
                view.pointerIcon = PointerIcon.getSystemIcon(host, if (toggle) PointerIcon.TYPE_HAND else PointerIcon.TYPE_ARROW)
            }
            val title = (row.opt("author") as? String).orEmpty()
            val value = SpannableStringBuilder()
            fun appendRuns(key: String, size: Float) {
                val runs = row.optJSONArray(key) ?: return
                for (index in 0 until runs.length()) {
                    val run = runs.getJSONObject(index)
                    val from = value.length
                    value.append(run.getString("text"))
                    (run.opt("image") as? String)?.let { url ->
                        emotes?.native(value, from, value.length, url, label.resources,
                            (label.textSize * size).toInt(), liveEmoji = live && key == "runs")
                    }
                    if (key == "badges") value.append(" ")
                }
            }
            if (live) {
                row.optJSONArray("twitchBadges")?.let {
                    emotes?.appendBadges(value, it, label.resources, (label.textSize * 1.15f).toInt())
                }
                appendRuns("badges", 1.4f)
            }
            if (title.isNotEmpty()) {
                val authorStart = value.length
                value.append(title)
                val color = host.getColor(authors[Math.floorMod(title.hashCode(), authors.size)])
                if (live) {
                    val colors = ColorStateList(arrayOf(intArrayOf(android.R.attr.state_selected), intArrayOf()),
                        intArrayOf(host.getColor(R.color.on_selected), color))
                    value.setSpan(TextAppearanceSpan(null, Typeface.BOLD, -1, colors, null),
                        authorStart, value.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                } else {
                    value.setSpan(StyleSpan(Typeface.BOLD), authorStart, value.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                    value.setSpan(ForegroundColorSpan(color), authorStart, value.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                }
            }
            if (!live) (row.opt("published") as? String)?.takeIf { it.isNotBlank() }?.let { published ->
                val from = value.length
                if (from > 0) value.append(host.getString(R.string.metadata_separator))
                value.append(published)
                value.setSpan(RelativeSizeSpan(0.9f), from, value.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                value.setSpan(ForegroundColorSpan(host.getColor(R.color.credit)), from, value.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
            }
            if (value.isNotEmpty()) value.append(if (live) "  " else "\n")
            val start = value.length
            if (live || row.has("runs")) appendRuns("runs", 1.75f) else value.append(row.getString("body"))
            if (live) emotes?.style(value, start, label.resources, label.textSize.toInt())
            if (toggle) {
                value.append("\n")
                val from = value.length
                value.append(host.getString(if (expanded == entry.index) R.string.collapse_replies else R.string.replies))
                value.setSpan(StyleSpan(Typeface.BOLD), from, value.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                value.setSpan(ForegroundColorSpan(host.getColor(R.color.sky)), from, value.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
            }
            label.text = value
            if (live) emotes?.bind(label)
            return view
        }
    }
}
