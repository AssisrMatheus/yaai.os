package os.yaai.tv

import android.content.Context
import android.graphics.Outline
import android.graphics.drawable.GradientDrawable
import android.view.View
import android.view.ViewOutlineProvider
import android.widget.FrameLayout
import androidx.media3.common.text.Cue
import androidx.media3.ui.SubtitleView

// screen: docs/screens/tv-settings.screen.md#subtitles
// A small picture drawn with the playback rules, so a choice is judged before it is saved.
@androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
internal class SubtitleSample(context: Context) : FrameLayout(context) {
    private val text = SubtitleView(context)
    private var look = SubtitleLook()

    init {
        importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_NO_HIDE_DESCENDANTS
        // Dusk above, warm light below: the line sits on the bright part, where legibility is decided.
        background = GradientDrawable(GradientDrawable.Orientation.TOP_BOTTOM,
            intArrayOf(context.getColor(R.color.caption_sample_top), context.getColor(R.color.caption_sample_bottom)))
        val radius = 14 * resources.displayMetrics.density
        outlineProvider = object : ViewOutlineProvider() {
            override fun getOutline(view: View, outline: Outline) = outline.setRoundRect(0, 0, view.width, view.height, radius)
        }
        clipToOutline = true
        addView(text, LayoutParams(-1, -1))
        text.setCues(listOf(Cue.Builder().setText(context.getString(R.string.subtitle_sample)).build()))
    }

    fun show(value: SubtitleLook) {
        look = value
        if (height > 0) text.wear(look, height, 0)
    }

    override fun onMeasure(widthMeasureSpec: Int, heightMeasureSpec: Int) {
        val width = MeasureSpec.getSize(widthMeasureSpec)
        val height = width * 9 / 16
        super.onMeasure(MeasureSpec.makeMeasureSpec(width, MeasureSpec.EXACTLY), MeasureSpec.makeMeasureSpec(height, MeasureSpec.EXACTLY))
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) {
        super.onSizeChanged(w, h, oldw, oldh)
        if (h > 0) text.wear(look, h, 0)
    }
}
