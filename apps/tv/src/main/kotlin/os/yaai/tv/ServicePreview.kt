package os.yaai.tv

import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RectF
import android.util.AttributeSet
import android.view.View
import android.widget.TextView

// screen: docs/screens/tv-home.screen.md#library
internal class ServicePreview(private val root: View) {
    private val illustration = root.findViewById<ServiceArtwork>(R.id.service_art)
    private val name = root.findViewById<TextView>(R.id.service_title)
    private val credit = root.findViewById<TextView>(R.id.service_viewer)

    fun present(label: Int, viewer: String, stills: List<Bitmap>, scale: Float, motion: Boolean) {
        root.visibility = View.VISIBLE
        val profile = label == R.string.switch_profile
        name.text = if (profile) viewer else root.context.getString(label)
        name.textSize = 38 * scale
        credit.text = if (profile) "" else viewer
        credit.textSize = 18 * scale
        val person = if (profile) null else root.context.getDrawable(R.drawable.vision_icon_user)?.mutate()?.apply {
            val side = credit.textSize.toInt()
            setBounds(0, 0, side, side)
            setTint(root.context.viewerPrimary())
        }
        credit.compoundDrawablePadding = (credit.textSize / 3).toInt()
        credit.setCompoundDrawablesRelative(person, null, null, null)
        illustration.bind(stills, if (profile) R.drawable.vision_icon_user else R.drawable.vision_icon_library)
        illustration.animate().cancel()
        illustration.alpha = if (motion) 0.55f else 1f
        if (motion) illustration.animate().alpha(1f).setDuration(root.resources.getInteger(R.integer.art_arrival).toLong())
            .setInterpolator(android.view.animation.PathInterpolator(0.215f, 0.61f, 0.355f, 1f)).start()
    }

    fun hide() {
        root.visibility = View.GONE
        illustration.animate().cancel()
        illustration.bind(emptyList(), 0)
    }
}

// Reuse decoded pixels. Only the clipping geometry changes with the pane.
internal class ServiceArtwork(context: Context, attrs: AttributeSet) : View(context, attrs) {
    private val ink = Paint(Paint.FILTER_BITMAP_FLAG)
    private val radius = resources.getDimension(R.dimen.radius_art)
    private val targets = List(3) { RectF() }
    private val mask = Path()
    private var stills = emptyList<Bitmap>()
    private var fallback: android.graphics.drawable.Drawable? = null

    fun bind(images: List<Bitmap>, icon: Int) {
        stills = images
        fallback = if (images.isEmpty() && icon != 0) context.getDrawable(icon)?.mutate()?.apply {
            setTint(context.viewerPrimary())
        } else null
        arrange()
        invalidate()
    }

    override fun onSizeChanged(w: Int, h: Int, oldw: Int, oldh: Int) = arrange()

    private fun arrange() {
        val half = minOf(width, height) / 4
        fallback?.setBounds(width / 2 - half, height / 2 - half, width / 2 + half, height / 2 + half)
        val stack = stills.size >= 3
        val h = minOf(height.toFloat(), (width - radius) * 9f / if (stack) 24 else 16).coerceAtLeast(0f)
        val w = h * 16 / 9
        val side = (h - radius).coerceAtLeast(0f) * 8 / 9
        val x = (width - w - if (stack) side + radius else 0f) / 2
        val y = (height - h) / 2
        targets[0].set(x, y, x + w, y + h)
        targets[1].set(x + w + radius, y, width - x, y + (h - radius) / 2)
        targets[2].set(x + w + radius, y + (h + radius) / 2, width - x, y + h)
        mask.rewind()
        for (index in 0 until if (stack) 3 else 1) {
            mask.addRoundRect(targets[index], radius, radius, Path.Direction.CW)
        }
    }

    override fun onDraw(canvas: Canvas) {
        fallback?.draw(canvas)
        if (stills.isEmpty()) return
        val save = canvas.save()
        canvas.clipPath(mask)
        canvas.drawBitmap(stills[0], null, targets[0], ink)
        if (stills.size >= 3) for (index in 1..2) canvas.drawBitmap(stills[index], null, targets[index], ink)
        canvas.restoreToCount(save)
    }
}
