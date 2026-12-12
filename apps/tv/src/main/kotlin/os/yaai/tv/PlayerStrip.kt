package os.yaai.tv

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

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
internal class PlayerStrip(private val layer: View, private val activate: (Int) -> Unit, private val wake: () -> Unit) {
    private val row = layer.findViewById<LinearLayout>(R.id.playerActions)
    private val clock = layer.findViewById<TextView>(R.id.clock)
    private val tip = layer.findViewById<TextView>(R.id.playerTip)
    private val density = layer.resources.displayMetrics.density
    private val buttons = mutableListOf<ImageButton>()
    private var labels = emptyList<Int>()
    private var index = 0
    private var timeline = false
    private var hidden = false
    private fun primary() = if (labels.firstOrNull() == R.string.queue_previous) 1 else 0
    private val clear = Runnable { tip.visibility = View.INVISIBLE }
    private val describe = Runnable {
        val button = buttons.getOrNull(index) ?: return@Runnable
        if (!button.isSelected || !button.isShown || !button.hasWindowFocus()) return@Runnable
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
        buttons.forEachIndexed { i, button -> button.isSelected = i == index }
    }

    fun focusBar(value: Boolean) {
        timeline = value
        focus(index, true)
    }

    fun move(direction: Int) = focus(index + direction, true)

    fun choose() {
        dismiss()
        labels.getOrNull(index)?.let(activate)
    }

    fun restore() = focus(index, true)

    fun resumeRemote() {
        val button = buttons.getOrNull(index) ?: return
        if (!timeline && button.isShown && button.isInTouchMode) button.requestFocusFromTouch()
    }

    private fun focus(target: Int, hint: Boolean) {
        dismiss()
        if (buttons.isEmpty()) return
        index = target.coerceIn(0, buttons.lastIndex)
        buttons.forEachIndexed { i, button -> button.isSelected = !timeline && i == index }
        if (timeline) return
        if (buttons[index].isInTouchMode) resumeRemote() else buttons[index].requestFocus()
        if (hint && labels[index] != R.string.play && labels[index] != R.string.pause) tip.postDelayed(describe, 700)
    }

    fun show(actions: List<Int>) {
        val reveal = hidden
        hidden = false
        if (actions == labels) {
            if (reveal) restore()
            return
        }
        val selected = labels.getOrNull(index)
        val same = !reveal && labels.size == actions.size && actions.indices.all { icon(labels[it]) == icon(actions[it]) }
        labels = actions
        if (same) {
            buttons.forEachIndexed { i, button -> button.contentDescription = layer.context.getString(actions[i]) }
            return
        }
        val old = index
        buttons.forEach(row::removeView)
        buttons.clear()
        val pixels = (density * if (actions.size >= 14) 44 else 50).roundToInt()
        var left = 0
        actions.forEachIndexed { i, action ->
            val button = ImageButton(layer.context).apply {
                setBackgroundResource(R.drawable.player_focus)
                setImageResource(icon(action))
                imageTintList = context.getColorStateList(R.color.label)
                scaleType = android.widget.ImageView.ScaleType.FIT_CENTER
                val padding = (pixels - 29 * density).roundToInt() / 2
                setPadding(padding, padding, padding, padding)
                contentDescription = context.getString(action)
                isFocusable = true
                setOnClickListener { focus(i, false); choose() }
                setOnHoverListener { _, event ->
                    if (event.actionMasked == MotionEvent.ACTION_HOVER_ENTER) {
                        wake()
                        focus(i, true)
                    } else if (event.actionMasked == MotionEvent.ACTION_HOVER_EXIT) dismiss()
                    false
                }
            }
            val transport = i == 0 || action == R.string.play || action == R.string.pause || action == R.string.queue_next || action == R.string.queue_previous
            row.addView(button, if (transport) left++ else row.childCount, LinearLayout.LayoutParams(pixels, pixels))
            buttons.add(button)
        }
        val available = layer.resources.displayMetrics.widthPixels - (density * 84).roundToInt() - pixels * actions.size
        clock.setTextSize(if (available < 190 * density) 13f else 16f)
        focus(actions.indexOf(selected).takeIf { it >= 0 } ?: if (selected == null) primary() else old, true)
    }

    private fun icon(label: Int) = when (label) {
        R.string.playback_more -> R.drawable.player_playlist
        R.string.play -> R.drawable.player_play
        R.string.pause -> R.drawable.player_media_pause
        R.string.retry -> R.drawable.player_refresh
        R.string.queue_previous -> R.drawable.player_media_previous
        R.string.queue_next -> R.drawable.player_media_next
        R.string.queue -> R.drawable.player_queue
        R.string.queue_add -> R.drawable.player_playlist_4
        R.string.track_text -> R.drawable.player_subtitles
        R.string.track_audio -> R.drawable.player_equalizer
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
