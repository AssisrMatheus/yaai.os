package os.yaai.tv

import android.view.LayoutInflater
import android.view.View
import android.widget.Button
import android.widget.LinearLayout
import android.widget.ScrollView

// Keep these indices aligned with Account::browse. Search requires explicit activation.
// screen: docs/screens/youtube-home.screen.md#tv-collections
internal val youtubeSections = listOf(R.string.yt_home, R.string.yt_subscriptions, R.string.yt_later,
    R.string.yt_history, R.string.yt_liked, R.string.yt_lives, R.string.yt_search)

// screen: docs/screens/youtube-home.screen.md#tv-collections
internal fun showWatchLaterShelf(active: Int, section: Int, visibleOnHome: Boolean): Boolean =
    (active == 0 && visibleOnHome) || (active == 1 && section == 0)

// screen: docs/screens/youtube-home.screen.md#tv-collections
/** Running time shelves of Videos → Home, by the name the account worker gives each tile. */
internal val lengthShelves = mapOf("short" to R.string.yt_length_short, "medium" to R.string.yt_length_medium,
    "long" to R.string.yt_length_long)

internal const val LENGTH_SHELF = "length:"

// screen: docs/screens/youtube-home.screen.md#tv-collections
// spec: docs/specs/youtube-source.spec.md#collections
/** The context read that follows a finished Home page (0) or Watch later row (39), whether or not that row loaded. */
internal fun contextReadAfter(kind: Int, active: Int, section: Int, visibleOnHome: Boolean): Int? = when {
    kind == 0 && showWatchLaterShelf(active, section, visibleOnHome) -> 39
    (kind == 0 || kind == 39) && active == 1 && section == 0 -> 56
    else -> null
}

// screen: docs/screens/tv-home.screen.md#library
// screen: docs/screens/tv-search.screen.md#view
// screen: docs/screens/youtube-home.screen.md#tv-collections
internal class CollectionSidebar(private val pane: ScrollView) {
    private val rows = pane.getChildAt(0) as LinearLayout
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

    fun show(labels: List<String>, active: Int, scale: Float, motion: Boolean, preview: ((Int) -> Unit)? = null, leave: (() -> Unit)? = null, choose: (Int) -> Unit) {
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
            if (preview != null) button.setOnHoverListener { view, event ->
                when (event.action) {
                    android.view.MotionEvent.ACTION_HOVER_ENTER ->
                        if (view.hasFocus()) preview(index) else view.requestFocusFromTouch()
                    android.view.MotionEvent.ACTION_HOVER_EXIT -> if (view.hasFocus()) leave?.invoke()
                }
                false
            }
            button.setOnClickListener { choose(index) }
            rows.addView(button)
        }
    }

    fun mark(index: Int) {
        current = index
        for (row in 0 until rows.childCount) rows.getChildAt(row).isActivated = row == index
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
