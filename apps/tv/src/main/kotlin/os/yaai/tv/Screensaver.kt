package os.yaai.tv

import android.animation.ValueAnimator
import android.app.Activity
import android.content.Context
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.provider.Settings
import android.view.Gravity
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView

// screen: docs/screens/tv-screensaver.screen.md#view
internal class SaverRotation(private val restartTimer: (Long) -> Unit) {
    private val timeout = 60_000L
    init { restartTimer(timeout) }

    private var first = true
    var position = 0
        private set

    fun update(stalled: Boolean = false) {
        if (stalled || !first) position = (position + 1) % 4
        first = false
        restartTimer(timeout)
    }
}

// screen: docs/screens/tv-screensaver.screen.md#view
@android.annotation.SuppressLint("RtlHardcoded") // The clock visits physical corners in the same order in every locale.
private class SaverOverlay(view: View, private val moving: Boolean) {
    private val clock = view.findViewById<View>(R.id.saver_clock)
    private val details = view.findViewById<LinearLayout>(R.id.saver_details)
    private val credit = view.findViewById<TextView>(R.id.saver_credit)
    private val corners = intArrayOf(
        Gravity.TOP or Gravity.RIGHT, Gravity.TOP or Gravity.LEFT,
        Gravity.BOTTOM or Gravity.LEFT, Gravity.BOTTOM or Gravity.RIGHT,
    )
    private val opacity = clock.alpha
    private var fade: ValueAnimator? = null
    private val stalled = Runnable { advance(stalled = true, attribution = credit.text) }
    private val rotation = SaverRotation { delay ->
        clock.removeCallbacks(stalled)
        clock.postDelayed(stalled, delay)
    }

    init {
        place(0)
        clock.addOnAttachStateChangeListener(object : View.OnAttachStateChangeListener {
            override fun onViewAttachedToWindow(view: View) = Unit
            override fun onViewDetachedFromWindow(view: View) {
                clock.removeCallbacks(stalled)
                fade?.cancel()
            }
        })
        clock.addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ -> reserveClockSpace() }
    }

    fun present(attribution: String?) {
        advance(stalled = false, attribution = attribution)
    }

    // screen: docs/screens/tv-screensaver.screen.md#behaviours
    private fun advance(stalled: Boolean, attribution: CharSequence?) {
        val previous = rotation.position
        rotation.update(stalled)
        val position = rotation.position
        fun replace() {
            credit.text = attribution
            credit.visibility = if (attribution.isNullOrEmpty()) View.GONE else View.VISIBLE
            place(position)
        }
        fade?.cancel()
        if (!moving || previous == position || !ValueAnimator.areAnimatorsEnabled()) {
            replace()
            setOpacity(opacity)
            return
        }
        // One timeline keeps both corners and the credit in sync, even across a dropped frame.
        var swapped = false
        fade = ValueAnimator.ofFloat(clock.alpha, 0f, opacity).apply {
            duration = DISSOLVE_MS
            addUpdateListener { animation ->
                if (!swapped && animation.animatedFraction >= .5f) {
                    setOpacity(if (animation.animatedFraction == 1f) opacity else 0f)
                    replace()
                    swapped = true
                } else {
                    setOpacity(animation.animatedValue as Float)
                }
            }
            start()
        }
    }

    private fun setOpacity(alpha: Float) {
        clock.alpha = alpha
        details.alpha = alpha
    }

    private fun place(position: Int) {
        val corner = corners[position]
        clock.layoutParams = (clock.layoutParams as FrameLayout.LayoutParams).apply { gravity = corner }
        details.gravity = if (position % 2 == 0) Gravity.RIGHT else Gravity.LEFT
        credit.gravity = if (corner == (Gravity.BOTTOM or Gravity.LEFT)) Gravity.RIGHT else Gravity.LEFT
        reserveClockSpace()
    }

    private fun reserveClockSpace() {
        val params = clock.layoutParams as FrameLayout.LayoutParams
        val gap = clock.width + params.leftMargin
        val left = params.gravity == (Gravity.BOTTOM or Gravity.LEFT)
        val right = params.gravity == (Gravity.BOTTOM or Gravity.RIGHT)
        details.setPadding(if (left) gap else 0, 0, if (right) gap else 0, 0)
    }
}

// screen: docs/screens/tv-screensaver.screen.md#lifecycle
internal data class IdleMedia(val title: CharSequence, val music: Boolean, val paused: Boolean) {
    val blocksSaver get() = !music && !paused
}

private const val DIM_MS = 10_000L
private const val CHECK_MS = 1_000L
private const val DIM_ALPHA = .78f

// screen: docs/screens/tv-screensaver.screen.md#lifecycle
internal fun restoreSaver(home: Boolean, savedBoot: Int, boot: Int) =
    home && boot >= 0 && savedBoot == boot

// screen: docs/screens/tv-screensaver.screen.md
internal class Screensaver(
    private val host: Activity,
    private val motion: () -> Boolean,
    private val primary: () -> Int = { host.viewerPrimary() },
    private val media: () -> IdleMedia?
) {
    private val preferences by lazy { host.getSharedPreferences("screensaver", Context.MODE_PRIVATE) }
    private val boot by lazy { Settings.Global.getInt(host.contentResolver, Settings.Global.BOOT_COUNT, -1) }

    // A foreground kill need not deliver onSaveInstanceState. Never persist a viewer or media identity.
    fun interrupted(home: Boolean): Boolean {
        val saved = preferences.getInt("visibleBoot", -1)
        if (saved < 0) return false
        // Consume the marker even if this launch loses focus before it can display a frame.
        preferences.edit().remove("visibleBoot").apply()
        return restoreSaver(home, saved, boot)
    }

    val delays = listOf(0, 1, 2, 5, 10, 15)
    var minutes: Int
        get() = preferences.getInt("minutes", 0).takeIf { it in delays } ?: 0
        set(value) { preferences.edit().putInt("minutes", value).apply(); reset() }
    var dim: Boolean
        get() = preferences.getBoolean("dim", true)
        set(value) { preferences.edit().putBoolean("dim", value).apply(); reset() }

    val visible get() = scene != null
    var onVisibilityChanged: () -> Unit = {}

    private val handler = Handler(Looper.getMainLooper())
    var focused = false
        private set
    private var since = 0L
    private var shade: View? = null
    private var scene: View? = null
    private var wakeKey: Int? = null
    private var wakeTouch = false
    private var shown: IdleMedia? = null
    private val tick = object : Runnable {
        override fun run() {
            val now = SystemClock.uptimeMillis()
            val current = media()
            if (current?.blocksSaver == true) {
                since = now
                clear()
            } else if (scene != null) {
                describe(current)
            } else {
                val remaining = minutes * 60_000L - (now - since)
                if (remaining <= 0) show(current)
                else if (dim && remaining <= DIM_MS && shade == null) {
                    shade = View(host).apply {
                        setBackgroundColor(android.graphics.Color.BLACK)
                        alpha = 0f
                        host.addContentView(this, ViewGroup.LayoutParams(-1, -1))
                        if (motion()) animate().alpha(DIM_ALPHA).setDuration(remaining).start()
                        else alpha = DIM_ALPHA
                    }
                }
            }
            if (focused && (scene != null || minutes > 0)) handler.postDelayed(this, CHECK_MS)
        }
    }

    fun focus(value: Boolean) {
        if (focused && value) return
        focused = value
        wakeKey = null
        wakeTouch = false
        reset()
    }

    fun reset() {
        clear()
        since = SystemClock.uptimeMillis()
        handler.removeCallbacks(tick)
        if (focused && minutes > 0) handler.postDelayed(tick, CHECK_MS)
    }

    fun key(event: KeyEvent): Boolean {
        if (event.keyCode == wakeKey && (event.action == KeyEvent.ACTION_UP || event.repeatCount > 0)) {
            if (event.action == KeyEvent.ACTION_UP) wakeKey = null
            return true
        }
        if (event.action != KeyEvent.ACTION_DOWN) return false
        wakeKey = event.keyCode.takeIf { scene != null }
        reset()
        return wakeKey != null
    }

    fun touch(event: MotionEvent): Boolean {
        if (event.actionMasked == MotionEvent.ACTION_DOWN) {
            wakeTouch = scene != null
            reset()
        }
        return wakeTouch
    }

    fun pointer(): Boolean {
        val visible = scene != null
        reset()
        return visible
    }

    fun preview() {
        reset()
        show(media())
        if (focused && minutes == 0) handler.postDelayed(tick, CHECK_MS)
    }

    private fun show(current: IdleMedia?) {
        val parent = host.findViewById<ViewGroup>(android.R.id.content)
        val view = host.layoutInflater.inflate(R.layout.screensaver, parent, false)
        view.keepScreenOn = true
        if (boot >= 0) preferences.edit().putInt("visibleBoot", boot).apply()
        scene = view
        onVisibilityChanged()
        parent.addView(view)
        val moving = motion() && ValueAnimator.areAnimatorsEnabled()
        if (moving) {
            view.alpha = 0f
            view.animate().alpha(1f).setDuration(host.resources.getInteger(R.integer.collection_slide).toLong()).start()
        }
        val background = view.findViewById<OrbitPhotos>(R.id.orbit)
        background.primary = primary()
        background.onPresented = SaverOverlay(view, moving)::present
        background.start(moving)
        describe(current)
    }

    private fun describe(current: IdleMedia?) {
        if (current == shown) return
        shown = current
        val view = scene ?: return
        view.findViewById<TextView>(R.id.saver_title).apply {
            text = current?.title
            visibility = if (current == null) View.GONE else View.VISIBLE
            setCompoundDrawablesRelativeWithIntrinsicBounds(
                if (current?.music == true) R.drawable.player_music_note else R.drawable.player_tv, 0, 0, 0)
        }
        view.findViewById<View>(R.id.saver_state).visibility =
            if (current?.paused == true) View.VISIBLE else View.GONE
    }

    private fun clear() {
        shade?.let(::remove)
        val wasVisible = visible
        scene?.let(::remove)
        shade = null
        scene = null
        shown = null
        if (wasVisible) {
            preferences.edit().remove("visibleBoot").apply()
            onVisibilityChanged()
        }
    }

    private fun remove(view: View) {
        view.animate().cancel()
        (view.parent as? ViewGroup)?.removeView(view)
    }
}
