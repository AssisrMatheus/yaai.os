package os.yaai.tv

import android.app.Activity
import android.app.AlertDialog
import android.view.Gravity
import android.view.KeyEvent
import android.view.LayoutInflater
import android.view.MotionEvent
import android.view.View
import android.widget.Button
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import java.util.Locale
import java.util.concurrent.Executors
import org.json.JSONObject

// screen: docs/screens/livestreams.screen.md
internal class StreamsPage(
    private val host: Activity,
    private val scale: () -> Float,
    private val motion: () -> Boolean,
    private val focusNav: (Boolean) -> Unit,
    private val refresh: () -> Unit,
    private val connect: () -> Unit,
    private val category: (String) -> Unit,
    private val play: (JSONObject) -> Unit,
    private val density: () -> Int = { 5 },
    private val youtube: (() -> Unit)? = null,
    private val removeReturn: (String) -> Unit = {},
    // spec: docs/specs/tv-prefetch.spec.md#intents
    private val held: (JSONObject) -> Unit = {},
) {
    private val content get() = host.findViewById<LinearLayout>(R.id.home_content)
    private val art = StreamsArt(motion)
    private val parser = Executors.newSingleThreadExecutor()
    private var generation = 0
    private var connected = false
    private var signedIn = false
    private var state = StreamsState()
    private var page: LinearLayout? = null
    val visible get() = page != null
    val checkingReturns get() = visible && state.section == StreamSection.HOME &&
        state.detail == null && !state.loading && (state.recent.isNotEmpty() || !state.feeds["history"].isNullOrEmpty())
    private var navbar = false
    private var position = StreamSpot(0, 0)
    private var picker: AlertDialog? = null
    private var menu = emptyList<Button>()
    private lateinit var setup: ServiceSetup
    private var services = emptyList<Button>()
    private lateinit var board: StreamsRows
    private lateinit var title: TextView
    private lateinit var status: TextView
    private lateinit var cover: ImageView
    private lateinit var filters: LinearLayout
    private lateinit var language: Button
    private lateinit var order: Button
    private val recordsByFeed = mutableMapOf<String, Map<String, JSONObject>>()
    private val sections = listOf(R.string.yt_home, R.string.streams_following, R.string.streams_categories)
    private val sorting = listOf(R.string.streams_recommended, R.string.streams_high,
        R.string.streams_low, R.string.streams_new)
    private val columns get() = mediaColumns(density(), true)

    private fun button(parent: LinearLayout, label: Int, choose: () -> Unit): Button {
        val view = LayoutInflater.from(host).inflate(R.layout.collection_label, parent, false) as Button
        view.setText(label)
        view.textSize = 16 * scale()
        view.setOnFocusChangeListener { target, focused ->
            target.isSelected = focused
            if (focused) takeFocus()
        }
        view.setOnHoverListener { target, event ->
            if (event.action == MotionEvent.ACTION_HOVER_ENTER) target.requestFocusFromTouch()
            false
        }
        view.setOnClickListener { it.requestFocusFromTouch(); choose() }
        parent.addView(view)
        return view
    }

    private fun takeFocus() {
        if (navbar) focusNav(false)
        navbar = false
        board.cancelFocus()
    }

    fun open(connected: Boolean) {
        exit()
        this.connected = connected
        signedIn = youtube == null
        val body = LinearLayout(host)
        page = body
        val rail = LinearLayout(host).apply { orientation = LinearLayout.VERTICAL }
        val pane = ScrollView(host).apply {
            isVerticalScrollBarEnabled = false
            isSmoothScrollingEnabled = motion()
            addView(rail, -1, -2)
        }
        body.addView(pane, LinearLayout.LayoutParams(host.streamPx(188), -1).apply { marginEnd = host.streamPx(14) })
        menu = buildList {
            sections.forEachIndexed { index, label ->
                add(button(rail, label) {
                    position = StreamSpot(0, 0)
                    render(state.choose(StreamSection.entries[index]))
                    if (board.rows.isNotEmpty()) board.focus(position)
                })
            }
            add(button(rail, R.string.live_refresh) {
                if (state.loading) return@button
                art.clear()
                render(state.copy(loading = true))
                refresh()
                state.detail?.category?.let(category)
            })
            add(button(rail, if (connected) R.string.streams_disconnect else R.string.streams_connect, connect))
            if (youtube != null) add(button(rail, R.string.youtube, youtube))
        }
        val paneBody = LinearLayout(host).apply { orientation = LinearLayout.VERTICAL }
        body.addView(paneBody, LinearLayout.LayoutParams(0, -1, 1f))
        val header = LinearLayout(host).apply { gravity = Gravity.CENTER_VERTICAL }
        paneBody.addView(header, -1, -2)
        cover = ImageView(host).apply {
            clipToOutline = true
            setBackgroundResource(R.drawable.feature)
            importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            art.slot(this)
        }
        header.addView(cover, LinearLayout.LayoutParams(host.streamPx(78), host.streamPx(104)).apply {
            marginEnd = host.streamPx(14)
            bottomMargin = host.streamPx(10)
        })
        val heading = LinearLayout(host).apply { orientation = LinearLayout.VERTICAL }
        header.addView(heading, -1, -2)
        title = host.streamLabel(26 * scale(), true).apply {
            setPadding(host.streamPx(6), 0, 0, host.streamPx(6))
        }
        heading.addView(title, -1, -2)
        filters = LinearLayout(host)
        heading.addView(filters, -1, -2)
        language = button(filters, R.string.live_language, ::chooseLanguage)
        order = button(filters, R.string.streams_recommended, ::chooseOrder)
        for (filter in listOf(language, order)) {
            filter.setBackgroundResource(R.drawable.control)
            filter.layoutParams = LinearLayout.LayoutParams(0, -2, if (filter === language) 0.43f else 0.57f)
                .apply { marginEnd = host.streamPx(8) }
        }
        status = host.streamLabel(17 * scale()).apply {
            maxLines = 3
            setPadding(host.streamPx(8), host.streamPx(10), host.streamPx(8), host.streamPx(12))
            accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
        }
        paneBody.addView(status, -1, -2)
        board = StreamsRows(host, art, scale(), columns, {
            takeFocus()
            position = it
            prepare(it)
        }, ::activate, ::returnMenu)
        paneBody.addView(board.list, -1, -1)
        setup = ServiceSetup(host.layoutInflater.inflate(R.layout.service_setup, body, false),
            host.findViewById(R.id.orbit_backdrop))
        body.addView(setup.view)
        host.findViewById<View>(R.id.browse_content).visibility = View.GONE
        content.addView(body, LinearLayout.LayoutParams(-1, 0, 1f).apply { topMargin = host.streamPx(12) })
        render(StreamsState())
        enter()
    }

    fun sources(twitch: Boolean, signedIn: Boolean) {
        if (this.connected == twitch && this.signedIn == signedIn) return
        if (!visible) return
        var next = state
        if (connected && !twitch) next = next.disconnect(twitch = true)
        if (this.signedIn && !signedIn) next = next.disconnect(twitch = false)
        if (next !== state) {
            recordsByFeed.keys.retainAll(next.feeds.keys)
            recordsByFeed["history"]?.let { rows ->
                recordsByFeed["history"] = rows.filterKeys { key ->
                    if (key.startsWith("youtube:")) signedIn else twitch
                }
            }
            art.clear()
        }
        connected = twitch
        this.signedIn = signedIn
        menu[4].setText(if (twitch) R.string.streams_disconnect else R.string.streams_connect)
        menu.getOrNull(5)?.let {
            if (signedIn && it.hasFocus()) menu[4].requestFocusFromTouch()
            it.visibility = if (signedIn) View.GONE else View.VISIBLE
        }
        render(next)
    }

    // Parse large followed lists in order; completion shares this queue so empty never flashes before data.
    fun submit(section: String, rows: List<JSONObject>, error: Boolean = false) {
        if (!visible) return
        val ticket = generation
        parser.execute {
            val (cards, records) = streamRecords(section, rows)
            host.runOnUiThread {
                if (ticket != generation || section.startsWith("category:") && section != state.directory) return@runOnUiThread
                if (!error) recordsByFeed[section] = records
                render(state.receive(section, cards, error))
            }
        }
    }

    fun recent(keys: List<String>, hidden: Set<String>) {
        if (visible) render(state.copy(recent = keys, hidden = hidden))
    }

    fun finish() {
        if (!visible) return
        val ticket = generation
        parser.execute {
            host.runOnUiThread { if (ticket == generation) render(state.copy(loading = false)) }
        }
    }

    private var shelfOrder = emptyList<String>()
    fun order(keys: List<String>, refresh: Boolean) {
        shelfOrder = keys
        if (refresh) render(state)
    }

    private fun render(next: StreamsState, returnTo: StreamItem? = null) {
        val row = board.rows.getOrNull(position.row)
        val anchor = row?.cards?.getOrNull(position.column)
        if (state.directory != next.directory) state.directory?.let { recordsByFeed.remove(it) }
        state = next
        val detail = next.detail
        val home = next.section == StreamSection.HOME && detail == null
        val rows = next.rows(columns).let { list -> if (home) list.sortedBy { shelfOrder.rank(it.shelf.name) } else list }
        val retained = when {
            returnTo != null -> rows.locate(StreamShelf.GAMES, returnTo.key)
            row != null && anchor != null -> rows.locate(row.shelf, anchor.key)
            else -> null
        }
        if (retained != null) position = retained
        if (rows != board.rows) cancelPress()
        board.update(rows, home, retained.takeIf { returnTo != null || board.list.hasFocus() })
        menu.forEachIndexed { index, button -> button.isActivated = next.section.ordinal == index }
        title.visibility = if (home && rows.isNotEmpty()) View.GONE else View.VISIBLE
        title.text = detail?.title ?: host.getString(if (home) R.string.live else sections[next.section.ordinal])
        cover.visibility = if (detail != null) View.VISIBLE else View.GONE
        art.bind(cover, detail?.image.orEmpty())
        filters.visibility = cover.visibility
        language.text = languageName(next.language)
        language.contentDescription = host.getString(R.string.subtitle_language) + ", " + language.text
        order.setText(sorting[next.order.ordinal])
        order.contentDescription = host.getString(R.string.streams_sort) + ", " + order.text
        val message = when {
            next.error -> R.string.streams_failed
            rows.isNotEmpty() -> null
            next.pending -> R.string.channel_loading
            !connected && next.section == StreamSection.CATEGORIES -> R.string.streams_connect
            !connected && !signedIn -> R.string.streams_setup
            else -> R.string.streams_empty
        }
        status.visibility = if (message != null) View.VISIBLE else View.GONE
        if (message != null) status.setText(message)
        val disconnected = !connected && !signedIn && !next.pending && !next.error && rows.isEmpty()
        if (disconnected != services.isNotEmpty()) showServices(disconnected)
    }

    private fun showServices(show: Boolean) {
        val body = page ?: return
        for (index in 0 until body.childCount) {
            val child = body.getChildAt(index)
            if (child !== setup.view) child.visibility = if (show) View.GONE else View.VISIBLE
        }
        if (show) {
            services = setup.show(R.string.setup_live, R.string.setup_channels,
                listOf(R.string.streams_twitch, R.string.youtube), scale())
            services.forEachIndexed { index, button ->
                button.setOnFocusChangeListener { target, focused ->
                    target.isSelected = focused
                    if (focused) takeFocus()
                }
                button.setOnClickListener {
                    it.requestFocusFromTouch()
                    if (index == 0) connect() else youtube?.invoke()
                }
            }
        } else {
            setup.hide()
            services = emptyList()
        }
        if (!navbar) enter()
    }

    // spec: docs/specs/tv-prefetch.spec.md#intents
    // A broadcast with one source is prepared after sustained focus. A choice of sources waits for the pick.
    private var preparing: Runnable? = null

    private fun prepare(spot: StreamSpot) {
        preparing?.let { page?.removeCallbacks(it) }
        preparing = Runnable {
            preparing = null
            if (position != spot || page?.findFocus() == null) return@Runnable
            val card = board.rows.getOrNull(spot.row)?.cards?.getOrNull(spot.column)?.takeIf { it.category == null } ?: return@Runnable
            val sources = (listOf(card) + card.alternatives).mapNotNull { recordsByFeed[it.feed]?.get(it.key) }
            sources.singleOrNull()?.let(held)
        }.also { page?.postDelayed(it, PREPARE_DWELL_MS) }
    }

    private fun activate(spot: StreamSpot) {
        val card = board.rows.getOrNull(spot.row)?.cards?.getOrNull(spot.column) ?: return
        takeFocus()
        position = spot
        if (card.category != null) {
            render(state.explore(card))
            language.requestFocusFromTouch()
            category(card.category)
        } else {
            board.focus(spot)
            val sources = (listOf(card) + card.alternatives).mapNotNull { recordsByFeed[it.feed]?.get(it.key) }
            if (sources.size == 1) play(sources.single())
            else if (sources.isNotEmpty() && picker == null) {
                picker = host.broadcastPicker(sources, scale(), { picker = null }, play)
            }
        }
    }

    private var pressed: View? = null
    private val hold = Runnable {
        val target = pressed
        cancelPress()
        if (target != null && target === page?.findFocus() && target.hasWindowFocus()) target.performLongClick()
    }

    private fun cancelPress() {
        pressed?.removeCallbacks(hold)
        pressed?.isPressed = false
        pressed = null
    }

    private fun returnMenu(spot: StreamSpot) {
        val row = board.rows.getOrNull(spot.row) ?: return
        val card = row.cards.getOrNull(spot.column) ?: return
        if (row.shelf != StreamShelf.HISTORY || picker != null) return
        val key = if (card.login.isEmpty()) card.key else "twitch:${card.login}"
        position = spot
        picker = AlertDialog.Builder(host).setTitle(card.author.ifBlank { card.title })
            .choices(arrayOf(host.getString(R.string.streams_remove))) { _, _ ->
                removeReturn(key)
                render(state.removeReturn(key))
                val history = board.rows.indexOfFirst { it.shelf == StreamShelf.HISTORY }
                position = if (history < 0) StreamSpot(0, 0)
                    else StreamSpot(history, minOf(spot.column, board.rows[history].cards.lastIndex))
            }.setOnDismissListener {
                picker = null
                restore()
            }.show().anchorTo(Anchor.QUEUE, scale())
    }

    private fun languageName(code: String) = if (code.isEmpty()) host.getString(R.string.live_language)
        else Locale.forLanguageTag(code).getDisplayLanguage(host.resources.configuration.locales[0]).ifEmpty { code }

    private fun chooseLanguage() {
        val codes = listOf("") + state.results.map { it.language }.filter { it.isNotEmpty() }.distinct().sortedBy(::languageName)
        showPicker(R.string.subtitle_language, codes.map(::languageName), codes.indexOf(state.language)) {
            render(state.copy(language = codes[it]))
        }
    }

    private fun chooseOrder() {
        showPicker(R.string.streams_sort, sorting.map { host.getString(it) }, state.order.ordinal) {
            render(state.copy(order = StreamOrder.entries[it]))
        }
    }

    private fun showPicker(label: Int, names: List<String>, selected: Int, apply: (Int) -> Unit) {
        val trigger = if (label == R.string.streams_sort) order else language
        picker = AlertDialog.Builder(host).setTitle(label).checkedChoices(names.toTypedArray(), selected) { dialog, index ->
            apply(index)
            dialog.dismiss()
        }.setOnDismissListener {
            picker = null
            if (visible && state.detail != null) trigger.requestFocusFromTouch()
        }.show().anchorTo(Anchor.QUEUE, scale())
    }

    fun enter() {
        if (!visible) return
        focusNav(false)
        navbar = false
        (services.firstOrNull() ?: menu[state.section.ordinal]).requestFocusFromTouch()
    }

    fun restore() {
        if (!visible || navbar) return
        if (board.rows.getOrNull(position.row)?.cards?.getOrNull(position.column) != null) board.focus(position)
        else enter()
    }

    private fun leave() {
        board.cancelFocus()
        navbar = true
        focusNav(true)
    }

    fun key(event: KeyEvent): Boolean {
        if (!visible || navbar) return false
        val key = when (event.keyCode) {
            KeyEvent.KEYCODE_BUTTON_A -> KeyEvent.KEYCODE_DPAD_CENTER
            KeyEvent.KEYCODE_BUTTON_B -> KeyEvent.KEYCODE_BACK
            else -> event.keyCode
        }
        if (key !in 19..23 && key != 4 && key != 66) return false
        if (key == 23 || key == 66) {
            if (event.action == KeyEvent.ACTION_UP && pressed != null) {
                val target = pressed
                cancelPress()
                if (!event.isCanceled && target === page?.findFocus()) target?.performClick()
                return true
            }
            val target = page?.findFocus()
            if (target?.isLongClickable == true && board.list.hasFocus() && event.action == KeyEvent.ACTION_DOWN) {
                if (event.repeatCount == 0) {
                    cancelPress()
                    pressed = target
                    target.isPressed = true
                    target.postDelayed(hold, android.view.ViewConfiguration.getLongPressTimeout().toLong())
                } else if (event.isLongPress) hold.run()
                return true
            }
        } else if (event.action == KeyEvent.ACTION_DOWN) cancelPress()
        if (event.action != KeyEvent.ACTION_DOWN || event.repeatCount > 0 && key !in 19..22) return true
        if (services.isNotEmpty()) {
            when (key) {
                4, 19 -> leave()
                21 -> services.first().requestFocusFromTouch()
                22 -> services.last().requestFocusFromTouch()
                23, 66 -> page?.findFocus()?.performClick()
            }
            return true
        }
        val index = menu.indexOfFirst { it.hasFocus() }
        val filter = language.hasFocus() || order.hasFocus()
        val detail = state.detail
        when {
            key == 4 -> when {
                detail != null -> render(state.choose(state.section), detail)
                index >= 0 -> leave()
                else -> enter()
            }
            key == 23 || key == 66 -> page?.findFocus()?.performClick()
            index >= 0 -> when (key) {
                19 -> if (index == 0) leave() else menu[index - 1].requestFocusFromTouch()
                20 -> menu.getOrNull(index + 1)?.requestFocusFromTouch()
                22 -> if (detail != null) language.requestFocusFromTouch() else board.focus(position)
            }
            filter -> when (key) {
                19 -> leave()
                20 -> board.focus(StreamSpot(0, 0))
                21 -> if (order.hasFocus()) language.requestFocusFromTouch() else enter()
                22 -> order.requestFocusFromTouch()
            }
            key == 19 && position.row == 0 -> if (detail != null) language.requestFocusFromTouch() else leave()
            key == 21 && position.column == 0 -> enter()
            key in 19..22 -> board.rows.neighbor(position, when (key) { 19 -> -1; 20 -> 1; else -> 0 },
                when (key) { 21 -> -1; 22 -> 1; else -> 0 })?.let(board::focus)
        }
        return true
    }

    fun exit() {
        cancelPress()
        generation++
        page?.let {
            if (services.isNotEmpty()) setup.hide()
            page = null
            picker?.dismiss()
            content.removeView(it)
            host.findViewById<View>(R.id.browse_content).visibility = View.VISIBLE
            board.cancelFocus()
            art.clear()
        }
        services = emptyList()
        recordsByFeed.clear()
        state = StreamsState()
        position = StreamSpot(0, 0)
    }

    fun destroy() {
        exit()
        parser.shutdownNow()
        art.destroy()
    }
}

// screen: docs/screens/livestreams.screen.md#behaviours
internal fun youtubeAudience(video: JSONObject): String = audienceLine(
    video.opt("author") as? String ?: video.opt("channel") as? String ?: "",
    video.opt("views") as? String,
)

// screen: docs/screens/livestreams.screen.md#data
internal fun streamRecords(section: String, rows: List<JSONObject>): Pair<List<StreamItem>, Map<String, JSONObject>> {
    val records = mutableMapOf<String, JSONObject>()
    val cards = rows.mapNotNull { json ->
        val id = json.optString("id").takeIf { it.isNotBlank() } ?: return@mapNotNull null
        val game = section == "categories"
        val key = if (game) "game:$id" else json.optString("source") + ":" + id
        if (records.putIfAbsent(key, json) != null) return@mapNotNull null
        StreamItem(key, json.optString("title"), json.opt("image") as? String ?: "",
            json.optString("author"), json.optString("language"),
            json.optLong("viewers", -1).takeIf { it >= 0 }, json.optString("started"),
            json.optString("game"), id.takeIf { game }, json.optString("channel"), section,
            json.opt("views") as? String)
    }
    return cards to records
}

// screen: docs/screens/livestreams.screen.md#behaviours
internal fun Activity.broadcastPicker(sources: List<JSONObject>, scale: Float, dismissed: () -> Unit,
                                      play: (JSONObject) -> Unit): AlertDialog {
    val names = sources.map { source ->
        val service = getString(if (source.getString("source") == "youtube") R.string.youtube else R.string.streams_twitch)
        listOf(service, source.optString("author")).filter { it.isNotBlank() }.joinToString(getString(R.string.metadata_separator))
    }
    return AlertDialog.Builder(this).setTitle(R.string.find_source)
        .choices(names.toTypedArray()) { _, index -> play(sources[index]) }
        .setOnDismissListener { dismissed() }.show().anchorTo(Anchor.QUEUE, scale)
}
