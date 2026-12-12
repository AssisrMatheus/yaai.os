package os.yaai.tv

import android.view.View
import android.view.animation.PathInterpolator
import android.widget.GridLayout

// screen: docs/screens/tv-home.screen.md#for-you
// Only the active and preceding row participate. Never resize the grid on horizontal input.
internal class DiscoveryRail(private val caption: View) {
    private val title = caption.findViewById<android.widget.TextView>(R.id.rail_title)
    private val meta = caption.findViewById<android.widget.TextView>(R.id.rail_meta)

    fun describe(card: android.widget.Button) {
        title.text = card.getTag(R.id.detail_title) as? String ?: card.text.lineSequence().first()
        meta.text = listOfNotNull(card.getTag(R.id.kicker) as? String, card.getTag(R.id.byline) as? String)
            .joinToString(caption.context.getString(R.string.metadata_separator)).replace(" · ", caption.context.getString(R.string.metadata_separator))
    }

    private val ring = android.graphics.drawable.GradientDrawable().apply {
        cornerRadius = caption.resources.getDimension(R.dimen.radius_control)
        setStroke((caption.resources.displayMetrics.density * 2).toInt(), caption.context.getColor(R.color.selected))
    }
    private var outlined: View? = null
    private val ease = PathInterpolator(0.215f, 0.61f, 0.355f, 1f)
    private val affected = mutableListOf<View>()
    private var first: View? = null

    fun clear() {
        outlined?.overlay?.remove(ring)
        outlined = null
        caption.visibility = View.GONE
        affected.forEach {
            it.animate().cancel()
            it.translationX = 0f
            it.translationY = 0f
            it.scaleX = 1f
            it.scaleY = 1f
            ((it as? android.widget.Button)?.compoundDrawables?.get(1) as? TileArt)?.magnification = 1f
            it.clipBounds = null
            it.alpha = 1f
            it.isActivated = false
        }
        affected.clear()
        first = null
    }

    fun position(grid: GridLayout, index: Int, motion: Boolean): Int {
        val columns = grid.columnCount
        val card = grid.getChildAt(index) as? android.widget.Button
        if (index < columns || card == null || card.width <= 0 || columns < 2) {
            clear()
            return 0
        }
        val start = index - index % columns
        val count = minOf(columns, grid.childCount - start)
        val same = first === grid.getChildAt(start) && affected.size == columns + count
        if (!same) {
            clear()
            first = grid.getChildAt(start)
            for (i in start - columns until start + count) {
                val item = grid.getChildAt(i)
                affected.add(item)
                if (i < start) item.alpha = 0f
            }
        }
        val gap = (card.layoutParams as GridLayout.LayoutParams).leftMargin * 2f
        val imageHeight = card.paddingTop * 2 + (card.compoundDrawables[1]?.bounds?.height() ?: 0)
        if (imageHeight <= 0) {
            clear()
            return 0
        }
        val reserve = (title.lineHeight + meta.lineHeight + gap * 2.4f)
        val maximum = (2 * card.height + gap - reserve) / imageHeight
        val zoom = minOf(grid.width * 0.47f / card.width, maximum).coerceAtLeast(1f)
        val neighbor = minOf(1.28f, (imageHeight * zoom - gap) / card.height)
        val extra = (imageHeight * zoom + reserve - card.height).toInt()
        if (outlined !== card) {
            outlined?.overlay?.remove(ring)
            outlined = card
            card.overlay.add(ring)
        }
        ring.setBounds(0, 0, card.width, imageHeight)
        caption.translationY = imageHeight * zoom + gap * 1.4f
        caption.visibility = View.VISIBLE
        describe(card)
        val lead = gap / 2 + (grid.width - gap - card.width * zoom) *
            (index - start) / (columns - 1f)
        for (i in start until start + count) {
            val item = grid.getChildAt(i)
            val factor = if (i == index) zoom else neighbor
            val x = lead + (i - index) * (card.width * neighbor + gap) +
                if (i > index) card.width * (zoom - neighbor) else 0f
            val dx = x - item.left
            val dy = -extra.toFloat()
            item.isActivated = i == index
            item.clipBounds = if (i == index) android.graphics.Rect(0, 0, item.width, imageHeight) else null
            ((item as? android.widget.Button)?.compoundDrawables?.get(1) as? TileArt)?.magnification = factor
            item.pivotX = 0f
            item.pivotY = 0f
            if (same && motion) {
                item.animate().translationX(dx).translationY(dy).scaleX(factor).scaleY(factor)
                    .setInterpolator(ease).setDuration(135).start()
            } else {
                item.animate().cancel()
                item.translationX = dx
                item.translationY = dy
                item.scaleX = factor
                item.scaleY = factor
            }
        }
        return extra
    }
}
