package os.yaai.tv

import android.view.LayoutInflater
import android.view.View
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ScrollView

// screen: docs/screens/tv-home.screen.md#library
// screen: docs/screens/tv-search.screen.md#view
// screen: docs/screens/youtube-home.screen.md#tv-collections
internal class CollectionSidebar(private val pane: ScrollView) {
    private val rows = pane.findViewById<LinearLayout>(R.id.collection_rows)
    private var current = 0
    val available get() = rows.childCount > 0
    val visible get() = pane.visibility == View.VISIBLE
    val focused get() = pane.hasFocus()
    val width get() = if (visible) (pane.layoutParams as LinearLayout.LayoutParams).let { it.width + it.marginEnd } else 0

    fun collapse() {
        pane.visibility = View.GONE
    }

    fun reveal() {
        if (available) pane.visibility = View.VISIBLE
    }

    fun hide() {
        pane.visibility = View.GONE
        rows.removeAllViews()
        pane.scrollTo(0, 0)
    }

    fun show(labels: List<String>, active: Int, scale: Float, motion: Boolean, preview: ((Int) -> Unit)? = null, choose: (Int) -> Unit) {
        val inflater = LayoutInflater.from(pane.context)
        rows.removeAllViews()
        current = active.coerceIn(0, labels.lastIndex)
        pane.isSmoothScrollingEnabled = motion
        pane.visibility = View.VISIBLE
        labels.forEachIndexed { index, title ->
            val button = inflater.inflate(R.layout.collection_label, rows, false) as Button
            button.text = title
            button.textSize = 17 * scale
            button.isActivated = index == active
            button.setOnFocusChangeListener { view, focused -> view.isSelected = focused; if (focused) preview?.invoke(index) }
            button.setOnClickListener { choose(index) }
            rows.addView(button)
        }
    }

    fun enter() = rows.getChildAt(current)?.requestFocusFromTouch() == true

    fun move(delta: Int): Boolean {
        val target = rows.indexOfChild(rows.focusedChild) + delta
        if (target < 0) return false
        rows.getChildAt(target)?.requestFocusFromTouch()
        return true
    }

    fun activate() {
        rows.focusedChild?.performClick()
    }

    fun refresh(scale: Float) {
        for (index in 0 until rows.childCount) {
            val row = rows.getChildAt(index) as Button
            row.textSize = 17 * scale
            row.setTextColor(pane.context.getColorStateList(R.color.collection_label))
        }
    }
}
