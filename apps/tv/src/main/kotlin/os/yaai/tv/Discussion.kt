package os.yaai.tv

import android.app.Activity
import android.app.Dialog
import android.content.res.ColorStateList
import android.graphics.Typeface
import android.graphics.drawable.ColorDrawable
import android.text.SpannableStringBuilder
import android.text.Spanned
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
import android.widget.ImageButton
import android.widget.ListView
import android.widget.TextView
import org.json.JSONObject

// screen: docs/screens/youtube-home.screen.md#tv-discussion
internal data class DiscussionEntry(val reply: Boolean, val index: Int, val vote: Boolean = false)

/** Keep both provider indexes intact even when inserting actions and expanding a thread. */
internal fun discussionEntries(top: Int, expanded: Int, replies: Int,
                               canVote: (Boolean, Int) -> Boolean): List<DiscussionEntry> = buildList {
    fun appendRow(reply: Boolean, index: Int) {
        add(DiscussionEntry(reply, index))
        if (canVote(reply, index)) add(DiscussionEntry(reply, index, true))
    }
    repeat(top) { index ->
        appendRow(false, index)
        if (index == expanded) repeat(replies) { appendRow(true, it) }
    }
}

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
internal fun chatAnchor(size: Int, removed: Int, selected: Int, follow: Boolean): Int =
    if (follow || size == 0) size - 1 else (selected - removed).coerceIn(0, size - 1)

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
internal fun chatSelection(size: Int, removed: Int, selected: Int, previousLast: Int): Int =
    chatAnchor(size, removed, selected, selected < 0 || selected == previousLast)

// screen: docs/screens/youtube-home.screen.md#tv-discussion
internal fun moreAfterFailure(action: Int, more: Boolean) = action in 24..27 && more

// screen: docs/screens/youtube-home.screen.md#tv-discussion
// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
internal class Discussion(
    private val host: Activity,
    private val send: (Int, Int, Long, String) -> Unit
) {
    private class Page {
        val rows = mutableListOf<JSONObject>()
        var more = false
    }

    private var top = Page()
    private var replies = Page()
    private var expanded = -1
    private var sheet: Dialog? = null
    val visible get() = sheet?.isShowing == true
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
    private var rows = emptyList<DiscussionEntry>()
    private lateinit var list: ListView
    private lateinit var status: TextView
    private val poll = Runnable { if (live && sheet != null) request(37, 1) }

    fun close() {
        ticket++
        if (::list.isInitialized) {
            list.removeCallbacks(poll)
            list.setOnScrollListener(null)
            list.adapter = null
        }
        emotes?.close()
        emotes = null
        fit(false)
        picture = null
        sheet?.dismiss()
        sheet = null
        video = ""
        pending = null
        top = Page()
        replies = Page()
        expanded = -1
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

    fun open(id: String, layer: View? = null, chat: Boolean = false, glass: Boolean = true,
             scale: Float = 1f, motion: Boolean = true, dismissed: () -> Unit = {}) {
        close()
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
        if (live) {
            list.isStackFromBottom = true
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
            list.setOnKeyListener { _, key, event ->
                if (key != KeyEvent.KEYCODE_DPAD_LEFT && key != KeyEvent.KEYCODE_DPAD_RIGHT) false
                else {
                    if (event.action == KeyEvent.ACTION_DOWN) placement.requestFocus()
                    true
                }
            }
        } else {
            list.setOnItemClickListener { _, _, index, _ -> rows.getOrNull(index)?.let(::activate) }
            list.setOnScrollListener(object : AbsListView.OnScrollListener {
                override fun onScrollStateChanged(view: AbsListView, state: Int) = Unit
                override fun onScroll(view: AbsListView, start: Int, count: Int, total: Int) {
                    if (view === list && count > 0 && pending == null && sheet != null) {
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
        val dialog = object : Dialog(host, R.style.Sheet) {
            override fun dispatchKeyEvent(event: KeyEvent): Boolean {
                if (event.action == KeyEvent.ACTION_DOWN) activity()
                return super.dispatchKeyEvent(event)
            }

            override fun dispatchTouchEvent(event: MotionEvent): Boolean {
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
                    if (expanded >= 0) collapse() else close()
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
        fun place() {
            val over = live && overlay
            panel.setBackgroundColor(if (over && glass) host.getColor(R.color.track_shadow)
                else host.getColor(R.color.background))
            placement.contentDescription = host.getString(if (over) R.string.chat_side else R.string.chat_overlay)
            placement.setImageResource(if (over) R.drawable.chat_beside else R.drawable.chat_overlay)
            fit(!over)
        }
        placement.setOnClickListener { hint(false); overlay = !overlay; place() }
        place()
        dialog.show()
        activity()
        if (live) placement.requestFocusFromTouch()
        request(if (live) 37 else 20, 0)
    }

    private fun show(message: Int?) {
        status.visibility = if (message == null) View.GONE else View.VISIBLE
        if (message != null) status.setText(message)
    }

    private fun request(action: Int, index: Int) {
        pending = action to index
        if (action != 37 || index == 0) show(R.string.comments_loading)
        send(action, index, ++ticket, video)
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

    private fun activate(entry: DiscussionEntry) {
        val page = if (entry.reply) replies else top
        val row = page.rows[entry.index]
        if (!entry.vote && !entry.reply && expanded == entry.index) {
            collapse()
            return
        }
        if (pending != null) return
        if (entry.vote) {
            val like = row.opt("vote") as? Boolean ?: return
            request((if (like) 24 else 26) + (if (entry.reply) 1 else 0), entry.index)
        } else if (row.optBoolean("replies")) {
            expanded = entry.index
            replies = Page()
            request(22, entry.index)
            project(entry)
        }
    }

    private fun collapse() {
        val parent = DiscussionEntry(false, expanded)
        expanded = -1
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
        if (live) {
            val arrivals = page.rows.size - offset
            val trim = (page.rows.size - 100).coerceAtLeast(0)
            if (trim > 0) page.rows.subList(0, trim).clear()
            if (page.more) list.postDelayed(poll, result.optLong("delay", 5000).coerceIn(1000, Int.MAX_VALUE.toLong()))
            else show(R.string.chat_disabled)
            if (page.rows.isEmpty() && page.more) show(R.string.chat_wait)
            if (emotes == null && page.rows.isNotEmpty()) {
                val adapter = list.adapter as Messages
                emotes = ChatEmotes {
                    list.transcriptMode = AbsListView.TRANSCRIPT_MODE_DISABLED
                    adapter.notifyDataSetChanged()
                }
            }
            val target = if (touch) chatAnchor(page.rows.size, trim, anchor, follow)
                else chatSelection(page.rows.size, trim, anchor, rows.lastIndex)
            if (arrivals == 0) return
            readingPosition = target
            val latest = if (touch) follow else target == page.rows.lastIndex
            list.transcriptMode = if (latest) AbsListView.TRANSCRIPT_MODE_ALWAYS_SCROLL else AbsListView.TRANSCRIPT_MODE_DISABLED
            project(DiscussionEntry(false, target))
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
                if (view !== list || sheet == null || view.lastVisiblePosition != rows.lastIndex) return true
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
        rows = discussionEntries(top.rows.size, expanded, replies.rows.size) { reply, index ->
            !(if (reply) replies else top).rows[index].isNull("vote")
        }
        (list.adapter as Messages).notifyDataSetChanged()
        if (anchor != null) {
            val position = rows.indexOf(anchor).takeIf { it >= 0 }
                ?: rows.indexOf(anchor.copy(vote = false))
            if (position >= 0 && position != list.selectedItemPosition) list.setSelection(position)
        }
    }

    private inner class Messages : BaseAdapter() {
        override fun getCount() = rows.size
        override fun getItem(position: Int) = rows[position]
        override fun getItemId(position: Int) = position.toLong()

        override fun getView(position: Int, recycled: View?, parent: ViewGroup): View {
            val label = recycled as? TextView
                ?: host.layoutInflater.inflate(R.layout.choice, parent, false) as TextView
            val entry = rows[position]
            val row = (if (entry.reply) replies else top).rows[entry.index]
            val indent = label.paddingRight * (if (entry.reply) 2 else 1)
            if (live) {
                val spacing = label.resources.getDimensionPixelSize(R.dimen.chat_spacing)
                label.setTextSize(android.util.TypedValue.COMPLEX_UNIT_PX, label.resources.getDimension(R.dimen.chat_text) * textScale)
                label.minHeight = 0
                label.minimumHeight = 0
                label.setPadding(indent, spacing, label.paddingRight, spacing)
            } else label.setPadding(indent, label.paddingTop, label.paddingRight, label.paddingBottom)
            val toggle = !entry.reply && row.optBoolean("replies")
            label.pointerIcon = PointerIcon.getSystemIcon(host, if (entry.vote || toggle) PointerIcon.TYPE_HAND else PointerIcon.TYPE_ARROW)
            if (entry.vote) {
                label.setText(if (row.getBoolean("vote")) R.string.yt_like else R.string.yt_unlike)
                return label
            }
            val title = listOf("author", "published").mapNotNull { row.opt(it) as? String }
                .joinToString(host.getString(R.string.metadata_separator))
            val value = SpannableStringBuilder()
            fun appendRuns(key: String, size: Float) {
                val runs = row.optJSONArray(key) ?: return
                for (index in 0 until runs.length()) {
                    val run = runs.getJSONObject(index)
                    val from = value.length
                    value.append(run.getString("text"))
                    (run.opt("image") as? String)?.let { url ->
                        emotes?.native(value, from, value.length, url, label.resources, (label.textSize * size).toInt())
                    }
                    if (key == "badges") value.append(" ")
                }
            }
            if (live) appendRuns("badges", 1.4f)
            if (title.isNotEmpty()) {
                val authorStart = value.length
                value.append(title)
                value.setSpan(StyleSpan(Typeface.BOLD), authorStart, value.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                if (live) {
                    val colors = ColorStateList(arrayOf(intArrayOf(android.R.attr.state_selected), intArrayOf()),
                        intArrayOf(host.getColor(R.color.on_selected), host.getColor(authors[Math.floorMod(title.hashCode(), authors.size)])))
                    value.setSpan(TextAppearanceSpan(null, Typeface.BOLD, -1, colors, null),
                        authorStart, value.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                } else value.setSpan(RelativeSizeSpan(0.86f), authorStart, value.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                value.append(if (live) "  " else "\n")
            }
            val start = value.length
            if (live) appendRuns("runs", 1.75f) else value.append(row.getString("body"))
            emotes?.style(value, start, label.resources, label.textSize.toInt())
            if (toggle) {
                value.append("\n")
                val from = value.length
                value.append(host.getString(if (expanded == entry.index) R.string.collapse_replies else R.string.replies))
                value.setSpan(StyleSpan(Typeface.BOLD), from, value.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
            }
            label.text = value
            return label
        }
    }
}
