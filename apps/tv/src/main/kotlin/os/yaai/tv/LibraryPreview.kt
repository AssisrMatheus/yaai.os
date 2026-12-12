package os.yaai.tv

import android.graphics.Bitmap
import android.view.View
import android.widget.TextView

// screen: docs/screens/tv-home.screen.md#library
internal class LibraryPreview(private val root: View, private val backdrop: HomeBackdrop, private val bar: NavigationBar) {
    private val title = root.findViewById<TextView>(R.id.library_title)
    private val context = root.findViewById<TextView>(R.id.library_context)
    private val summary = root.findViewById<TextView>(R.id.library_overview)

    fun describe(name: String, detail: String, overview: String, scale: Float, compact: Boolean) {
        root.visibility = View.VISIBLE
        val height = ((if (compact) 94 else 128) * root.resources.displayMetrics.density).toInt()
        if (root.layoutParams.height != height) root.layoutParams = root.layoutParams.apply { this.height = height }
        title.textSize = 32 * scale
        title.text = name
        context.textSize = 16 * scale
        context.text = detail
        context.visibility = if (detail.isEmpty()) View.GONE else View.VISIBLE
        summary.textSize = 15 * scale
        summary.text = overview
        summary.visibility = if (compact || overview.isBlank()) View.GONE else View.VISIBLE
    }

    fun pending(sample: Bitmap?) {
        backdrop.placeholder(sample)
        bar.sample(null)
    }

    fun picture(image: Bitmap, sample: Bitmap?, motion: Boolean) {
        backdrop.resolve(image, motion)
        bar.sample(sample)
    }

    fun hide() {
        root.visibility = View.GONE
        pending(null)
    }
}
