package os.yaai.tv

import android.content.Context
import android.graphics.Bitmap
import android.animation.ValueAnimator
import android.text.TextUtils
import android.text.format.DateFormat
import android.util.LruCache
import android.view.Gravity
import android.view.LayoutInflater
import android.view.MotionEvent
import android.view.PointerIcon
import android.view.View
import android.view.accessibility.AccessibilityEvent
import android.widget.Button
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.TextView
import java.text.NumberFormat
import java.text.SimpleDateFormat
import java.util.Date
import org.json.JSONArray
import org.json.JSONObject

// screen: docs/screens/live-tv.screen.md
// spec: docs/architecture/vision.md#native-roles
/** Interruptible translations shared by navigation and the guide viewport. */
internal class GuideScroll(private val context: Context, private val applyPosition: (Float) -> Unit) {
    private var animator: ValueAnimator? = null
    private var position = 0f
    private var target = 0f

    fun sync() = applyPosition(position)

    fun move(to: Float, animate: Boolean) {
        if (target == to && animate) return
        animator?.cancel()
        target = to
        if (!animate || position == to) {
            position = to
            sync()
            return
        }
        animator = ValueAnimator.ofFloat(position, to).apply {
            duration = context.resources.getInteger(R.integer.collection_slide).toLong()
            interpolator = browseEase
            addUpdateListener {
                position = it.animatedValue as Float
                sync()
            }
            start()
        }
    }
}

/** Rust owns both focus and the time window. Rebind just the visible native controls. */
internal class LiveGuide(context: Context, private val send: (String) -> Unit) : FrameLayout(context) {
    var scale = 1f
    var glass = true
    private val locale = resources.configuration.locales[0]
    private val time = DateFormat.getTimeFormat(context)
    private val day = SimpleDateFormat(DateFormat.getBestDateTimePattern(locale, "EEE MMM d"), locale)
    private val numbers = NumberFormat.getIntegerInstance(locale)
    private val separator = "\u2003"
    private val density = resources.displayMetrics.density
    private var palette = VisionAccent(context)
    private val ink = context.getColor(R.color.background)
    private val paper = context.getColor(R.color.foreground)
    private val mist = context.getColor(R.color.credit)
    private val surface = context.getColor(R.color.surface)
    private val hand = PointerIcon.getSystemIcon(context, PointerIcon.TYPE_HAND)
    private val side = View(context).apply { visibility = GONE; setBackgroundColor(ink) }
    private val info = View(context).apply { visibility = GONE; setBackgroundColor(surface) }
    private val compactShade = View(context).apply { visibility = GONE }
    private val artwork = FrameLayout(context).apply { importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS }
    private val logos = Slots(artwork) { ImageView(context).apply { scaleType = ImageView.ScaleType.FIT_CENTER } }
    private val digits = Slots(artwork) {
        TextView(context).apply {
            typeface = resources.getFont(R.font.allo)
            fontFeatureSettings = "tnum"
            gravity = Gravity.CENTER
            maxLines = 1
            includeFontPadding = false
            ellipsize = TextUtils.TruncateAt.END
        }
    }
    private val elapsed = View(context).apply { visibility = GONE; setBackgroundColor(palette.primary) }
    private val remaining = View(context).apply { visibility = GONE; setBackgroundColor(context.getColor(R.color.transport_rail)) }
    var motion = true
    var onScroll: ((LiveGuide) -> Unit)? = null
    private val body = FrameLayout(context)
    private val filters = FrameLayout(context)
    private val chips = Slots(filters) { target() }
    private val grid = FrameLayout(context)
    val contentOffset get() = body.translationY
    private val scroll = GuideScroll(context) { fraction ->
        body.translationY = -4 * rowPitch() * fraction
        onScroll?.invoke(this)
    }
    private val labels = Slots(grid) {
        TextView(context).apply {
            typeface = resources.getFont(R.font.allo)
            fontFeatureSettings = "tnum"
            includeFontPadding = false
            ellipsize = TextUtils.TruncateAt.END
        }
    }
    private val targets = Slots(grid) { target() }
    private val marker = View(context).apply { visibility = GONE; setBackgroundColor(context.getColor(R.color.live_plate)) }
    private val shade = FrameLayout(context).apply {
        visibility = GONE
        setBackgroundColor(context.getColor(R.color.track_shadow))
        isClickable = true
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
    }
    private val panel = FrameLayout(context)
    private val actions = Slots(panel) { target() }
    private val heading = TextView(context).apply {
        setTextAppearance(R.style.Heading)
        setTextColor(paper)
        maxLines = 2
        ellipsize = TextUtils.TruncateAt.END
        isAccessibilityHeading = true
    }
    private val previewControl = android.widget.ImageButton(context).apply {
        setBackgroundResource(R.drawable.transport_button)
        isFocusable = false
        visibility = GONE
        setOnClickListener { send("preview-toggle") }
    }

    fun previewControl(playing: Boolean?) {
        previewControl.visibility = if (playing == null) GONE else VISIBLE
        if (playing == null) return
        previewControl.setImageResource(if (playing) R.drawable.player_media_pause else R.drawable.player_play)
        previewControl.contentDescription = context.getString(if (playing) R.string.pause else R.string.play)
        previewControl.imageTintList = android.content.res.ColorStateList.valueOf(paper)
        val box = picture()
        previewControl.place(box.left + dp(8), box.bottom - dp(56), dp(48), dp(48))
    }

    var hasPicture = false
    val blocked get() = shade.visibility == VISIBLE
    fun resetPicture() {
        hasPicture = false
        projection?.let { render(it) }
    }
    private var projection: JSONObject? = null
    private var selectedTarget: Button? = null
    private var previousTarget: String? = null

    init {
        isClickable = true
        importantForAccessibility = IMPORTANT_FOR_ACCESSIBILITY_NO
        addView(side)
        addView(info)
        addView(compactShade)
        addView(body)
        body.addView(grid)
        body.addView(marker)
        body.addView(artwork)
        body.addView(remaining)
        body.addView(elapsed)
        body.addView(previewControl)
        addView(filters)
        addView(shade)
        shade.addView(panel)
        panel.addView(heading)
    }

    private fun dp(value: Int) = (density * value).toInt()
    private fun clock(seconds: Long) = time.format(Date(seconds * 1000))
    private fun range(start: Long, end: Long) = if (start > 0 && end > start) {
        context.getString(R.string.live_time_range, clock(start), clock(end))
    } else ""

    private fun target() = (LayoutInflater.from(context)
        .inflate(R.layout.collection_label, grid, false) as Button).apply {
        isFocusable = false
        includeFontPadding = false
        fontFeatureSettings = "tnum"
        setOnClickListener { (tag as? String)?.let { send("click:$it") } }
        setOnHoverListener { view, event ->
            if (event.actionMasked == MotionEvent.ACTION_HOVER_ENTER && !view.isSelected) {
                (view.tag as? String)?.let { send("hover:$it") }
            }
            false
        }
    }

    private fun Button.bind(item: JSONObject, title: String, size: Float, pad: Int = 10) {
        val token = item.optString("token").takeIf { it.isNotEmpty() }
        tag = token
        isClickable = token != null
        pointerIcon = if (token != null) hand else null
        isSelected = !yielded && item.optBoolean("focus")
        if (isSelected) selectedTarget = this
        isActivated = item.optBoolean("active")
        if (text.toString() != title) text = title
        contentDescription = title
        textSize = size * scale
        gravity = Gravity.START or Gravity.CENTER_VERTICAL
        setPadding(dp(pad), 0, dp(pad), 0)
        maxLines = 1
        if (compoundDrawablesRelative[0] != null) setCompoundDrawablesRelative(null, null, null, null)
        setTextColor(context.getColorStateList(R.color.collection_label))
    }

    private fun Button.symbol(id: Int) {
        val side = dp(17)
        val icon = context.getDrawable(id)?.mutate()?.apply {
            setBounds(0, 0, side, side)
            setTint(if (isSelected) context.getColor(R.color.on_selected) else palette.primary)
        }
        compoundDrawablePadding = dp(6)
        setCompoundDrawablesRelative(icon, null, null, null)
    }

    private fun text(value: String, size: Float, color: Int, x: Int, y: Int, w: Int, h: Int,
                     lines: Int = 1, align: Int = Gravity.START) = labels.next().apply {
        if (text.toString() != value) text = value
        textSize = size * scale
        fontVariationSettings = null
        setTextColor(color)
        maxLines = lines
        gravity = align or Gravity.CENTER_VERTICAL
        letterSpacing = if (size >= 24f) -0.025f else 0f
        isAccessibilityHeading = size >= 24f
        place(x, y, w, h)
    }

    private var yielded = false

    fun preferences(size: Float, useGlass: Boolean, animate: Boolean) {
        scale = size
        glass = useGlass
        motion = animate
        palette = VisionAccent(context)
        elapsed.setBackgroundColor(palette.primary)
        projection?.let(::render)
    }

    fun yieldFocus() {
        yielded = true
        selectedTarget?.isSelected = false
        scroll.move(0f, motion)
    }

    fun render(model: JSONObject, navbar: Boolean = yielded) {
        yielded = navbar
        projection = model
        if (width == 0 || height == 0) return
        val compact = model.optBoolean("compact")
        val vod = model.optBoolean("vod")
        val now = model.getLong("now")
        val rows = model.getJSONArray("rows")
        val detail = model.optJSONObject("detail")
        val edge = if (compact) width / 20 else 0
        val usable = width - 2 * edge
        val full = !compact && !model.optBoolean("simple")
        val gap = if (full) dp(6) else dp(4)
        val count = 3
        val pitch = if (full) rowPitch() else maxOf(dp(48) + gap, height / 9)
        body.place(0, 0, width, height + if (full) 4 * pitch else 0)
        filters.visibility = if (full) VISIBLE else GONE
        if (full) {
            filters.place(0, 0, width, dp(56))
            filters.setBackgroundColor(ink)
            scroll.move(if (model.optBoolean("expanded") && !navbar) 1f else 0f, motion)
        }
        val top = height - height / 20 - count * pitch
        val ruler = top - dp(if (full) 38 else 34)
        val station = usable * 27 / 100
        val axis = edge + station
        val span = usable - station
        val start = model.getLong("start")
        val end = model.getLong("end")
        fun x(t: Long) = axis + ((t.coerceIn(start, end) - start) * span / (end - start)).toInt()

        val simple = model.optBoolean("simple")
        compactShade.visibility = if (compact) VISIBLE else GONE
        if (compact) {
            val fade = if (glass) dp(150) else dp(50)
            if (glass) compactShade.setBackgroundResource(R.drawable.scrim) else compactShade.setBackgroundColor(ink)
            compactShade.place(0, ruler - fade, width, height - ruler + fade)
        }
        side.visibility = if (simple) VISIBLE else GONE
        info.visibility = side.visibility
        elapsed.visibility = GONE
        remaining.visibility = GONE
        selectedTarget = null
        labels.reset()
        targets.reset()
        logos.reset()
        digits.reset()
        wanted.clear()
        if (simple) {
            marker.visibility = GONE
            switcher(model, rows, detail)
            finish(model, detail)
            return
        }
        if (!compact) toolbar(model, edge, usable)
        if (rows.length() == 0) {
            text(context.getString(emptyMessage(model)), 20f, mist, edge, ruler, usable, dp(56), align = Gravity.CENTER)
        } else {
            if (detail != null) feature(detail, edge, usable, compact, ruler, vod, now)
            val count = numbers.format(model.getInt("total"))
            val caption = when {
                compact -> day.format(Date(start * 1000)) + separator + count
                model.optString("query").isNotBlank() -> model.optString("query") + separator + count
                vod -> context.getString(R.string.live_vod) + separator + count
                else -> context.getString(R.string.live_counts, count, numbers.format(model.optInt("guided")))
            }
            text(caption, 13f, mist,
                edge, ruler, station, dp(32))
            if (!vod) repeat(4) { index ->
                val tick = start + index * (end - start) / 4
                text(clock(tick), 14f, mist, x(tick) + dp(8), ruler, span / 4 - dp(8), dp(32))
            }
            repeat(rows.length()) { i ->
                val row = rows.getJSONObject(i)
                val y = top + pitch * i
                val h = pitch - gap
                channel(row, edge, y, station - gap, h, vod)
                val cells = row.getJSONArray("cells")
                // Small listings at the clipped edges must retain a visible focus and a hit target.
                val minimum = minOf(dp(44) + gap, span / maxOf(1, cells.length()))
                var left = axis
                repeat(cells.length()) { k ->
                    val item = cells.getJSONObject(k)
                    val limit = axis + span - (cells.length() - k - 1) * minimum
                    if (k == 0 && !vod && item.optString("title").isNotBlank()) {
                        left = minOf(x(item.getLong("start")), limit - minimum)
                    }
                    val right = if (vod) axis + span else x(item.getLong("end")).coerceIn(left + minimum, limit)
                    programme(item, row, now, left, y, right - left - gap, h)
                    left = right
                }
            }
        }
        marker.visibility = if (!vod && rows.length() > 0 && now in start until end) VISIBLE else GONE
        if (marker.visibility == VISIBLE) {
            val stroke = dp(2).coerceAtLeast(1)
            marker.place(x(now) - stroke / 2, top - gap, stroke, rows.length() * pitch)
            marker.alpha = 0.85f
        }
        finish(model, detail)
    }

    private fun emptyMessage(model: JSONObject) = when {
        model.optBoolean("loading") -> R.string.live_loading
        model.optJSONArray("tabs")?.optJSONObject(0)?.optString("label") == "group" -> R.string.live_group_empty
        else -> R.string.live_empty
    }

    private fun finish(model: JSONObject, detail: JSONObject?) {
        labels.finish()
        targets.finish()
        logos.finish()
        digits.finish()
        menu(model.getJSONArray("menu"), detail)
        val token = selectedTarget?.tag as? String
        if (token != previousTarget) {
            previousTarget = token
            selectedTarget?.sendAccessibilityEvent(AccessibilityEvent.TYPE_VIEW_FOCUSED)
        }
        if (wanted.isNotEmpty() && !hasCallbacksForLoad) {
            hasCallbacksForLoad = true
            postDelayed(load, resources.getInteger(R.integer.art_arrival).toLong())
        }
    }

    override fun onSizeChanged(w: Int, h: Int, oldWidth: Int, oldHeight: Int) {
        super.onSizeChanged(w, h, oldWidth, oldHeight)
        post { projection?.let(::render) }
    }

    private var dropdownLeft = 0
    private var dropdown = -1

    private fun toolbar(model: JSONObject, edge: Int, usable: Int) {
        val tabs = model.getJSONArray("tabs")
        dropdown = model.optInt("dropdown", -1)
        val gap = dp(8)
        val bar = dp(48)
        val query = model.optString("query")
        val icon = bar + gap
        val chip = (usable + gap - 2 * icon) / 5
        var left = edge
        chips.reset()
        repeat(tabs.length()) { i ->
            val item = tabs.getJSONObject(i)
            val key = item.optString("label")
            val search = key == "search"
            val iconOnly = search || key == "sources"
            val label = if (search && query.isNotBlank()) query else label(item)
            val cellWidth = if (iconOnly) icon else chip
            if (dropdown == i) dropdownLeft = left
            chips.next().apply {
                bind(item, label, 15f, 8)
                setBackgroundResource(R.drawable.control)
                if (isActivated && !isSelected) setTextColor(palette.primary)
                if (iconOnly) {
                    text = ""
                    compoundDrawablePadding = 0
                    symbol(if (search) R.drawable.vision_icon_search else R.drawable.vision_icon_settings)
                    setPadding((bar - dp(17)) / 2, 0, 0, 0)
                } else {
                    val caret = "  ▾"
                    val space = cellWidth - gap - paddingStart - paddingEnd - paint.measureText(caret)
                    text = TextUtils.ellipsize(label, paint, space.coerceAtLeast(0f), TextUtils.TruncateAt.END).toString() + caret
                }
                gravity = Gravity.CENTER
                place(left, 0, cellWidth - gap, bar)
            }
            left += cellWidth
        }
        chips.finish()
    }

    private fun rowPitch() = maxOf(dp(54), (height - height / 20 - dp(96)) / 7)

    // The player and the fallback art use the same reserved 16:9 bounds.
    fun picture(): android.graphics.Rect {
        val bottom = height - height / 20 - 3 * rowPitch() - dp(38)
        val h = minOf(bottom - dp(76), width * 9 / 32).coerceAtLeast(1)
        return android.graphics.Rect(width - h * 16 / 9, dp(64), width, dp(64) + h)
    }

    private fun feature(item: JSONObject, edge: Int, usable: Int, compact: Boolean, bottom: Int, vod: Boolean, now: Long) {
        val title = item.optString("title").ifBlank { item.optString("name").removePrefix("VIP - ") }
        val meta = metadata(item).ifBlank { context.getString(if (vod) R.string.live_vod else R.string.live_no_listing) }
        if (compact) {
            text(title, 21f, paper, edge, bottom - dp(38), usable / 2, dp(38))
            text(meta, 15f, paper, edge + usable / 2, bottom - dp(38), usable / 2, dp(38), align = Gravity.END)
            return
        }
        val box = picture()
        val top = box.top
        val room = box.left - dp(32)
        val station = item.optString("name").removePrefix("VIP - ")
        val name = if (item.optString("title").isBlank()) item.optString("group").substringAfterLast(" · ") else station
        val identity = numbers.format(item.optInt("number")) + separator + name
        text(identity, 15f, mist, edge, top, room, dp(24))
        text(title, 26f, paper, edge, top + dp(30), room, dp(64), 2).apply {
            fontVariationSettings = "'wght' 660, 'opsz' 32"
            gravity = Gravity.TOP or Gravity.START
        }
        val start = item.optLong("start")
        val end = item.optLong("end")
        val group = item.optString("group").substringAfterLast(" · ")
        val detail = if (start == 0L) context.getString(if (vod) R.string.live_vod else R.string.live_no_listing)
            else listOf(range(start, end), group).filter(String::isNotBlank).joinToString(separator)
        text(detail, 14f, mist, edge, top + dp(98), room, dp(23))
        if (now in start until end) {
            val line = top + dp(129)
            remaining.place(edge, line, room / 2, dp(3))
            elapsed.place(edge, line, ((now - start) * (room / 2) / (end - start)).toInt(), dp(3))
            elapsed.visibility = VISIBLE
            remaining.visibility = VISIBLE
        }
        val next = item.optString("next")
        val synopsisTop = top + dp(138)
        val synopsisEnd = bottom - if (next.isBlank()) 0 else dp(27)
        text(item.optString("description"), 15f, paper, edge, synopsisTop, room, synopsisEnd - synopsisTop, 2)
        if (next.isNotBlank()) {
            val after = context.getString(R.string.live_next) + separator + clock(item.optLong("nextStart")) + "  " + next
            text(after, 14f, mist, edge, synopsisEnd, room, dp(26))
        }
        if (!hasPicture) logo(item.optString("logo"), box.left, box.top, box.width(), box.height())
    }

    private fun metadata(item: JSONObject) = listOf(
        range(item.optLong("start"), item.optLong("end")),
        item.optString("name").takeIf { item.optString("title").isNotBlank() && it != item.optString("title") }.orEmpty(),
        item.optString("group").substringAfterLast(" · ")
    ).filter(String::isNotBlank).joinToString(separator)

    private fun channel(item: JSONObject, x: Int, y: Int, w: Int, h: Int, vod: Boolean = false) {
        val name = item.optString("name")
        val number = numbers.format(item.getInt("number"))
        val playing = item.optBoolean("playing")
        val pin = item.optBoolean("pinned")
        val favourite = item.optBoolean("favourite")
        val art = item.optString("logo")
        val hasLogo = logo(art, x + dp(8), y + dp(5), dp(40), h - dp(10))
        if (!hasLogo) digits.next().apply {
            text = number
            textSize = 13f * scale
            setTextColor(if (item.optBoolean("focus")) ink else mist)
            place(x + dp(4), y, dp(48), h)
        }
        targets.next().apply {
            setBackgroundResource(R.drawable.collection_choice)
            val label = if (vod) item.optString("group").ifBlank { context.getString(R.string.live_vod) } else name.removePrefix("VIP - ")
            bind(item, label, 15f, 8)
            setPadding(dp(54), 0, dp(8), 0)
            isActivated = playing || item.optBoolean("selected")
            contentDescription = buildList {
                add(number)
                add(name)
                if (playing) add(context.getString(R.string.live_playing))
                if (pin) add(context.getString(R.string.live_pinned))
                if (favourite) add(context.getString(R.string.live_saved))
            }.joinToString(separator)
            when {
                playing -> symbol(R.drawable.player_equalizer)
                pin -> symbol(R.drawable.player_bookmark_plus)
                favourite -> symbol(R.drawable.player_thumbs_up)
            }
            place(x, y, w, h)
        }
    }

    private fun programme(item: JSONObject, row: JSONObject, now: Long, x: Int, y: Int, w: Int, h: Int) {
        if (w <= 0) return
        val start = item.optLong("start")
        val end = item.optLong("end")
        val title = item.optString("title")
        val label = title.ifBlank { context.getString(R.string.live_no_listing) }
        targets.next().apply {
            setBackgroundResource(R.drawable.control)
            val timed = title.isNotBlank() && start > 0 && !item.optString("token").contains(":g:") && w > dp(115)
            bind(item, label, 15f, if (w < dp(64)) 3 else 10)
            val caption = if (timed) android.text.SpannableString(android.text.TextUtils.ellipsize(label, paint,
                    (w - dp(24)).toFloat(), TextUtils.TruncateAt.END).toString() + "\n" + range(start, end)).apply {
                setSpan(android.text.style.RelativeSizeSpan(0.8f), toString().indexOf('\n'), length, 0)
            } else null
            if (caption != null) { maxLines = 2; text = caption }
            if (!isSelected && (title.isEmpty() || end in 1..now)) setTextColor(mist)
            if (item.optBoolean("reminder")) symbol(R.drawable.vision_icon_watch_later)
            val scheduled = if (item.optBoolean("reminder")) context.getString(R.string.live_scheduled) else ""
            contentDescription = listOf(row.optString("name"), label, range(start, end), scheduled)
                .filter(String::isNotBlank).joinToString(separator)
            place(x, y, w, h)
        }
    }

    private val membership = object : View.AccessibilityDelegate() {
        override fun onInitializeAccessibilityNodeInfo(host: View, info: android.view.accessibility.AccessibilityNodeInfo) {
            super.onInitializeAccessibilityNodeInfo(host, info)
            info.isCheckable = true
            info.isChecked = host.isActivated
        }
    }

    private fun menu(items: JSONArray, detail: JSONObject?) {
        val open = items.length() > 0
        shade.visibility = if (open) VISIBLE else GONE
        grid.importantForAccessibility = if (open) IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS else IMPORTANT_FOR_ACCESSIBILITY_AUTO
        filters.importantForAccessibility = grid.importantForAccessibility
        if (!open) return
        val pop = dropdown >= 0
        val w = minOf(width - dp(48), dp(if (pop) 310 else 410))
        val offset = dp(if (pop) 12 else 78)
        val h = offset + dp(12) + items.length() * dp(50)
        heading.visibility = if (pop) GONE else VISIBLE
        panel.setBackgroundResource(if (glass) R.drawable.sheet else R.drawable.sheet_solid)
        panel.setPadding(0, 0, 0, 0)
        if (pop) panel.place(dropdownLeft.coerceAtMost(width - w), dp(56), w, h)
        else panel.place((width - w) / 2, (height - h) / 2, w, h)
        val name = detail?.optString("name").orEmpty()
        val stationMenu = when (items.getJSONObject(0).optString("label")) {
            "group", "create_group", "watch", "variant" -> true
            else -> false
        }
        heading.text = if (stationMenu) name.removePrefix("VIP - ") else detail?.optString("title").orEmpty().ifBlank { name }
        heading.textSize = 21f * scale
        heading.gravity = Gravity.CENTER_VERTICAL
        heading.place(dp(22), dp(8), w - dp(44), dp(66))
        actions.reset()
        repeat(items.length()) { i ->
            val item = items.getJSONObject(i)
            actions.next().apply {
                val option = if (dropdown == 1 && item.optString("value").isNotBlank())
                    region(item.optString("value")) else if (dropdown == 3 && item.optString("value").isNotBlank())
                    language(item.optString("value")) else label(item)
                val group = item.optString("label") == "group"
                val count = if (group) separator + numbers.format(item.optInt("count")) else ""
                val hint = if (group && item.optBoolean("focus")) "  → " + context.getString(R.string.live_rename_group) else ""
                val title = if (hint.isEmpty()) option + count else {
                    textSize = 17f * scale
                    val space = (w - dp(72) - paint.measureText(count + hint)).coerceAtLeast(0f)
                    TextUtils.ellipsize(option, paint, space, TextUtils.TruncateAt.END).toString() + count + hint
                }
                bind(item, title, 17f)
                if (group) contentDescription = option + count + hint
                accessibilityDelegate = if (group) membership else null
                if (item.optBoolean("active")) text = "✓  $title"
                place(dp(12), offset + i * dp(50), w - dp(24), dp(48))
            }
        }
        actions.finish()
    }

    private fun language(code: String): String {
        if (code.length !in 2..3 || !code.all { it in 'a'..'z' }) return code
        return java.util.Locale.forLanguageTag(code).getDisplayLanguage(locale).ifBlank { code }
    }

    private fun region(code: String): String {
        if (code.length != 2 || code.any { it !in 'A'..'Z' }) return code
        val flag = code.map { String(Character.toChars(0x1F1E6 + (it - 'A'))) }.joinToString("")
        val name = java.util.Locale.Builder().setRegion(code).build().getDisplayCountry(locale)
        return "$flag  $name"
    }

    private fun label(item: JSONObject): String {
        val value = item.optString("value")
        if (value.isNotBlank()) return when (item.optString("label")) {
            "region" -> region(value)
            "language" -> language(value)
            else -> value
        }
        val id = when (item.getString("label")) {
            "groups" -> R.string.live_groups
            "create_group" -> R.string.live_create_group
            "rename_group" -> R.string.live_rename_group
            "delete_group" -> R.string.live_delete_group
            "region" -> R.string.live_region
            "category" -> R.string.live_category
            "language" -> R.string.live_language
            "availability" -> R.string.live_availability
            "working" -> R.string.live_working
            "with_guide" -> R.string.live_with_guide
            "sources" -> R.string.live_sources
            "live" -> R.string.live_live
            "favourites" -> R.string.live_favourites
            "vod" -> R.string.live_vod
            "search" -> R.string.live_search
            "refresh" -> R.string.live_refresh
            "setup" -> R.string.live_setup
            "watch" -> R.string.live_watch
            "favourite" -> R.string.live_favourite
            "unfavourite" -> R.string.live_unfavourite
            "pin" -> R.string.live_pin
            "unpin" -> R.string.live_unpin
            "variants" -> R.string.live_variants
            "notify" -> R.string.live_notify
            "cancel_notify" -> R.string.live_cancel_notify
            "variant" -> return item.getString("value")
            else -> R.string.live_cancel
        }
        return context.getString(id)
    }

    private fun View.place(x: Int, y: Int, w: Int, h: Int) {
        val position = layoutParams as LayoutParams
        if (position.leftMargin == x && position.topMargin == y && position.width == w && position.height == h) return
        position.leftMargin = x
        position.topMargin = y
        position.width = w.coerceAtLeast(0)
        position.height = h.coerceAtLeast(0)
        layoutParams = position
    }

    private class Slots<T : View>(private val owner: FrameLayout, private val make: () -> T) {
        private val slots = ArrayList<T>()
        private var used = 0
        fun reset() { used = 0 }
        fun next(): T {
            if (used == slots.size) slots.add(make().also { owner.addView(it) })
            return slots[used++].apply { visibility = VISIBLE }
        }
        fun finish() {
            for (index in used until slots.size) slots[index].visibility = GONE
        }
    }

    // screen: docs/screens/live-tv.screen.md#behaviours
    private fun switcher(model: JSONObject, rows: JSONArray, detail: JSONObject?) {
        // Keep the upper trailing 16:9 rectangle clear for the original playback surface.
        val videoWidth = width * 42 / 100
        val videoHeight = height * 42 / 100
        val split = width - videoWidth
        val inset = height / 20
        val column = split * 42 / 100
        val pitch = (height - 2 * inset) / 8
        val rowHeight = pitch - dp(4)
        side.place(0, 0, split, height)
        info.place(split, videoHeight, videoWidth, height - videoHeight)
        repeat(rows.length()) { i ->
            val row = rows.getJSONObject(i)
            channel(row, width / 20, inset + i * pitch, column - width / 20, rowHeight)
        }
        val shows = model.getJSONArray("programmes")
        repeat(shows.length()) { i ->
            val item = shows.getJSONObject(i)
            val start = item.optLong("start")
            val time = if (start > 0 && item.optString("title").isNotBlank()) clock(start) else ""
            val name = item.optString("title").ifBlank { context.getString(R.string.live_no_listing) }
            val now = model.getLong("now") in start until item.optLong("end")
            val y = inset + i * pitch
            val timeWidth = dp(78)
            digits.next().apply {
                text = time
                textSize = 13f * scale
                setTextColor(if (item.optBoolean("focus")) ink else if (now) palette.primary else mist)
                place(column + dp(4), y, timeWidth, rowHeight)
            }
            targets.next().apply {
                setBackgroundResource(R.drawable.collection_choice)
                bind(item, name, 17f)
                setPadding(timeWidth, 0, dp(10), 0)
                val scheduled = if (item.optBoolean("reminder")) context.getString(R.string.live_scheduled) else ""
                contentDescription = listOf(time, name, scheduled).filter(String::isNotBlank).joinToString(separator)
                isActivated = now
                if (now && !isSelected) setTextColor(palette.primary)
                if (item.optBoolean("reminder")) symbol(R.drawable.vision_icon_watch_later)
                place(column + dp(4), y, split - column - dp(12), rowHeight)
            }
        }
        val x = split + inset
        val w = videoWidth - inset - width / 20
        val y = videoHeight + dp(12)
        if (detail == null) {
            text(context.getString(emptyMessage(model)), 20f, mist, x, y, w, dp(56))
            return
        }
        val start = detail.optLong("start")
        val end = detail.optLong("end")
        val now = model.getLong("now")
        val title = detail.optString("title").ifBlank { detail.optString("name") }
        text(title, 24f, paper, x, y, w, dp(66), 2)
        text(metadata(detail), 15f, mist, x, y + dp(68), w, dp(44), 2)
        if (now in start until end) {
            val line = y + dp(120)
            remaining.place(x, line, w, dp(3))
            elapsed.place(x, line, ((now - start) * w / (end - start)).toInt(), dp(3))
            elapsed.visibility = VISIBLE
            remaining.visibility = VISIBLE
        }
        val summary = if (start > 0) detail.optString("description") else context.getString(R.string.live_no_listing)
        val top = y + dp(138)
        text(summary, 16f, paper, x, top, w, height - top - inset, 6).gravity = Gravity.TOP or Gravity.START
    }

    // Requests are confined to this guide and its current viewport. The host owns transport and decoding.
    var loadLogo: ((String, (Bitmap?) -> Unit) -> Unit)? = null
    private val cache = LruCache<String, Bitmap>(32)
    private val failed = LruCache<String, Boolean>(64)
    private val loading = mutableSetOf<String>()
    private val wanted = linkedSetOf<String>()
    private var hasCallbacksForLoad = false
    private val load = Runnable {
        hasCallbacksForLoad = false
        loadVisible()
    }

    private fun logo(url: String, x: Int, y: Int, w: Int, h: Int): Boolean {
        if (url.isBlank() || loadLogo == null || failed.get(url) == true) return false
        wanted.add(url)
        val bitmap = cache.get(url) ?: return false
        logos.next().apply {
            if (tag != url) {
                setImageBitmap(bitmap)
                tag = url
            }
            place(x, y, w, h)
        }
        return true
    }

    private fun loadVisible() {
        val fetch = loadLogo ?: return
        if (!isShown) return
        while (loading.size < 2) {
            val url = wanted.firstOrNull { it !in loading && cache.get(it) == null && failed.get(it) == null } ?: break
            loading.add(url)
            fetch(url) { bitmap ->
                loading.remove(url)
                if (isAttachedToWindow) {
                    if (bitmap != null) cache.put(url, bitmap) else failed.put(url, true)
                    if (url in wanted && isShown) projection?.let(::render)
                    post { loadVisible() }
                }
            }
        }
    }

    override fun onDetachedFromWindow() {
        scroll.move(0f, false)
        removeCallbacks(load)
        hasCallbacksForLoad = false
        super.onDetachedFromWindow()
    }
}
