package os.yaai.tv

import android.content.Context
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.util.TypedValue
import android.view.View

// spec: docs/architecture/vision.md#native-roles
/** Resolved once when binding a component, never on a playback tick. */
internal class VisionAccent(context: Context, val primary: Int = context.viewerPrimary()) {
    private val ink = context.getColor(R.color.background)
    val canvas = intArrayOf(mix(ink, 24), mix(ink, 9), ink)
    val navigation = mix(ink, 6) and 0xFFFFFF or 0xD2000000.toInt()

    fun atmosphere(sample: Int) = mix(sample, 35)

    private fun mix(base: Int, percent: Int): Int {
        fun channel(a: Int, b: Int) = (a * (100 - percent) + b * percent + 50) / 100
        return Color.rgb(channel(Color.red(base), Color.red(primary)),
            channel(Color.green(base), Color.green(primary)), channel(Color.blue(base), Color.blue(primary)))
    }

    fun tintCanvas(view: View) {
        (view.background.mutate() as GradientDrawable).colors = canvas
    }
}

internal fun Context.viewerPrimary(): Int {
    val value = TypedValue()
    return if (theme.resolveAttribute(R.attr.viewerPrimary, value, true)) value.data else getColor(R.color.sea_glass)
}
