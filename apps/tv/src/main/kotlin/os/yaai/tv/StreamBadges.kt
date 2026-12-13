package os.yaai.tv

import android.content.Context
import android.graphics.drawable.GradientDrawable
import android.view.Gravity
import android.widget.LinearLayout
import android.widget.TextView
import androidx.media3.common.C
import androidx.media3.common.Format
import kotlin.math.roundToInt

// spec: docs/specs/live-tv.spec.md#playback
/** One producer on the video renderer. Only the settled result crosses to the main thread. */
internal class StreamCadence {
    @Volatile var rate = 0
        private set
    private var previous = Long.MIN_VALUE
    private var candidate = 0
    private var consecutive = 0

    fun observe(timeUs: Long, declared: Float) {
        val delta = timeUs - previous
        previous = timeUs
        val next = if (declared > 0 || delta !in 4_000L..100_000L) 0
            else (1_000_000.0 / delta).roundToInt()
        if (candidate != next) {
            candidate = next
            consecutive = 0
            rate = 0
        }
        if (next != 0 && consecutive < 24 && ++consecutive == 24) rate = next
    }
}

internal fun streamResolution(width: Int, height: Int): String? = when {
    width >= 7680 && height >= 4320 -> "8K"
    width >= 3840 && height >= 2160 -> "4K"
    height > 0 -> "${height}p"
    else -> null
}

internal fun streamRate(declared: Float, inferred: Int): Int? =
    (if (declared.isFinite() && declared > 0) declared.roundToInt() else inferred).takeIf { it in 1..240 }

// screen: docs/screens/live-tv.screen.md#behaviours
/** Fixed badge slots stay on the playing picture, independent of the guide cursor. */
@androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
internal class StreamBadges(context: Context) : LinearLayout(context) {
    private fun dp(n: Int) = (n * resources.displayMetrics.density).roundToInt()
    private val slots = List(5) {
        TextView(context).apply {
            typeface = resources.getFont(R.font.allo)
            fontVariationSettings = "'wght' 620"
            setTextSize(android.util.TypedValue.COMPLEX_UNIT_PX, resources.getDimension(R.dimen.duration_size))
            setTextColor(context.getColor(R.color.foreground))
            setSingleLine()
            gravity = Gravity.CENTER
            setPadding(dp(7), 0, dp(7), 0)
            background = GradientDrawable().apply {
                cornerRadius = resources.getDimension(R.dimen.radius_control) / 2
                setColor(context.getColor(R.color.duration_ink))
                setStroke(dp(1), context.getColor(R.color.glass_rim))
            }
            visibility = GONE
        }.also { addView(it, LayoutParams(-2, dp(24)).apply { marginStart = dp(5) }) }
    }
    private var video: Format? = null
    private var audio: Format? = null
    private var fps: Int? = null

    fun update(player: VideoSurface) {
        val picture = player.videoFormat
        val sound = player.audioFormat
        val rate = streamRate(picture?.frameRate ?: -1f, player.inferredRate)
        if (picture === video && sound === audio && fps == rate) return
        video = picture
        audio = sound
        fps = rate
        val range = when {
            picture?.sampleMimeType == "video/dolby-vision" -> "Dolby Vision"
            picture?.colorInfo?.colorTransfer == C.COLOR_TRANSFER_HLG -> "HLG"
            picture?.colorInfo?.colorTransfer == C.COLOR_TRANSFER_ST2084 -> "HDR"
            else -> null
        }
        val layout = when (sound?.channelCount) {
            1 -> context.getString(R.string.mono)
            2 -> context.getString(R.string.stereo)
            6 -> "5.1"
            8 -> "7.1"
            else -> null
        }
        val labels = listOfNotNull(
            picture?.let { streamResolution(it.width, it.height) },
            rate?.let { context.getString(R.string.live_frame_rate, it) },
            range, layout, sound?.let { audioName(it.codecs, it.sampleMimeType) }
        )
        slots.forEachIndexed { index, slot ->
            slot.text = labels.getOrNull(index)
            slot.visibility = if (index < labels.size) VISIBLE else GONE
        }
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val limit = MeasureSpec.getSize(widthMeasureSpec)
        var used = 0
        for (slot in slots) {
            if (slot.text.isEmpty()) continue
            val params = slot.layoutParams as LayoutParams
            used += slot.paint.measureText(slot.text.toString()).toInt() + slot.paddingStart + slot.paddingEnd + params.marginStart
            slot.visibility = if (used <= limit || MeasureSpec.getMode(widthMeasureSpec) == MeasureSpec.UNSPECIFIED) VISIBLE else GONE
        }
        super.onMeasure(widthMeasureSpec, heightMeasureSpec)
    }
}
