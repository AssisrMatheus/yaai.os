package os.yaai.tv

import android.app.Activity
import android.graphics.drawable.GradientDrawable
import android.text.format.DateFormat
import android.view.Gravity
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.SurfaceView
import android.view.View
import android.widget.Button
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ProgressBar
import android.widget.TextView
import androidx.media3.ui.SubtitleView
import java.util.Date
import org.json.JSONObject

// screen: docs/screens/live-tv.screen.md#behaviours
// spec: docs/specs/live-tv.spec.md#playback
/** Exactly one SurfaceView. Changing guide layouts moves its frame, never reopens the stream. */
@androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
internal class LivePlayback(
    private val host: Activity, private val root: FrameLayout, viewer: Long,
    private val guide: (String) -> Unit, private val back: () -> Unit, plan: JSONObject,
    private val report: (String) -> Unit,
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
    private val frame = FrameLayout(host)
    private val picture = SurfaceView(host)
    private val captions = SubtitleView(host)
    private val panel = LinearLayout(host).apply {
        orientation = LinearLayout.VERTICAL
        setPadding(dp(20), dp(14), dp(20), dp(12))
        background = GradientDrawable().apply {
            cornerRadius = host.resources.getDimension(R.dimen.radius_control)
            setColor(host.getColor(R.color.glass_depth))
        }
    }
    private val title = TextView(host).apply {
        typeface = host.resources.getFont(R.font.allo)
        textSize = 22f
        setTextColor(host.getColor(R.color.foreground))
        maxLines = 2
    }
    private val info = TextView(host).apply {
        typeface = host.resources.getFont(R.font.allo)
        textSize = 15f
        setTextColor(host.getColor(R.color.credit))
    }
    private val rail = ProgressBar(host, null, android.R.attr.progressBarStyleHorizontal).apply {
        max = 1000
        progressTintList = android.content.res.ColorStateList.valueOf(host.viewerPrimary())
    }
    private val pictureBadges = StreamBadges(host)
    private val transportBadges = StreamBadges(host)
    private val actions = LinearLayout(host)
    private var current: JSONObject? = null
    private var failed = false
    private var overlay = plan.optString("effect") == "preview"
    private var mutedPreview = overlay
    private var docked = overlay
    private val hide = Runnable { panel.visibility = View.GONE }
    private val player: VideoSurface
    private lateinit var toggle: Button

    init {
        root.addView(layer, -1, -1)
        layer.addView(frame, -1, -1)
        frame.addView(picture, FrameLayout.LayoutParams(-1, -1, Gravity.CENTER))
        frame.addView(captions, -1, -1)
        layer.addView(panel, FrameLayout.LayoutParams(-1, -2, Gravity.BOTTOM).apply {
            setMargins(dp(48), 0, dp(48), dp(28))
        })
        frame.addView(pictureBadges, FrameLayout.LayoutParams(-2, -2, Gravity.TOP or Gravity.END).apply {
            setMargins(dp(10), dp(10), dp(10), 0)
        })
        pictureBadges.visibility = if (overlay) View.VISIBLE else View.GONE
        panel.addView(LinearLayout(host).apply {
            gravity = Gravity.CENTER_VERTICAL
            addView(title, LinearLayout.LayoutParams(0, -2, 1f))
            addView(transportBadges)
        }, -1, -2)
        panel.addView(info)
        panel.addView(rail, -1, dp(16))
        panel.addView(actions)
        player = VideoSurface(host, picture, null, viewer, "iptv", "") { state ->
            failed = state == "failed" || state == "unsupported" || state == "ended" && broadcast
            if (failed) {
                if (docked) layer.visibility = View.INVISIBLE
                report("failed-playback")
                info.setText(R.string.play_failed)
                reveal()
            } else if (state == "ended") layer.post { if (layer.isAttachedToWindow) back() }
            else if (state == "ready") { report("ready"); progress() }
        }
        if (docked) panel.visibility = View.GONE
        player.bindSubtitles(captions)
        toggle = action(R.string.pause) {
            if (failed) start() else player.toggle()
            reveal()
        }
        if (broadcast) {
            action(R.string.jump_live) { start() }
            action(R.string.live_simple) { guide("simple") }
            action(R.string.live_guide) { guide("compact") }
        } else {
            action(R.string.live_rewind) { player.seekTo((player.positionMs - 10000).coerceAtLeast(0)) }
            action(R.string.live_forward) { player.seekTo((player.positionMs + 10000).coerceAtMost(player.durationMs)) }
        }
        programme(plan.optJSONObject("programme"))
        start()
    }

    private fun start() {
        failed = false
        player.open(url, null, emptyMap(), 0L, broadcast = broadcast)
        if (mutedPreview) player.mutePreview(true)
        reveal()
    }

    private fun action(label: Int, activate: () -> Unit) = Button(host, null, 0, R.style.Control).apply {
        setText(label)
        isFocusableInTouchMode = true
        setOnClickListener { activate() }
        setOnFocusChangeListener { view, focused -> view.isSelected = focused }
        setOnHoverListener { view, event ->
            if (event.action == MotionEvent.ACTION_HOVER_ENTER) { view.requestFocus(); reveal() }
            false
        }
        actions.addView(this, LinearLayout.LayoutParams(-2, dp(48)).apply { marginEnd = dp(8) })
    }

    val showing get() = !failed

    fun matches(plan: JSONObject) = !failed && plan.optString("url") == url

    fun scroll(view: LiveGuide) {
        if (!docked) return
        layer.translationY = view.translationY + view.contentOffset
        val cut = (-view.contentOffset).toInt()
        layer.clipBounds = if (cut == 0) null else android.graphics.Rect(0, cut, layer.width, maxOf(cut, layer.height))
    }

    fun togglePreview(view: LiveGuide) {
        if (!failed) player.toggle()
        if (docked) view.previewControl(player.autoplay.takeUnless { failed })
    }

    fun dock(view: LiveGuide, blocked: Boolean) {
        overlay = true
        docked = true
        pictureBadges.visibility = View.VISIBLE
        scroll(view)
        panel.visibility = View.GONE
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
        pictureBadges.visibility = if (overlay) View.VISIBLE else View.GONE
        progress()
        val simple = mode == "simple"
        frame.layoutParams = FrameLayout.LayoutParams(
            if (simple) root.width * 42 / 100 else -1,
            if (simple) root.height * 42 / 100 else -1, Gravity.TOP or Gravity.END)
        panel.visibility = View.GONE
        if (!overlay) { layer.requestFocus(); if (failed) reveal() }
    }

    fun programme(value: JSONObject?) {
        current = value
        title.text = value?.optString("title")?.takeIf { it.isNotBlank() } ?: station
        progress()
    }

    fun progress() {
        if (overlay) {
            pictureBadges.update(player)
            return
        }
        if (panel.visibility != View.VISIBLE) return
        transportBadges.update(player)
        if (failed) return
        val item = current
        val start = item?.optLong("start")?.times(1000) ?: 0L
        val end = item?.optLong("end")?.times(1000) ?: 0L
        val duration = if (broadcast) end - start else player.durationMs
        val position = if (broadcast) System.currentTimeMillis() - start else player.positionMs
        rail.visibility = if (duration > 0) View.VISIBLE else View.GONE
        if (duration > 0) {
            rail.progress = (position * 1000 / duration).toInt().coerceIn(0, 1000)
            rail.secondaryProgress = if (broadcast) 0 else (player.bufferedMs * 1000 / duration).toInt()
        }
        val time = DateFormat.getTimeFormat(host)
        val separator = host.getString(R.string.metadata_separator)
        info.text = when {
            !broadcast -> android.text.format.DateUtils.formatElapsedTime(position / 1000) + separator + android.text.format.DateUtils.formatElapsedTime(duration / 1000)
            item == null -> host.getString(R.string.live)
            else -> station + separator + time.format(Date(start)) + " – " + time.format(Date(end))
        }
    }

    private fun reveal() {
        if (overlay) return
        panel.visibility = View.VISIBLE
        toggle.setText(if (failed) R.string.retry else if (player.autoplay) R.string.pause else R.string.play)
        if (!actions.hasFocus()) toggle.requestFocus()
        panel.removeCallbacks(hide)
        if (!failed && player.autoplay) panel.postDelayed(hide, 5000)
        progress()
    }

    fun key(event: KeyEvent): Boolean {
        if (event.action != KeyEvent.ACTION_DOWN) return true
        val visible = panel.visibility == View.VISIBLE
        val key = event.keyCode
        if (event.repeatCount > 0 && key !in 21..22) return true
        when {
            key == KeyEvent.KEYCODE_BACK -> if (visible && !failed) hide.run() else back()
            broadcast && key == KeyEvent.KEYCODE_DPAD_DOWN -> guide("compact")
            broadcast && !visible && key == KeyEvent.KEYCODE_DPAD_LEFT -> guide("simple")
            key == KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE -> toggle.performClick()
            !visible -> reveal()
            key == 23 || key == 66 -> actions.focusedChild?.performClick()
            key == 21 || key == 22 -> {
                val next = actions.indexOfChild(actions.focusedChild) + if (key == 21) -1 else 1
                actions.getChildAt(next)?.requestFocus()
                reveal()
            }
        }
        return true
    }

    fun release() {
        panel.removeCallbacks(hide)
        player.release()
        root.removeView(layer)
    }
}
