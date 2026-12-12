package os.yaai.tv

import android.app.Activity
import android.app.AlertDialog
import android.os.Handler
import android.os.Looper
import android.view.Gravity
import android.view.KeyEvent
import android.view.PointerIcon
import android.view.View
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView

// screen: docs/screens/tv-subtitle-controls.screen.md
// Steps apply on the next frame and never animate: they follow the remote (BP-MOTION, emil-interaction-details).
internal class SubtitlePanel(
    private val host: Activity,
    saved: SubtitleLook,
    offsetMs: Int?,
    private val scale: Float,
    private val onLook: (SubtitleLook) -> Unit,
    private val onTiming: (Int) -> Unit,
    private val store: (SubtitleLook) -> Unit
) {
    private var look = saved
    private var stored = saved
    private var offset = offsetMs ?: 0
    private val adjustable = offsetMs != null
    private val main = Handler(Looper.getMainLooper())
    private val flush = Runnable { persist() }
    private val density = host.resources.displayMetrics.density
    private val target = host.resources.getDimensionPixelSize(R.dimen.transport_min_target)
    private val locale = host.resources.configuration.locales[0]
    private val percent = android.icu.text.NumberFormat.getPercentInstance(locale)
    private val tenths = android.icu.text.NumberFormat.getNumberInstance(locale).apply {
        minimumFractionDigits = 1
        maximumFractionDigits = 1
    }
    private val column = LinearLayout(host).apply {
        orientation = LinearLayout.VERTICAL
        val pad = (12 * density).toInt()
        setPadding(pad, pad / 2, pad, pad)
    }
    private val rows = mutableListOf<() -> Unit>()
    private var first: View? = null
    private var timingRow: View? = null
    private var resetRow: TextView? = null

    init {
        column.addView(label(host.getString(R.string.subtitle_adjust), 18f).apply {
            importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_YES
            isAccessibilityHeading = true
        })
        stepper(R.string.subtitle_timing, adjustable, { if (adjustable) timingLabel(host, tenths, offset) else
            host.getString(R.string.subtitle_timing_fixed) },
            { dir -> adjustable && stepTiming(offset, dir, 0) != offset }) { dir, repeat ->
            setTiming(stepTiming(offset, dir, repeat))
        }.also { timingRow = it }
        if (adjustable) resetRow = action(R.string.subtitle_timing_reset) {
            if (offset != 0) {
                setTiming(0)
                timingRow?.requestFocus()
            }
        }
        stepper(R.string.subtitle_size, true, { percent.format(look.size / 100.0) }, { dir -> CAPTION_SIZES.indexOf(look.size) + dir in CAPTION_SIZES.indices }) { dir, _ ->
            val next = CAPTION_SIZES.getOrNull(CAPTION_SIZES.indexOf(look.size) + dir) ?: return@stepper
            setLook(look.copy(size = next))
        }
        stepper(R.string.subtitle_style, true, { host.getString(look.style.label) }, { true }) { dir, _ ->
            setLook(look.copy(style = CaptionStyle.entries.cycle(look.style, dir)))
        }
        stepper(R.string.subtitle_position, true, { host.getString(look.placement.label) }, { true }) { dir, _ ->
            setLook(look.copy(placement = CaptionPlacement.entries.cycle(look.placement, dir)))
        }
        refresh()
    }

    fun builder(): AlertDialog.Builder {
        val scroll = ScrollView(host).apply {
            accessibilityPaneTitle = host.getString(R.string.subtitle_adjust)
            isFocusable = false
            isSmoothScrollingEnabled = false
            addView(column)
        }
        return AlertDialog.Builder(host).setView(scroll)
    }

    /** Place the shown panel clear of the subtitle area and keep the picture undimmed. */
    fun attach(dialog: AlertDialog) {
        val window = dialog.window ?: return
        val metrics = host.resources.displayMetrics
        val captions = host.findViewById<View>(R.id.captions)
        // Reserve two lines at the largest size and lift, even before the viewer changes either.
        val line = captionTextSize(metrics.heightPixels, captions.top, CAPTION_SIZES.last())
        val bottom = metrics.heightPixels - captions.top
        val lift = (bottom - captions.top) * CaptionPlacement.RAISED.lift
        val available = bottom - lift - 2.6f * line
        window.clearFlags(android.view.WindowManager.LayoutParams.FLAG_DIM_BEHIND)
        window.attributes = window.attributes.apply {
            gravity = Gravity.TOP or Gravity.END
            x = (metrics.widthPixels * 0.05f).toInt()
            y = (metrics.heightPixels * 0.06f).toInt()
            width = (metrics.widthPixels * 0.44f * scale).toInt()
            height = (available.toInt() - y).coerceIn(target * 2, target * (column.childCount + 1))
            dimAmount = 0f
        }
        column.addOnAttachStateChangeListener(object : View.OnAttachStateChangeListener {
            override fun onViewAttachedToWindow(v: View) = Unit
            override fun onViewDetachedFromWindow(v: View) {
                main.removeCallbacks(flush)
                persist()
            }
        })
        first?.let { row -> row.post { row.requestFocusFromTouch() } }
    }

    private fun setTiming(value: Int) {
        if (value == offset) return
        offset = value
        onTiming(value)
        refresh()
    }

    private fun setLook(value: SubtitleLook) {
        if (value == look) return
        look = value
        onLook(value)
        refresh()
        main.removeCallbacks(flush)
        main.postDelayed(flush, STORE_DELAY_MS)
    }

    private fun persist() {
        if (look == stored) return
        stored = look
        store(look)
    }

    private fun refresh() {
        rows.forEach { it() }
        resetRow?.let { reset ->
            val active = offset != 0
            reset.isFocusable = active
            reset.available(active)
        }
    }

    private fun View.available(active: Boolean) {
        isEnabled = active
        isClickable = active
        alpha = if (active) 1f else DISABLED_ALPHA
        pointerIcon = if (active) PointerIcon.getSystemIcon(host, PointerIcon.TYPE_HAND) else null
    }

    private fun label(text: String = "", size: Float) = TextView(host).apply {
        this.text = text
        textSize = size * scale
        typeface = host.resources.getFont(R.font.allo)
        setTextColor(host.getColorStateList(R.color.label))
        isDuplicateParentStateEnabled = true
        importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
    }

    private fun row(): LinearLayout = LinearLayout(host).apply {
        orientation = LinearLayout.HORIZONTAL
        gravity = Gravity.CENTER_VERTICAL
        isFocusable = true
        setOnFocusChangeListener { view, focused -> view.isSelected = focused }
        setBackgroundResource(R.drawable.setting_row)
        val pad = (16 * density).toInt()
        setPaddingRelative(pad, 0, 0, 0)
        layoutParams = LinearLayout.LayoutParams(-1, -2).apply { topMargin = (6 * density).toInt() }
        accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
        column.addView(this)
    }

    private fun arrow(left: Boolean, click: () -> Unit) = ImageView(host).apply {
        setImageResource(R.drawable.disclosure)
        imageTintList = host.getColorStateList(R.color.setting_value)
        if (left) scaleX = -1f
        scaleType = ImageView.ScaleType.CENTER
        layoutParams = LinearLayout.LayoutParams(target, target)
        isFocusable = false
        isDuplicateParentStateEnabled = false
        importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
        setOnClickListener { click() }
    }

    // Physical Left and Right always mean earlier and later, smaller and larger, so the cluster stays left to right.
    private fun stepper(title: Int, enabled: Boolean, read: () -> String, can: (Int) -> Boolean,
                        step: (Int, Int) -> Unit): View {
        val row = row()
        val name = host.getString(title)
        row.addView(label(name, 18f), LinearLayout.LayoutParams(0, -2, 1f))
        val cluster = LinearLayout(host).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            layoutDirection = View.LAYOUT_DIRECTION_LTR
        }
        val value = label(size = 17f).apply {
            gravity = Gravity.CENTER
            fontFeatureSettings = "tnum"
            setTextColor(host.getColorStateList(R.color.setting_value))
        }
        val earlier = arrow(true) { if (enabled && can(-1)) step(-1, 0) }
        val later = arrow(false) { if (enabled && can(1)) step(1, 0) }
        cluster.addView(earlier)
        cluster.addView(value, LinearLayout.LayoutParams(0, -2, 1f))
        cluster.addView(later)
        row.addView(cluster, LinearLayout.LayoutParams(0, -2, 2.2f))
        if (!enabled) {
            row.alpha = DISABLED_ALPHA
            row.isEnabled = false
            row.isFocusable = false
        } else if (first == null) first = row
        row.setOnKeyListener { _, code, event ->
            val dir = when (code) {
                KeyEvent.KEYCODE_DPAD_LEFT -> -1
                KeyEvent.KEYCODE_DPAD_RIGHT -> 1
                else -> return@setOnKeyListener false
            }
            if (event.action == KeyEvent.ACTION_DOWN && enabled && can(dir)) step(dir, event.repeatCount)
            true
        }
        // The row is a single adjustable control. Its arrow images are pointer targets only.
        row.accessibilityDelegate = object : View.AccessibilityDelegate() {
            override fun onInitializeAccessibilityNodeInfo(host: View, info: AccessibilityNodeInfo) {
                super.onInitializeAccessibilityNodeInfo(host, info)
                info.className = android.widget.SeekBar::class.java.name
                if (enabled && can(-1)) info.addAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_SCROLL_BACKWARD)
                if (enabled && can(1)) info.addAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_SCROLL_FORWARD)
            }

            override fun performAccessibilityAction(host: View, action: Int, args: android.os.Bundle?): Boolean {
                val direction = when (action) {
                    AccessibilityNodeInfo.ACTION_SCROLL_BACKWARD -> -1
                    AccessibilityNodeInfo.ACTION_SCROLL_FORWARD -> 1
                    else -> return super.performAccessibilityAction(host, action, args)
                }
                if (!enabled || !can(direction)) return false
                step(direction, 0)
                return true
            }
        }
        rows += {
            val text = read()
            value.text = text
            earlier.available(enabled && can(-1))
            later.available(enabled && can(1))
            row.contentDescription = host.getString(R.string.setting_summary, name, text)
        }
        return row
    }

    private fun action(title: Int, activate: () -> Unit): TextView {
        val text = label(host.getString(title), 18f).apply {
            minimumHeight = target
            setOnFocusChangeListener { view, focused -> view.isSelected = focused }
            importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_YES
            isDuplicateParentStateEnabled = false
            setBackgroundResource(R.drawable.setting_row)
            val pad = (16 * density).toInt()
            setPadding(pad, (11 * density).toInt(), pad, (11 * density).toInt())
            layoutParams = LinearLayout.LayoutParams(-1, -2).apply { topMargin = (6 * density).toInt() }
            setOnClickListener { activate() }
        }
        column.addView(text)
        return text
    }

    private companion object {
        const val STORE_DELAY_MS = 800L
        const val DISABLED_ALPHA = 0.38f
    }
}

/** The neighbour of [current] in [direction], wrapping at both ends. */
internal fun <T> List<T>.cycle(current: T, direction: Int): T =
    this[Math.floorMod(indexOf(current) + direction, size)]
