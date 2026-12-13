package os.yaai.tv

import android.util.TypedValue
import android.view.MotionEvent
import android.view.View
import android.widget.ImageButton
import android.widget.LinearLayout
import android.widget.TextView
import kotlin.math.roundToInt

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
internal data class TransportActions(val direct: List<Int>, val more: List<Int>)

internal fun transportActions(available: List<Int>): TransportActions {
    val (direct, more) = available.partition {
        when (it) {
            R.string.retry, R.string.play, R.string.pause, R.string.queue_previous,
            R.string.queue_next, R.string.lyrics, R.string.credits, R.string.jump_live,
            R.string.track_audio, R.string.track_text, R.string.queue -> true
            else -> false
        }
    }
    return TransportActions(if (more.isEmpty()) direct else direct + R.string.playback_more, more)
}

/** Overlays Back dismisses, topmost first, before it may stop playback. */
internal enum class OverlayLayer { TRANSPORT, CHAT }

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
internal fun backLayer(transport: Boolean, chat: Boolean): OverlayLayer? = when {
    transport -> OverlayLayer.TRANSPORT
    chat -> OverlayLayer.CHAT
    else -> null
}

/**
 * A modal surface always covers the transport and a held one (music, an open chooser, a seek) always keeps it.
 * Otherwise Back hides it, including while paused, and the idle timer hides it while playing.
 */
// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
internal fun transportHidden(modal: Boolean, held: Boolean, dismissed: Boolean, playing: Boolean, expired: Boolean) =
    modal || !held && (dismissed || playing && expired)

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
// screen: docs/screens/live-tv.screen.md#behaviours
internal class PlayerStrip(
    private val layer: View,
    private val activate: (Int) -> Unit,
    private val wake: () -> Unit,
    scale: Float = 1f,
    glass: Boolean = true
) {
    private val row = layer.findViewById<LinearLayout>(R.id.playerActions)
    private val bar = layer.findViewById<View>(R.id.timeline)
    private val status = layer.findViewById<TextView>(R.id.feedback)
    private val tip = layer.findViewById<TextView>(R.id.playerTip)
    private val density = layer.resources.displayMetrics.density
    private val size = scale.coerceIn(0.9f, 1.1f)
    private fun pixels(id: Int) = (layer.resources.getDimension(id) * size).roundToInt()
    private val buttons = mutableListOf<ImageButton>()
    private var labels = emptyList<Int>()
    private var index = 0
    private var timeline = false
    private var hidden = false

    /** While live chat owns remote focus the strip still renders but never selects or focuses a control. */
    var yielded = false
        set(value) {
            field = value
            if (value) {
                dismiss()
                buttons.forEach { it.isSelected = false }
            }
        }

    init {
        if (!glass) {
            val strip = layer.findViewById<View>(R.id.strip)
            val left = strip.paddingLeft
            val top = strip.paddingTop
            val right = strip.paddingRight
            val bottom = strip.paddingBottom
            strip.background = android.graphics.drawable.InsetDrawable(
                android.graphics.drawable.ColorDrawable(layer.context.getColor(R.color.background)),
                0, top - (18 * density).toInt(), 0, 0
            )
            strip.setPadding(left, top, right, bottom)
            layer.findViewById<View>(R.id.playerTip).setBackgroundResource(R.drawable.player_label_solid)
            layer.findViewById<View>(R.id.seekPreview).setBackgroundResource(R.drawable.player_label_solid)
        }
        for (id in listOf(R.id.videoTitle, R.id.videoMeta, R.id.feedback, R.id.playerTip, R.id.seekTime, R.id.clock)) {
            val text = layer.findViewById<TextView>(id)
            text.setTextSize(TypedValue.COMPLEX_UNIT_PX, text.textSize * size)
        }
    }

    private fun primary() = if (labels.firstOrNull() == R.string.queue_previous || labels.firstOrNull() == R.string.live_rewind) 1 else 0
    private val clear = Runnable { tip.visibility = View.INVISIBLE }
    private val describe = Runnable {
        val button = buttons.getOrNull(index) ?: return@Runnable
        if (!button.isSelected || !button.isShown || !button.hasWindowFocus()) return@Runnable
        tip.maxWidth = row.width
        tip.text = button.contentDescription
        tip.measure(View.MeasureSpec.UNSPECIFIED, View.MeasureSpec.UNSPECIFIED)
        val edge = row.left.toFloat()
        tip.x = (edge + button.x + (button.width - tip.measuredWidth) / 2f)
            .coerceIn(edge, (layer.width - edge - tip.measuredWidth).coerceAtLeast(edge))
        tip.y = (row.parent as View).y + row.y + row.height + 2 * density
        tip.visibility = View.VISIBLE
        tip.postDelayed(clear, 2000)
    }

    fun dismiss() {
        tip.removeCallbacks(describe)
        tip.removeCallbacks(clear)
        tip.visibility = View.INVISIBLE
    }

    fun hide() {
        dismiss()
        hidden = true
        index = primary()
        buttons.forEachIndexed { i, button -> button.isSelected = !yielded && i == index }
    }

    fun focusBar(value: Boolean) {
        timeline = value
        bar.isActivated = value
        bar.isFocusable = value
        if (value && !bar.isInTouchMode) bar.requestFocus()
        bar.invalidate()
        focus(index, true)
    }

    /** Moves along the icons. Returns false at either end, leaving the selection in place. */
    fun move(direction: Int): Boolean {
        if (buttons.isEmpty() || index + direction !in buttons.indices) return false
        focus(index + direction, true)
        return true
    }

    fun choose() {
        dismiss()
        val button = buttons.getOrNull(index) ?: return
        button.isPressed = true
        button.postDelayed({ button.isPressed = false }, android.view.ViewConfiguration.getPressedStateDuration().toLong())
        activate(labels[index])
    }

    fun restore() = focus(index, true)

    fun resumeRemote() {
        val button = buttons.getOrNull(index) ?: return
        if (yielded || timeline || !button.isShown || !button.isInTouchMode) return
        button.requestFocusFromTouch()
    }

    private fun focus(target: Int, hint: Boolean) {
        dismiss()
        if (buttons.isEmpty()) return
        index = target.coerceIn(0, buttons.lastIndex)
        buttons.forEachIndexed { i, button -> button.isSelected = !timeline && !yielded && i == index }
        if (timeline || yielded) return
        if (buttons[index].isInTouchMode) resumeRemote() else buttons[index].requestFocus()
        if (hint && labels[index] != R.string.play && labels[index] != R.string.pause) tip.postDelayed(describe, 700)
    }

    fun feedback(message: Int?) {
        val text = message?.let { layer.context.getString(it) }.orEmpty()
        if (status.text != text) status.text = text
        status.visibility = if (text.isEmpty()) View.INVISIBLE else View.VISIBLE
    }

    fun show(actions: List<Int>) {
        val reveal = hidden
        hidden = false
        if (actions == labels) {
            if (reveal) restore()
            return
        }
        val selected = labels.getOrNull(index)
        val previous = labels
        val same = !reveal && previous.size == actions.size && actions.indices.all {
            isToggle(previous[it]) && isToggle(actions[it]) || icon(previous[it]) == icon(actions[it])
        }
        labels = actions
        if (same) {
            buttons.forEachIndexed { i, button ->
                if (actions[i] == previous[i]) return@forEachIndexed
                button.contentDescription = layer.context.getString(actions[i])
                if (isToggle(actions[i])) button.setImageResource(icon(actions[i]))
            }
            if (selected != actions[index] && tip.isShown) {
                dismiss()
                describe.run()
            }
            return
        }
        val old = index
        buttons.forEach(row::removeView)
        buttons.clear()
        val minimum = layer.resources.getDimensionPixelSize(R.dimen.transport_min_target)
        val gap = pixels(R.dimen.transport_gap)
        var left = 0
        actions.forEachIndexed { i, action ->
            val main = isToggle(action) || action == R.string.retry
            val diameter = pixels(if (main) R.dimen.transport_primary else R.dimen.transport_target).coerceAtLeast(minimum)
            val symbol = pixels(if (main) R.dimen.transport_primary_symbol else R.dimen.transport_symbol)
            val button = ImageButton(layer.context).apply {
                setBackgroundResource(R.drawable.transport_button)
                stateListAnimator = null
                defaultFocusHighlightEnabled = false
                setImageResource(icon(action))
                imageTintList = context.getColorStateList(R.color.label)
                scaleType = android.widget.ImageView.ScaleType.FIT_CENTER
                val padding = (diameter - symbol) / 2
                setPadding(padding, padding, padding, padding)
                contentDescription = context.getString(action)
                isFocusable = true
                setOnClickListener { yielded = false; focus(i, false); choose() }
                setOnHoverListener { _, event ->
                    if (event.actionMasked == MotionEvent.ACTION_HOVER_ENTER) {
                        wake()
                        yielded = false
                        focus(i, true)
                    } else if (event.actionMasked == MotionEvent.ACTION_HOVER_EXIT) dismiss()
                    false
                }
            }
            val transport = main || action == R.string.jump_live || action == R.string.queue_next ||
                action == R.string.queue_previous || action == R.string.live_rewind || action == R.string.live_forward
            val bounds = LinearLayout.LayoutParams(diameter, diameter)
            if (!transport || left > 0) bounds.marginStart = gap
            row.addView(button, if (transport) left++ else row.childCount, bounds)
            buttons.add(button)
        }
        focus(actions.indexOf(selected).takeIf { it >= 0 } ?: if (selected == null || selected == R.string.jump_live) primary() else old, true)
    }

    private fun isToggle(label: Int) = label == R.string.play || label == R.string.pause

    private fun icon(label: Int) = when (label) {
        R.string.playback_more -> R.drawable.vision_icon_settings
        R.string.play -> R.drawable.player_play
        R.string.pause -> R.drawable.player_media_pause
        R.string.retry -> R.drawable.player_refresh
        R.string.queue_previous, R.string.live_rewind -> R.drawable.player_media_previous
        R.string.queue_next, R.string.live_forward -> R.drawable.player_media_next
        R.string.live_simple -> R.drawable.player_tv
        R.string.live_guide -> R.drawable.player_queue
        R.string.queue -> R.drawable.player_queue
        R.string.queue_add -> R.drawable.player_playlist_4
        R.string.track_text -> R.drawable.player_subtitles
        R.string.track_audio -> R.drawable.vision_icon_volume
        R.string.quality -> R.drawable.player_high_definition
        R.string.speed -> R.drawable.player_speedometer
        R.string.jump_live -> R.drawable.player_live
        R.string.find_source -> R.drawable.player_server
        R.string.yt_like, R.string.yt_unlike -> R.drawable.player_thumbs_up
        R.string.yt_dislike, R.string.yt_undislike -> R.drawable.player_thumbs_down
        R.string.comments -> R.drawable.player_messages
        R.string.yt_channel -> R.drawable.player_tv
        R.string.yt_playlists -> R.drawable.player_playlist
        R.string.yt_later -> R.drawable.player_bookmark_plus
        R.string.lyrics, R.string.credits -> R.drawable.player_music_note
        else -> error("Unknown transport control")
    }
}

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
internal fun positionPlayerCaptions(layer: View, strip: View, sheetHeight: Int? = null) {
    val captions = layer.findViewById<View>(R.id.captions)
    val bounds = captions.layoutParams as android.widget.FrameLayout.LayoutParams
    val safeBottom = maxOf(bounds.topMargin, sheetHeight ?: if (strip.visibility == View.VISIBLE) strip.height else 0)
    if (bounds.bottomMargin != safeBottom) {
        bounds.bottomMargin = safeBottom
        captions.layoutParams = bounds
    }
}
