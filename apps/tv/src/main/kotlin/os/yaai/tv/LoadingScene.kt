package os.yaai.tv

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.util.AttributeSet
import android.view.View

// spec: docs/architecture/vision.md#loading-and-density
internal fun mediaColumns(density: Int, sidebar: Boolean) =
    density.coerceIn(4, 6) - if (sidebar) 2 else 1

internal fun artWidth(available: Int, columns: Int, inset: Int) =
    (available / columns.coerceAtLeast(1) - inset).coerceAtLeast(1)

internal fun featureHeight(columns: Int) = when (columns) {
    3 -> R.dimen.feature_short
    4 -> R.dimen.feature_compact
    5 -> R.dimen.feature_regular
    else -> R.dimen.feature_expanded
}

internal fun videoHeight(columns: Int) =
    if (columns == 3) R.dimen.feature_short_video else R.dimen.feature_video

// screen: docs/screens/tv-home.screen.md#states
/** A single retained drawing, without dummy controls, image requests or a frame loop. */
internal class LoadingScene(context: Context, attrs: AttributeSet) : View(context, attrs) {
    enum class Layout { HOME, GRID, APPS }
    private val dp = resources.displayMetrics.density
    private val ink = Paint(Paint.ANTI_ALIAS_FLAG).apply { color = context.getColor(R.color.surface) }
    private val radius = resources.getDimension(R.dimen.radius_art)
    private var layout = Layout.GRID
    private var columns = 4
    private var scale = 1f
    private var sidebar = 0

    fun show(kind: Layout, count: Int, size: Float, leading: Int = 0) {
        layout = kind
        columns = count
        scale = size
        sidebar = leading
        visibility = VISIBLE
        invalidate()
    }

    override fun onDraw(canvas: Canvas) {
        val available = width - sidebar
        val pitch = available.toFloat() / columns
        val w = artWidth(available, columns, (18 * dp).toInt()).toFloat()
        val h = w * 9 / 16
        fun shape(x: Float, y: Float, width: Float, height: Float, opacity: Int = 255) {
            ink.alpha = opacity
            canvas.drawRoundRect(x, y, x + width, y + height, radius, radius, ink)
        }
        var y = 10 * dp
        if (layout == Layout.HOME) {
            val feature = resources.getDimension(featureHeight(columns))
            val preview = resources.getDimension(videoHeight(columns))
            shape(0f, y + feature * 0.19f, width * 0.44f, 36 * dp)
            shape(0f, y + feature * 0.45f, width * 0.29f, 16 * dp, 175)
            shape(0f, y + feature * 0.66f, 144 * dp, 42 * dp)
            shape(156 * dp, y + feature * 0.66f, 110 * dp, 42 * dp, 175)
            shape(width - preview * 16 / 9, y + (feature - preview) / 2, preview * 16 / 9, preview)
            y += feature
            shape(0f, y + 16 * dp, 128 * dp, 21 * dp)
            y += 51 * dp
        }
        while (y < height) {
            for (index in 0 until columns) {
                val x = sidebar + index * pitch + (pitch - w) / 2
                if (layout == Layout.APPS) {
                    shape(x, y, w, 114 * dp)
                } else {
                    shape(x, y, w, h)
                    shape(x, y + h + 9 * dp, w * 0.83f, 11 * dp * scale, 210)
                    shape(x, y + h + 26 * dp, w * 0.56f, 10 * dp * scale, 155)
                }
            }
            y += if (layout == Layout.APPS) 126 * dp else h + (54 * scale + 10) * dp
        }
    }
}

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
internal class PlaybackWait(context: Context, attrs: AttributeSet) : android.widget.ProgressBar(context, attrs) {
    private val reveal = Runnable { visibility = VISIBLE }
    private var waiting = false

    fun pending(value: Boolean) {
        if (waiting == value) return
        waiting = value
        if (value) postDelayed(reveal, 220L) else {
            removeCallbacks(reveal)
            visibility = GONE
        }
    }

    override fun onDetachedFromWindow() {
        pending(false)
        super.onDetachedFromWindow()
    }
}
