package os.yaai.tv

import android.app.Activity
import android.os.SystemClock
import android.text.format.DateFormat
import android.view.Gravity
import android.view.KeyEvent
import android.view.View
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView
import androidx.media3.ui.SubtitleView
import java.util.Date
import org.json.JSONObject

// spec: docs/specs/live-tv.spec.md#playback
/** Only elapsed time without movement counts. Repainting the guide cannot advance the timeout. */
internal data class PlaybackSample(val position: Long, val since: Long) {
    fun stalled(now: Long) = now - since >= 3000L
}

internal fun playbackSample(previous: PlaybackSample?, playing: Boolean, position: Long, now: Long) = when {
    !playing -> null
    previous?.position == position -> previous
    else -> PlaybackSample(position, now)
}

// screen: docs/screens/live-tv.screen.md#behaviours
internal fun tvActions(broadcast: Boolean, failed: Boolean, autoplay: Boolean, seekable: Boolean): List<Int> {
    val primary = if (failed) R.string.retry else if (autoplay) R.string.pause else R.string.play
    return when {
        broadcast -> listOf(primary, R.string.jump_live, R.string.live_simple, R.string.live_guide)
        !failed && seekable -> listOf(R.string.live_rewind, primary, R.string.live_forward)
        else -> listOf(primary)
    }
}

// screen: docs/screens/live-tv.screen.md#behaviours
// spec: docs/specs/live-tv.spec.md#playback
/** Exactly one SurfaceView. Changing guide layouts moves its frame, never reopens the stream. */
@androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
internal class LivePlayback(
    private val host: Activity, private val root: FrameLayout, viewer: Long,
    private val guide: (String) -> Unit, private val back: () -> Unit, plan: JSONObject,
    private val report: (String) -> Unit, scale: Float, private val motion: Boolean, glass: Boolean,
) {
    private fun dp(value: Int) = (value * host.resources.displayMetrics.density).toInt()
    val broadcast = plan.getBoolean("live")
    private val station = plan.getString("name")
    private val url = plan.getString("url")
    private val layer = FrameLayout(host).apply {
        setBackgroundColor(host.getColor(android.R.color.black))
        keepScreenOn = true
        isFocusableInTouchMode = true
        setOnClickListener { if (docked) guide("expand") else reveal() }
    }
    private val frame = host.layoutInflater.inflate(R.layout.playback, layer, false) as FrameLayout
    private val captions = frame.findViewById<SubtitleView>(R.id.captions)
    private val panel = frame.findViewById<View>(R.id.strip)
    private val heading = frame.findViewById<LinearLayout>(R.id.videoHeading)
    private val title = frame.findViewById<TextView>(R.id.videoTitle)
    private val meta = frame.findViewById<TextView>(R.id.videoMeta)
    private val rail = frame.findViewById<PlaybackTimeline>(R.id.timeline)
    private val clock = frame.findViewById<TextView>(R.id.clock)
    private val spinner = frame.findViewById<PlaybackWait>(R.id.playback_wait)
    private val actions = frame.findViewById<View>(R.id.playerActions)
    private var waiting = false
    private val pictureBadges = StreamBadges(host)
    private val transportBadges = StreamBadges(host)
    private val strip = PlayerStrip(frame, ::activate, ::reveal, scale, glass)
    private var current: JSONObject? = null
    private var state = "opening"
    private var sample: PlaybackSample? = null
    private val failed get() = state == "failed" || state == "unsupported" || state == "ended" && broadcast
    private var overlay = plan.optString("effect") == "preview"
    private var mutedPreview = overlay
    private var docked = overlay
    private val player = VideoSurface(host, frame.findViewById(R.id.picture), null, viewer, "iptv", "", onState = ::playerEvent)
    private val readout = PlaybackClock(frame, requireSeekable = true) { player }
    private var seeking = false
    private val preview = if (broadcast) null else SeekPreview(frame, { player }, host.mainExecutor, null, false) { active, silent ->
        seeking = active
        strip.focusBar(active)
        if (!silent) reveal()
    }
    private val hide = Runnable {
        preview?.finish(false, silent = true)
        readout.stop()
        strip.hide()
        heading.visibility = View.INVISIBLE
        renderStatus()
        positionPlayerCaptions(frame, panel)
    }

    init {
        root.addView(layer, -1, -1)
        layer.addView(frame)
        frame.addView(pictureBadges, FrameLayout.LayoutParams(-2, -2, Gravity.TOP or Gravity.END).apply {
            setMargins(dp(10), dp(10), dp(10), 0)
        })
        pictureBadges.visibility = if (overlay) View.VISIBLE else View.GONE
        heading.removeView(title)
        heading.addView(LinearLayout(host).apply {
            gravity = Gravity.CENTER_VERTICAL
            addView(title, LinearLayout.LayoutParams(0, -2, 1f))
            addView(transportBadges)
        }, 0, LinearLayout.LayoutParams(-1, -2))
        if (broadcast) {
            // Programme progress is informational. No touch or accessibility action may seek a linear stream.
            rail.importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO
            rail.setOnTouchListener { _, _ -> true }
        }
        panel.addOnLayoutChangeListener { _, _, _, _, _, _, _, _, _ -> positionPlayerCaptions(frame, panel) }
        hide.run()
        player.bindSubtitles(captions)
        programme(plan.optJSONObject("programme"))
        start()
    }

    private fun playerEvent(value: String) {
        state = value
        sample = null
        when {
            failed -> {
                preview?.finish(false, silent = true)
                if (docked) layer.visibility = View.INVISIBLE
                report("failed-playback")
                reveal()
            }
            value == "ended" -> layer.post { if (layer.isAttachedToWindow) back() }
            value == "ready" -> report("ready")
        }
        progress()
    }

    private fun start() {
        state = "opening"
        sample = null
        player.open(url, null, emptyMap(), 0L, broadcast = broadcast)
        if (mutedPreview) player.mutePreview(true)
        reveal()
    }

    private fun activate(action: Int) {
        when (action) {
            R.string.retry, R.string.jump_live -> return start()
            R.string.live_simple -> return guide("simple")
            R.string.live_guide -> return guide("compact")
            R.string.live_rewind -> player.seekTo((player.positionMs - 10000).coerceAtLeast(0))
            R.string.live_forward -> player.seekTo((player.positionMs + 10000).coerceAtMost(player.durationMs))
            R.string.play, R.string.pause -> player.toggle()
        }
        reveal()
    }

    val showing get() = !failed
    // screen: docs/screens/tv-screensaver.screen.md#lifecycle
    val idleMedia get() = if (failed) null else
        IdleMedia(title.text, false, state == "ready" && !player.autoplay)

    fun matches(plan: JSONObject) = !failed && plan.optString("url") == url

    fun scroll(view: LiveGuide) {
        if (!docked) return
        layer.translationY = view.translationY + view.contentOffset
        val cut = (-view.contentOffset).toInt()
        layer.clipBounds = if (cut == 0) null else android.graphics.Rect(0, cut, layer.width, maxOf(cut, layer.height))
    }

    fun togglePreview(view: LiveGuide) {
        if (!failed) player.toggle()
        progress()
        if (docked) view.previewControl(player.autoplay.takeUnless { failed })
    }

    fun dock(view: LiveGuide, blocked: Boolean) {
        overlay = true
        docked = true
        panel.translationY = 0f
        spinner.translationY = 0f
        pictureBadges.visibility = View.VISIBLE
        scroll(view)
        hide.run()
        // Keep the decoder attached behind the guide even while a dropdown is open.
        layer.translationZ = -1f
        layer.isClickable = !blocked
        layer.visibility = if (failed) View.INVISIBLE else View.VISIBLE
        if (view.height <= 0) return
        view.previewControl(player.autoplay.takeUnless { failed })
        val box = view.picture()
        val parent = view.parent as? View ?: return
        val left = parent.left + view.left + box.left
        val top = parent.top + view.top + box.top
        val params = layer.layoutParams as FrameLayout.LayoutParams
        if (params.width == box.width() && params.height == box.height() &&
            params.topMargin == top && params.leftMargin == left) return
        layer.layoutParams = FrameLayout.LayoutParams(box.width(), box.height()).apply {
            leftMargin = left
            topMargin = top
        }
        layer.clipToOutline = true
        layer.outlineProvider = object : android.view.ViewOutlineProvider() {
            override fun getOutline(view: View, outline: android.graphics.Outline) {
                outline.setRoundRect(0, 0, view.width, view.height, dp(8).toFloat())
            }
        }
    }

    fun layout(mode: String) {
        if (mutedPreview) {
            mutedPreview = false
            player.mutePreview(false)
            if (!failed && !player.autoplay) player.toggle()
        }
        docked = false
        layer.translationY = 0f
        layer.clipBounds = null
        layer.translationZ = 0f
        layer.isClickable = true
        layer.visibility = View.VISIBLE
        layer.clipToOutline = false
        layer.layoutParams = FrameLayout.LayoutParams(-1, -1)
        overlay = mode.isNotEmpty()
        // The compact guide occupies the lower half of the picture.
        panel.translationY = if (mode == "compact") -root.height * 0.5f else 0f
        spinner.translationY = panel.translationY / 2
        pictureBadges.visibility = if (overlay) View.VISIBLE else View.GONE
        progress()
        val simple = mode == "simple"
        frame.layoutParams = FrameLayout.LayoutParams(
            if (simple) root.width * 42 / 100 else -1,
            if (simple) root.height * 42 / 100 else -1, Gravity.TOP or Gravity.END)
        hide.run()
        if (!overlay) { layer.requestFocus(); if (failed) reveal() }
    }

    fun programme(value: JSONObject?) {
        current = value
        title.text = value?.optString("title")?.takeIf { it.isNotBlank() } ?: station
        meta.text = station
        meta.visibility = if (title.text == station) View.GONE else View.VISIBLE
        progress()
    }

    private fun renderStatus() {
        val controls = heading.visibility == View.VISIBLE
        val status = when {
            waiting -> R.string.buffering
            failed && !overlay -> R.string.play_failed
            else -> null
        }
        strip.feedback(status)
        panel.visibility = if (controls || status != null) View.VISIBLE else View.INVISIBLE
        actions.visibility = when {
            overlay -> View.GONE
            controls -> View.VISIBLE
            else -> View.INVISIBLE
        }
        if (!controls) rail.visibility = if (overlay) View.GONE else View.INVISIBLE
    }

    fun progress() {
        val now = SystemClock.elapsedRealtime()
        sample = playbackSample(sample, state == "ready" && player.playing, player.positionMs, now)
        waiting = player.autoplay && (state == "opening" || state == "buffering" || sample?.stalled(now) == true)
        spinner.pending(motion && waiting)
        renderStatus()
        if (overlay) {
            pictureBadges.update(player)
            return
        }
        if (heading.visibility != View.VISIBLE) return
        transportBadges.update(player)
        if (broadcast) {
            val start = current?.optLong("start")?.times(1000) ?: 0L
            val end = current?.optLong("end")?.times(1000) ?: 0L
            rail.visibility = if (end > start) View.VISIBLE else View.INVISIBLE
            if (end > start) {
                val time = DateFormat.getTimeFormat(host)
                clock.text = host.getString(R.string.live_time_range, time.format(Date(start)), time.format(Date(end)))
                rail.max = 1000
                rail.progress = ((System.currentTimeMillis() - start) * 1000 / (end - start)).coerceIn(0, 1000).toInt()
            } else clock.setText(R.string.live)
        } else {
            rail.visibility = View.VISIBLE
            readout.refresh(seeking)
        }
        strip.show(tvActions(broadcast, failed, player.autoplay, player.seekable))
    }

    private fun reveal() {
        if (overlay) return
        panel.visibility = View.VISIBLE
        heading.visibility = View.VISIBLE
        positionPlayerCaptions(frame, panel)
        panel.removeCallbacks(hide)
        if (!failed && player.autoplay && !seeking) panel.postDelayed(hide, 3000)
        progress()
    }

    fun key(event: KeyEvent): Boolean {
        if (event.action != KeyEvent.ACTION_DOWN) return true
        val visible = heading.visibility == View.VISIBLE
        val key = event.keyCode
        val horizontal = key == KeyEvent.KEYCODE_DPAD_LEFT || key == KeyEvent.KEYCODE_DPAD_RIGHT
        val ok = key == KeyEvent.KEYCODE_DPAD_CENTER || key == KeyEvent.KEYCODE_ENTER
        if (event.repeatCount > 0 && !horizontal) return true
        when {
            key == KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE -> if (failed) start() else activate(R.string.pause)
            seeking -> when {
                horizontal -> movePreview(key)
                ok -> preview?.finish(true)
                key == KeyEvent.KEYCODE_BACK || key == KeyEvent.KEYCODE_DPAD_DOWN -> preview?.finish(false)
            }
            key == KeyEvent.KEYCODE_BACK -> if (visible && !failed) hide.run() else back()
            broadcast && key == KeyEvent.KEYCODE_DPAD_DOWN -> guide("compact")
            broadcast && !visible && key == KeyEvent.KEYCODE_DPAD_LEFT -> guide("simple")
            !broadcast && !failed && player.seekable && (key == KeyEvent.KEYCODE_DPAD_UP || !visible && horizontal) -> {
                reveal()
                preview?.begin(player.positionMs)
                if (horizontal) movePreview(key)
            }
            !visible -> reveal()
            ok -> strip.choose()
            horizontal -> {
                strip.move(if (key == KeyEvent.KEYCODE_DPAD_LEFT) -1 else 1)
                reveal()
            }
            else -> reveal()
        }
        return true
    }

    private fun movePreview(key: Int) {
        preview?.move(key) { direction, position, _, _ ->
            if (direction == KeyEvent.KEYCODE_DPAD_LEFT) position - 5000 else position + 5000
        }
    }

    fun release() {
        panel.removeCallbacks(hide)
        strip.dismiss()
        spinner.pending(false)
        preview?.close()
        readout.stop()
        player.release()
        root.removeView(layer)
    }
}
