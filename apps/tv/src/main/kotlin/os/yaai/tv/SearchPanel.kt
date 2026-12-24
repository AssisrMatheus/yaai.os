package os.yaai.tv

import android.app.Activity
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Outline
import android.graphics.Typeface
import android.graphics.drawable.ColorDrawable
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.StateListDrawable
import android.text.InputFilter
import android.text.TextUtils
import android.view.FocusFinder
import android.view.Gravity
import android.view.KeyEvent
import android.view.View
import android.view.ViewGroup
import android.view.ViewOutlineProvider
import android.view.accessibility.AccessibilityNodeInfo
import android.view.animation.PathInterpolator
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputMethodManager
import android.widget.Button
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.HorizontalScrollView
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.PopupWindow
import android.widget.ScrollView
import android.widget.TextView

private const val COLUMNS = 5
private const val WEIGHT_TITLE = "'wght' 570, 'opsz' 16, 'ROND' 20"
private const val WEIGHT_LABEL = "'wght' 620, 'opsz' 12, 'ROND' 20"

// screen: docs/screens/tv-search.screen.md#view
/** Masonry of result cards in equal columns. */
internal class MasonryLayout(context: Context, private val gap: Int) : ViewGroup(context) {
    private var slots = emptyList<Slot>()
    private var unit = 0

    override fun onMeasure(widthSpec: Int, heightSpec: Int) {
        val width = MeasureSpec.getSize(widthSpec)
        unit = (width - paddingLeft - paddingRight - gap * (COLUMNS - 1)) / COLUMNS
        val children = List(childCount, ::getChildAt)
        for (child in children) child.measure(MeasureSpec.makeMeasureSpec(unit, MeasureSpec.EXACTLY), MeasureSpec.UNSPECIFIED)
        val (placed, total) = packMasonry(children.map { it.measuredHeight }, COLUMNS, gap)
        slots = placed
        setMeasuredDimension(width, total + paddingTop + paddingBottom)
    }

    override fun onLayout(changed: Boolean, l: Int, t: Int, r: Int, b: Int) {
        for (index in 0 until childCount) {
            val child = getChildAt(index)
            val slot = slots.getOrNull(index) ?: continue
            val left = paddingLeft + slot.column * (unit + gap)
            val top = paddingTop + slot.top
            child.layout(left, top, left + child.measuredWidth, top + child.measuredHeight)
        }
    }
}

/** Keeps the artwork proportion of its frame whatever the column width. */
private class ArtFrame(context: Context, private val ratio: Float) : FrameLayout(context) {
    override fun onMeasure(widthSpec: Int, heightSpec: Int) {
        val height = (MeasureSpec.getSize(widthSpec) * ratio).toInt()
        super.onMeasure(widthSpec, MeasureSpec.makeMeasureSpec(height, MeasureSpec.EXACTLY))
    }
}

// screen: docs/screens/tv-search.screen.md
/**
 * The search panel. It owns presentation and focus only. The host supplies results, artwork and activation.
 */
internal class SearchPanel(
    private val host: Activity,
    private val art: (SearchHit, Int, () -> Boolean, (Bitmap?) -> Unit) -> Unit,
    private val submit: (String) -> Unit,
    private val open: (SearchHit) -> Unit,
    private val leave: () -> Boolean,
    private val retry: () -> Unit,
    private val pick: (String, Set<String>) -> Unit,
    private val nearEnd: () -> Unit
) {
    private var density = host.resources.displayMetrics.density
    private fun dp(value: Float) = (value * density).toInt()
    private fun color(id: Int) = host.getColor(id)
    private val ease = PathInterpolator(0.23f, 1f, 0.32f, 1f)

    private var layer: FocusTrap? = null
    private lateinit var field: EditText
    private lateinit var close: Button
    private lateinit var pills: LinearLayout
    private lateinit var pillRow: HorizontalScrollView
    private lateinit var filters: LinearLayout
    private val menus = LinkedHashMap<String, FilterMenu>()
    private val chips = LinkedHashMap<String, Button>()
    private var dropdown: PopupWindow? = null
    private lateinit var feedback: TextView
    private lateinit var progress: TextView
    private lateinit var again: Button
    private lateinit var scroll: ScrollView
    private lateinit var grid: MasonryLayout
    private val cards = LinkedHashMap<String, ResultCard>()
    private var covered = false

    // screen: docs/screens/tv-search.screen.md#lifecycle
    private inner class ResultCard(private val image: ImageView) : LinearLayout(host) {
        @Volatile private var request: Any? = null

        fun artwork(needed: Boolean) {
            if (needed == (request != null)) return
            if (!needed) {
                request = null
                image.animate().cancel()
                image.setImageDrawable(null)
                image.background = null
                return
            }
            val token = Any()
            request = token
            art(tag as SearchHit, image.width, { request === token }) { bitmap ->
                if (bitmap != null && request === token) {
                    image.setImageBitmap(bitmap)
                    image.setBackgroundColor(color(R.color.surface))
                    if (motion) {
                        image.alpha = 0f
                        image.animate().alpha(1f).setDuration(160).start()
                    }
                }
            }
        }
    }

    fun cover(value: Boolean) {
        if (covered == value) return
        covered = value
        updateArtwork()
    }

    private fun updateArtwork() {
        if (!visible) return
        for (card in cards.values) {
            card.artwork(!covered && card.width > 0 &&
                nearbyResult(card.top, card.bottom, scroll.scrollY, scroll.height))
        }
    }

    private var lastFocus: View? = null
    private var motion = true
    private var backArmed = false
    /** Focus entered the results by itself and the viewer has not moved yet, so it follows the best match. */
    private var following = false
    /** The card whose result now covers the panel. Focus returns to it once. */
    private var opened: View? = null
    /** The grid is narrowed to one channel, so Back in the results widens it again. */
    var scoped = false

    val visible get() = layer?.visibility == View.VISIBLE

    /** Directions stay inside the panel, and sideways moves stay inside their own row. */
    private inner class FocusTrap(context: Context) : FrameLayout(context) {
        override fun focusSearch(focused: View?, direction: Int): View? {
            focused ?: return field
            val sideways = direction == View.FOCUS_LEFT || direction == View.FOCUS_RIGHT
            val firstPill = pills.getChildAt(0)?.takeIf { pillRow.visibility == View.VISIBLE }
            val firstCard = again.takeIf { it.visibility == View.VISIBLE && (it.parent as View).visibility == View.VISIBLE }
                ?: lastFocus?.takeIf { it.parent === grid } ?: grid.getChildAt(0)
            val firstFilter = filters.getChildAt(0)
            val row = listOf(pills, filters).firstOrNull { inside(focused, it) } ?: close.parent as ViewGroup
            return when {
                inside(focused, grid) -> neighbour(focused, direction)
                    ?: if (direction == View.FOCUS_UP) firstPill ?: firstFilter else focused
                // Try again sits in no row, so it only ever moves up.
                focused === again -> if (direction == View.FOCUS_UP) firstPill ?: firstFilter else null
                sideways -> if (inside(focused, row)) FocusFinder.getInstance().findNextFocus(row, focused, direction) else null
                row === pills -> if (direction == View.FOCUS_UP) firstFilter else firstCard
                row === filters -> if (direction == View.FOCUS_UP) field else firstPill ?: firstCard
                else -> if (direction == View.FOCUS_DOWN) firstFilter else null
            } ?: focused
        }
    }

    // screen: docs/screens/tv-search.screen.md#behaviours
    /** The nearest card that lies wholly past this one, preferring the one it overlaps most. */
    private fun neighbour(from: View, direction: Int): View? {
        fun shared(a0: Int, a1: Int, b0: Int, b1: Int) = minOf(a1, b1) - maxOf(a0, b0)
        val cards = List(grid.childCount, grid::getChildAt).filter { it !== from }
        val across = { card: View -> shared(from.left, from.right, card.left, card.right) }
        val along = { card: View -> shared(from.top, from.bottom, card.top, card.bottom) }
        return when (direction) {
            View.FOCUS_DOWN -> cards.filter { it.top >= from.bottom }
                .minWithOrNull(compareBy<View> { across(it) <= 0 }.thenBy { it.top }.thenByDescending(across))
            View.FOCUS_UP -> cards.filter { it.bottom <= from.top }
                .minWithOrNull(compareBy<View> { across(it) <= 0 }.thenByDescending { it.bottom }.thenByDescending(across))
            View.FOCUS_RIGHT -> cards.filter { it.left >= from.right && along(it) > 0 }
                .minWithOrNull(compareBy<View> { it.left }.thenByDescending(along))
            View.FOCUS_LEFT -> cards.filter { it.right <= from.left && along(it) > 0 }
                .minWithOrNull(compareBy<View> { -it.right }.thenByDescending(along))
            else -> null
        }
    }

    private fun inside(view: View, group: ViewGroup): Boolean {
        var parent = view.parent
        while (parent != null) {
            if (parent === group) return true
            parent = parent.parent
        }
        return false
    }

    private fun pill(radius: Float, fill: Int, rim: Int, width: Float) = GradientDrawable().apply {
        cornerRadius = radius
        setColor(fill)
        setStroke(dp(width), rim)
    }

    /** A quiet surface that inverts on focus, matching the navigation controls. */
    private fun control(radius: Float) = StateListDrawable().apply {
        addState(intArrayOf(android.R.attr.state_focused), pill(radius, color(R.color.selected), color(R.color.selected), 1f))
        addState(intArrayOf(), pill(radius, color(R.color.surface), color(R.color.sheet_glint), 1f))
    }

    private fun labelColors() = android.content.res.ColorStateList(
        arrayOf(intArrayOf(android.R.attr.state_focused), intArrayOf()),
        intArrayOf(color(R.color.on_selected), color(R.color.foreground))
    )

    private fun build(scale: Float, glass: Boolean): FocusTrap {
        density = host.resources.displayMetrics.density * scale
        val root = FocusTrap(host)
        root.setBackgroundColor(color(R.color.search_scrim))
        root.isClickable = true
        val panel = LinearLayout(host).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundResource(if (glass) R.drawable.sheet else R.drawable.sheet_solid)
            setPadding(dp(26f), dp(24f), dp(26f), 0)
            clipToOutline = true
        }
        root.addView(panel, FrameLayout.LayoutParams(-1, -1).apply { setMargins(dp(88f), dp(52f), dp(88f), dp(52f)) })

        val header = LinearLayout(host).apply { gravity = Gravity.CENTER_VERTICAL }
        field = EditText(host).apply {
            setSingleLine()
            hint = host.getString(R.string.find_hint)
            setHintTextColor(color(R.color.credit))
            setTextColor(color(R.color.foreground))
            textSize = 17f
            fontVariationSettings = WEIGHT_TITLE
            filters = arrayOf(InputFilter.LengthFilter(256))
            setSelectAllOnFocus(true)
            imeOptions = EditorInfo.IME_ACTION_SEARCH or EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING
            background = StateListDrawable().apply {
                addState(intArrayOf(android.R.attr.state_focused), pill(dp(24f).toFloat(), color(R.color.surface), color(R.color.selected), 2f))
                addState(intArrayOf(), pill(dp(24f).toFloat(), color(R.color.surface), color(R.color.sheet_glint), 1f))
            }
            val icon = host.getDrawable(R.drawable.vision_icon_search)?.mutate()
            icon?.setTint(color(R.color.credit))
            icon?.setBounds(0, 0, dp(20f), dp(20f))
            setCompoundDrawablesRelative(icon, null, null, null)
            compoundDrawablePadding = dp(12f)
            setPaddingRelative(dp(18f), 0, dp(18f), 0)
            highlightColor = color(R.color.sheet_glint)
            setOnEditorActionListener { _, action, event ->
                val confirmed = action == EditorInfo.IME_ACTION_SEARCH ||
                    (action == EditorInfo.IME_NULL && event?.action == KeyEvent.ACTION_DOWN)
                if (confirmed && text.isNotBlank()) {
                    keyboard(false)
                    submit(text.toString().trim())
                }
                confirmed
            }
        }
        progress = TextView(host).apply {
            text = host.getString(R.string.find_pending)
            textSize = 13f
            setTextColor(color(R.color.credit))
            accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
            visibility = View.GONE
        }
        // The note sits inside the field, so services still answering never move the grid.
        header.addView(FrameLayout(host).apply {
            addView(field, -1, -1)
            addView(progress, FrameLayout.LayoutParams(-2, -2, Gravity.END or Gravity.CENTER_VERTICAL).apply { marginEnd = dp(18f) })
        }, LinearLayout.LayoutParams(0, dp(48f), 1f))
        close = Button(host).apply {
            text = host.getString(R.string.find_close)
            isAllCaps = false
            textSize = 16f
            fontVariationSettings = WEIGHT_TITLE
            setTextColor(labelColors())
            background = control(dp(24f).toFloat())
            stateListAnimator = null
            minWidth = 0
            minimumWidth = 0
            setPadding(dp(22f), 0, dp(22f), 0)
            setOnClickListener { leave() }
        }
        header.addView(close, LinearLayout.LayoutParams(-2, dp(48f)).apply { marginStart = dp(12f) })
        panel.addView(header, -1, -2)

        filters = LinearLayout(host).apply { gravity = Gravity.CENTER_VERTICAL }
        chips.clear()
        menus.clear()
        panel.addView(HorizontalScrollView(host).apply {
            isSmoothScrollingEnabled = motion
            isHorizontalScrollBarEnabled = false
            clipToPadding = false
            isHorizontalFadingEdgeEnabled = true
            setFadingEdgeLength(dp(28f))
            addView(filters, -2, -2)
        }, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(14f) })

        pills = LinearLayout(host).apply { gravity = Gravity.CENTER_VERTICAL }
        pillRow = HorizontalScrollView(host).apply {
            isSmoothScrollingEnabled = motion
            isHorizontalScrollBarEnabled = false
            clipToPadding = false
            isHorizontalFadingEdgeEnabled = true
            setFadingEdgeLength(dp(28f))
            addView(pills, -2, -2)
            visibility = View.GONE
        }
        panel.addView(pillRow, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10f) })

        panel.addView(View(host).apply { setBackgroundColor(color(R.color.sheet_glint)) },
            LinearLayout.LayoutParams(-1, dp(1f)).apply { topMargin = dp(16f) })

        val status = LinearLayout(host).apply { gravity = Gravity.CENTER_VERTICAL }
        feedback = TextView(host).apply {
            textSize = 15f
            setTextColor(color(R.color.credit))
            fontVariationSettings = WEIGHT_TITLE
            accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
        }
        status.addView(feedback, LinearLayout.LayoutParams(-2, -2))
        again = Button(host).apply {
            text = host.getString(R.string.retry)
            isAllCaps = false
            textSize = 14f
            fontVariationSettings = WEIGHT_TITLE
            setTextColor(labelColors())
            background = control(dp(18f).toFloat())
            stateListAnimator = null
            minWidth = 0
            minimumWidth = 0
            minHeight = 0
            minimumHeight = 0
            setPadding(dp(16f), 0, dp(16f), 0)
            visibility = View.GONE
            setOnClickListener { retry() }
        }
        status.addView(again, LinearLayout.LayoutParams(-2, dp(36f)).apply { marginStart = dp(14f) })
        status.visibility = View.GONE
        panel.addView(status, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(16f) })

        grid = MasonryLayout(host, dp(14f)).apply {
            addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ -> updateArtwork() }
            setPadding(dp(6f), dp(18f), dp(6f), dp(28f))
            clipChildren = false
            clipToPadding = false
        }
        scroll = ScrollView(host).apply {
            setOnScrollChangeListener { _, _, _, _, _ -> updateArtwork() }
            isSmoothScrollingEnabled = motion
            isVerticalScrollBarEnabled = false
            clipToPadding = false
            isVerticalFadingEdgeEnabled = true
            setFadingEdgeLength(dp(20f))
            isFillViewport = true
            addView(grid, -1, -2)
        }
        panel.addView(scroll, LinearLayout.LayoutParams(-1, 0, 1f).apply { setMargins(-dp(6f), 0, -dp(6f), 0) })
        return root
    }

    private fun keyboard(show: Boolean) {
        val input = host.getSystemService(InputMethodManager::class.java)
        if (show) input.showSoftInput(field, 0) else input.hideSoftInputFromWindow(field.windowToken, 0)
    }

    /** Present an empty panel focused on the field. A rebuilt layer follows a scale or surface change. */
    fun show(parent: ViewGroup, scale: Float, glass: Boolean, animate: Boolean) {
        layer?.let { parent.removeView(it) }
        cards.values.forEach { it.artwork(false) }
        cards.clear()
        opened = null
        lastFocus = null
        motion = animate
        val root = build(scale, glass)
        layer = root
        parent.addView(root, -1, -1)
        root.alpha = 0f
        val panel = root.getChildAt(0)
        if (animate) panel.translationY = dp(10f).toFloat()
        root.animate().alpha(1f).setDuration(200).setInterpolator(ease).start()
        panel.animate().translationY(0f).setDuration(240).setInterpolator(ease).start()
        field.requestFocus()
    }

    /** Leave faster than the panel arrived. */
    fun hide() {
        val root = layer ?: return
        layer = null
        dropdown?.dismiss()
        val departing = grid
        val fading = cards.values.toList()
        cards.clear()
        opened = null
        lastFocus = null
        keyboard(false)
        root.animate().cancel()
        root.animate().alpha(0f).setDuration(130).setInterpolator(ease)
            .withEndAction {
                (root.parent as? ViewGroup)?.removeView(root)
                fading.forEach { it.artwork(false) }
                departing.removeAllViews()
            }.start()
    }

    fun term(text: String) {
        if (layer == null || field.text.toString() == text) return
        field.setText(text)
        field.setSelection(text.length)
    }

    // screen: docs/screens/tv-search.screen.md#view
    fun recents(terms: List<String>) {
        if (layer == null) return
        val focused = pills.focusedChild != null
        pills.removeAllViews()
        pillRow.visibility = if (terms.isEmpty()) View.GONE else View.VISIBLE
        terms.forEachIndexed { index, term ->
            val chip = Button(host).apply {
                text = term
                isAllCaps = false
                textSize = 14f
                fontVariationSettings = WEIGHT_TITLE
                setTextColor(labelColors())
                background = control(dp(18f).toFloat())
                stateListAnimator = null
                minWidth = 0
                minimumWidth = 0
                minHeight = 0
                minimumHeight = 0
                maxLines = 1
                ellipsize = TextUtils.TruncateAt.END
                maxWidth = dp(260f)
                setPadding(dp(16f), 0, dp(16f), 0)
                setOnClickListener {
                    term(term)
                    submit(term)
                }
            }
            pills.addView(chip, LinearLayout.LayoutParams(-2, dp(36f)).apply { if (index > 0) marginStart = dp(8f) })
        }
        pillRow.scrollTo(0, 0)
        if (focused) (pills.getChildAt(0) ?: field).requestFocus()
    }

    // screen: docs/screens/tv-search.screen.md#filters
    /** Show one dropdown per filter that has choices. A filter keeps its control, so focus and an open list survive. */
    fun filters(list: List<FilterMenu>) {
        if (layer == null) return
        val shown = list.filter { it.choices.isNotEmpty() }
        menus.clear()
        for (menu in shown) menus[menu.id] = menu
        if (chips.keys.toList() != shown.map(FilterMenu::id)) {
            val held = chips.entries.firstOrNull { it.value.hasFocus() }?.key
            val kept = shown.associate { it.id to (chips[it.id] ?: chip(it.id)) }
            root().descendantFocusability = ViewGroup.FOCUS_BLOCK_DESCENDANTS
            filters.removeAllViews()
            chips.clear()
            chips.putAll(kept)
            kept.values.forEachIndexed { index, view ->
                filters.addView(view, LinearLayout.LayoutParams(-2, dp(36f)).apply { if (index > 0) marginStart = dp(8f) })
            }
            root().descendantFocusability = ViewGroup.FOCUS_AFTER_DESCENDANTS
            if (held != null) {
                if (held !in chips) dropdown?.dismiss()
                (chips[held] ?: field).requestFocus()
            }
        }
        for (menu in shown) {
            val chip = chips.getValue(menu.id)
            val count = menu.chosen.size
            chip.text = if (count == 0) menu.label else menu.label + "\u2002" + count
            chip.contentDescription = listOf(menu.label).plus(menu.choices.filter { it.first in menu.chosen }.map { it.second }).joinToString(", ")
            // A set filter keeps a bright rim, so it reads as on without focus.
            chip.background = StateListDrawable().apply {
                addState(intArrayOf(android.R.attr.state_focused), pill(dp(18f).toFloat(), color(R.color.selected), color(R.color.selected), 1f))
                addState(intArrayOf(), pill(dp(18f).toFloat(), color(R.color.surface),
                    color(if (count == 0) R.color.sheet_glint else R.color.selected), if (count == 0) 1f else 1.5f))
            }
        }
    }

    private fun chip(id: String) = Button(host).apply {
        isAllCaps = false
        textSize = 14f
        fontVariationSettings = WEIGHT_TITLE
        setTextColor(labelColors())
        stateListAnimator = null
        minWidth = 0
        minimumWidth = 0
        minHeight = 0
        minimumHeight = 0
        maxLines = 1
        val chevron = host.getDrawable(R.drawable.search_chevron)?.mutate()
        chevron?.setBounds(0, 0, dp(14f), dp(14f))
        setCompoundDrawablesRelative(null, null, chevron, null)
        compoundDrawableTintList = labelColors()
        compoundDrawablePadding = dp(6f)
        setPadding(dp(16f), 0, dp(12f), 0)
        setOnClickListener { unfold(id, it) }
    }

    // screen: docs/screens/tv-search.screen.md#filters
    /** A list under its filter. Each choice toggles in place and narrows the results at once. Back folds it. */
    private fun unfold(id: String, anchor: View) {
        val menu = menus[id] ?: return
        var chosen = menu.chosen
        val check = dp(16f)
        val rows = ArrayList<Pair<String?, TextView>>()
        fun on(key: String?) = if (key == null) chosen.isEmpty() else key in chosen
        fun mark() = rows.forEach { (key, row) ->
            val tick = if (on(key)) host.getDrawable(R.drawable.vision_icon_check)?.mutate() else ColorDrawable(0)
            tick?.setBounds(0, 0, check, check)
            row.setCompoundDrawablesRelative(tick, null, null, null)
        }
        val list = LinearLayout(host).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(6f), dp(6f), dp(6f), dp(6f))
        }
        for ((key, label) in listOf<Pair<String?, String>>(null to host.getString(R.string.find_all)) + menu.choices) {
            val row = TextView(host).apply {
                text = label
                textSize = 14f
                fontVariationSettings = WEIGHT_TITLE
                setTextColor(labelColors())
                compoundDrawableTintList = labelColors()
                compoundDrawablePadding = dp(10f)
                gravity = Gravity.CENTER_VERTICAL
                maxLines = 1
                ellipsize = TextUtils.TruncateAt.END
                isFocusable = true
                isClickable = true
                setPadding(dp(12f), 0, dp(16f), 0)
                background = StateListDrawable().apply {
                    addState(intArrayOf(android.R.attr.state_focused), pill(dp(10f).toFloat(), color(R.color.selected), 0, 0f))
                    addState(intArrayOf(), ColorDrawable(0))
                }
                accessibilityDelegate = object : View.AccessibilityDelegate() {
                    override fun onInitializeAccessibilityNodeInfo(view: View, info: AccessibilityNodeInfo) {
                        super.onInitializeAccessibilityNodeInfo(view, info)
                        info.isCheckable = true
                        info.isChecked = on(key)
                    }
                }
                setOnClickListener {
                    chosen = if (key == null) emptySet() else if (key in chosen) chosen - key else chosen + key
                    mark()
                    pick(id, chosen)
                }
            }
            rows += key to row
            list.addView(row, LinearLayout.LayoutParams(-1, dp(40f)))
        }
        mark()
        val width = maxOf(anchor.width, dp(248f))
        list.measure(View.MeasureSpec.makeMeasureSpec(width, View.MeasureSpec.EXACTLY), View.MeasureSpec.UNSPECIFIED)
        val sheet = ScrollView(host).apply {
            isSmoothScrollingEnabled = motion
            isVerticalScrollBarEnabled = false
            background = pill(dp(16f).toFloat(), color(R.color.surface), color(R.color.sheet_glint), 1f)
            clipToOutline = true
            addView(list, -1, -2)
        }
        dropdown?.dismiss()
        // The list stays under its filter and scrolls when the screen ends first.
        val place = IntArray(2).also(anchor::getLocationInWindow)
        val room = root().height - place[1] - anchor.height - dp(30f)
        dropdown = PopupWindow(sheet, width, minOf(list.measuredHeight, room), true).apply {
            elevation = dp(14f).toFloat()
            if (!motion) animationStyle = 0
            setOnDismissListener { dropdown = null }
            showAsDropDown(anchor, 0, dp(6f))
        }
        (rows.firstOrNull { it.first != null && on(it.first) } ?: rows.first()).second.requestFocus()
    }

    private fun card(hit: SearchHit): ResultCard {
        val radius = dp(if (hit.frame == Frame.POSTER) 10f else 9f).toFloat()
        val frame = ArtFrame(host, hit.frame.ratio)
        val image = ImageView(host).apply {
            scaleType = if (hit.frame == Frame.LOGO) ImageView.ScaleType.FIT_CENTER else ImageView.ScaleType.CENTER_CROP
            if (hit.frame == Frame.LOGO) setPadding(dp(28f), dp(28f), dp(28f), dp(28f))
        }
        // An initial stands in until artwork arrives, and for results that have none.
        frame.addView(TextView(host).apply {
            text = hit.title.trim().take(1).uppercase()
            textSize = 30f
            fontVariationSettings = WEIGHT_TITLE
            setTextColor(color(R.color.credit))
            alpha = 0.45f
            gravity = Gravity.CENTER
            importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            setBackgroundColor(color(R.color.surface))
        }, -1, -1)
        frame.addView(image, -1, -1)
        frame.clipToOutline = true
        frame.outlineProvider = object : ViewOutlineProvider() {
            override fun getOutline(view: View, outline: Outline) {
                if (hit.frame == Frame.ROUND) outline.setOval(0, 0, view.width, view.height)
                else outline.setRoundRect(0, 0, view.width, view.height, radius)
            }
        }
        fun plate(text: String, fill: Int, ink: Int, gravity: Int) = TextView(host).apply {
            this.text = text
            textSize = 10f
            fontVariationSettings = WEIGHT_LABEL
            setTextColor(ink)
            background = pill(dp(5f).toFloat(), fill, 0, 0f)
            setPadding(dp(5f), dp(1f), dp(5f), dp(2f))
            maxLines = 1
            frame.addView(this, FrameLayout.LayoutParams(-2, -2, gravity).apply { setMargins(dp(5f), dp(5f), dp(5f), dp(5f)) })
        }
        val live = hit.origin == Origin.LIVE
        val origin = host.getString(when (hit.origin) {
            Origin.LIBRARY -> R.string.library
            Origin.TV -> R.string.live_tv
            Origin.LIVE -> R.string.live
            Origin.VIDEOS -> R.string.find_origin_video
        })
        if (hit.frame != Frame.ROUND) {
            plate(origin, if (live) color(R.color.live_plate) else color(R.color.duration_ink),
                color(R.color.foreground), Gravity.TOP or Gravity.START)
            hit.mark?.let { plate(it, color(R.color.duration_ink), color(R.color.foreground), Gravity.BOTTOM or Gravity.END) }
        }
        // The ring sits on the artwork so it follows the poster, frame or avatar shape.
        val ring = View(host).apply {
            background = GradientDrawable().apply {
                if (hit.frame == Frame.ROUND) shape = GradientDrawable.OVAL else cornerRadius = radius
                setStroke(dp(2.5f), color(R.color.selected))
            }
            alpha = 0f
        }
        frame.addView(ring, -1, -1)

        val title = TextView(host).apply {
            text = hit.title
            textSize = 14f
            fontVariationSettings = WEIGHT_TITLE
            setTextColor(color(R.color.foreground))
            maxLines = 2
            ellipsize = TextUtils.TruncateAt.END
            setLineSpacing(0f, 1.08f)
            if (hit.frame == Frame.ROUND) gravity = Gravity.CENTER_HORIZONTAL
        }
        // One line per context field, so a long channel name never pushes the next field out.
        val fields = hit.context.lines().filter(String::isNotBlank)
        val context = fields.map { field ->
            TextView(host).apply {
                text = field
                textSize = 12.5f
                typeface = Typeface.create(title.typeface, Typeface.NORMAL)
                setTextColor(color(R.color.credit))
                maxLines = 1
                ellipsize = TextUtils.TruncateAt.END
                if (hit.frame == Frame.ROUND) gravity = Gravity.CENTER_HORIZONTAL
            }
        }
        val box = ResultCard(image).apply {
            orientation = LinearLayout.VERTICAL
            tag = hit
            isFocusable = true
            isClickable = true
            clipChildren = false
            contentDescription = listOf(origin.takeIf { hit.frame != Frame.ROUND }.orEmpty(), hit.title, hit.context.replace("\n", ", "))
                .filter(String::isNotBlank).joinToString(", ")
            // An avatar stays smaller than artwork so a channel never outweighs the titles around it.
            val inset = if (hit.frame == Frame.ROUND) dp(22f) else 0
            addView(frame, LinearLayout.LayoutParams(-1, -2).apply { setMargins(inset, inset / 3, inset, 0) })
            addView(title, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8f) })
            context.forEachIndexed { line, view -> addView(view, LinearLayout.LayoutParams(-1, -2).apply { if (line == 0) topMargin = dp(2f) }) }
            setPadding(0, 0, 0, dp(6f))
            setOnClickListener {
                opened = it
                open(it.tag as SearchHit)
            }
            setOnFocusChangeListener { view, focused ->
                if (focused) {
                    lastFocus = view
                    if (grid.indexOfChild(view) >= grid.childCount - 3 * COLUMNS) nearEnd()
                }
                ring.animate().cancel()
                ring.alpha = if (focused) 1f else 0f
                val size = if (focused && motion) 1.03f else 1f
                frame.animate().scaleX(size).scaleY(size).setDuration(if (focused) 140 else 100).setInterpolator(ease).start()
            }
        }
        return box
    }

    // screen: docs/screens/tv-search.screen.md#lifecycle
    /** Replace the grid in rank order. Cards already shown keep their view, artwork and focus. */
    fun results(hits: List<SearchHit>, message: String?, canRetry: Boolean, pending: Boolean) {
        if (layer == null) return
        progress.visibility = if (pending) View.VISIBLE else View.GONE
        val held = (grid.focusedChild?.tag as? SearchHit)?.key
        val retryFocused = again.hasFocus()
        val kept = hits.associate { hit ->
            val existing = cards[hit.key]?.takeIf { (it.tag as SearchHit).let { old -> old.frame == hit.frame && old.title == hit.title && old.context == hit.context && old.mark == hit.mark } }
            hit.key to (existing?.also { it.tag = hit } ?: card(hit))
        }
        for ((key, view) in cards) if (kept[key] !== view) view.artwork(false)
        cards.clear()
        cards.putAll(kept)
        root().descendantFocusability = ViewGroup.FOCUS_BLOCK_DESCENDANTS
        grid.removeAllViews()
        for (hit in hits) grid.addView(kept.getValue(hit.key))
        root().descendantFocusability = ViewGroup.FOCUS_AFTER_DESCENDANTS
        feedback.text = message.orEmpty()
        again.visibility = if (canRetry) View.VISIBLE else View.GONE
        (feedback.parent as View).visibility = if (message == null && !canRetry) View.GONE else View.VISIBLE
        val target = when {
            held != null && following -> grid.getChildAt(0) ?: field
            held != null -> kept[held] ?: grid.getChildAt(0) ?: field
            retryFocused && !canRetry -> grid.getChildAt(0) ?: field
            root().findFocus() == null -> field
            else -> null
        }
        target?.requestFocus()
        if (held == null && hits.isEmpty() || held != null && following) scroll.scrollTo(0, 0)
    }

    private fun root() = layer as FocusTrap

    /** Move into the first result after an explicit submission, once something has arrived. */
    fun enterResults() {
        if (layer == null || grid.childCount == 0) return
        if (field.hasFocus() || pills.focusedChild != null) {
            scroll.scrollTo(0, 0)
            grid.getChildAt(0).requestFocus()
            following = true
        }
    }

    fun focusHit(key: String) {
        cards[key]?.requestFocus()
    }

    /** Give focus back after playback, a station or a dialog covered the panel. */
    fun resume() {
        val root = layer ?: return
        val origin = opened?.takeIf { it.isAttachedToWindow }
        opened = null
        if (origin != null) origin.requestFocus()
        else if (root.findFocus() == null) (lastFocus?.takeIf { it.isAttachedToWindow } ?: field).requestFocus()
    }

    // screen: docs/screens/tv-search.screen.md#behaviours
    /** Returns null for keys the view hierarchy should handle. */
    fun key(event: KeyEvent): Boolean? {
        val root = layer ?: return null
        if (root.findFocus() == null) resume()
        if (event.action == KeyEvent.ACTION_DOWN) {
            opened = null
            following = false
        }
        return when (event.keyCode) {
            KeyEvent.KEYCODE_BACK -> {
                // Playback and dialogs close on the press, so only a press seen here may act on release.
                if (event.action == KeyEvent.ACTION_DOWN) backArmed = true
                else if (event.action == KeyEvent.ACTION_UP && !event.isCanceled && backArmed) {
                    backArmed = false
                    if (scoped) leave()
                    else if (grid.focusedChild != null || again.hasFocus()) {
                        if (motion) scroll.smoothScrollTo(0, 0) else scroll.scrollTo(0, 0)
                        field.requestFocus()
                    } else leave()
                }
                true
            }
            KeyEvent.KEYCODE_SEARCH -> {
                if (event.action == KeyEvent.ACTION_DOWN) {
                    field.requestFocus()
                    keyboard(true)
                }
                true
            }
            else -> null
        }
    }
}
