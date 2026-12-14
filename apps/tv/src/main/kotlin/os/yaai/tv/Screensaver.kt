package os.yaai.tv

import android.app.Activity
import android.content.Context
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.widget.TextView

// screen: docs/screens/tv-screensaver.screen.md#lifecycle
internal data class IdleMedia(val title: CharSequence, val music: Boolean, val paused: Boolean) {
    val blocksSaver get() = !music && !paused
}

private const val DIM_MS = 10_000L
private const val CHECK_MS = 1_000L
private const val DIM_ALPHA = .78f

// screen: docs/screens/tv-screensaver.screen.md
internal class Screensaver(
    private val host: Activity,
    private val motion: () -> Boolean,
    private val media: () -> IdleMedia?
) {
    private val preferences by lazy { host.getSharedPreferences("screensaver", Context.MODE_PRIVATE) }
    val delays = listOf(0, 1, 2, 5, 10, 15)
    var minutes: Int
        get() = preferences.getInt("minutes", 0).takeIf { it in delays } ?: 0
        set(value) { preferences.edit().putInt("minutes", value).apply(); reset() }
    var dim: Boolean
        get() = preferences.getBoolean("dim", true)
        set(value) { preferences.edit().putBoolean("dim", value).apply(); reset() }

    var backdrop: Boolean
        get() = preferences.getBoolean("backdrop", false)
        set(value) { preferences.edit().putBoolean("backdrop", value).apply() }
    val visible get() = scene != null
    var onVisibilityChanged: () -> Unit = {}

    private val handler = Handler(Looper.getMainLooper())
    private var active = false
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
            if (active && (scene != null || minutes > 0)) handler.postDelayed(this, CHECK_MS)
        }
    }

    fun focus(value: Boolean) {
        active = value
        wakeKey = null
        wakeTouch = false
        reset()
    }

    private fun reset() {
        clear()
        since = SystemClock.uptimeMillis()
        handler.removeCallbacks(tick)
        if (active && minutes > 0) handler.postDelayed(tick, CHECK_MS)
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
        if (active && minutes == 0) handler.postDelayed(tick, CHECK_MS)
    }

    private fun show(current: IdleMedia?) {
        val parent = host.findViewById<ViewGroup>(android.R.id.content)
        val view = host.layoutInflater.inflate(R.layout.screensaver, parent, false)
        scene = view
        onVisibilityChanged()
        parent.addView(view)
        val moving = motion() && android.animation.ValueAnimator.areAnimatorsEnabled()
        if (moving) {
            view.alpha = 0f
            view.animate().alpha(1f).setDuration(host.resources.getInteger(R.integer.collection_slide).toLong()).start()
        }
        view.findViewById<OrbitPhotos>(R.id.orbit).start(moving)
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
        if (wasVisible) onVisibilityChanged()
    }

    private fun remove(view: View) {
        view.animate().cancel()
        (view.parent as? ViewGroup)?.removeView(view)
    }
}
