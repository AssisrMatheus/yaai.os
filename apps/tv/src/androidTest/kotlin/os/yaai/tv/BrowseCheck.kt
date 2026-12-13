package os.yaai.tv

import android.app.Instrumentation
import android.view.KeyEvent
import android.view.LayoutInflater
import android.view.View
import android.widget.Button
import android.widget.GridLayout
import android.widget.HorizontalScrollView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView

// screen: docs/screens/tv-home.screen.md#for-you
/** Drive real Android strips with out-of-order page arrivals and no signed-in account. */
internal fun Instrumentation.checkBrowse() {
    runOnMainSync {
        val context = targetContext
        val home = LayoutInflater.from(context).inflate(R.layout.home, null)
        val viewer = home.findViewById<TextView>(R.id.viewer_name)
        val time = home.findViewById<TextView>(R.id.local_time)
        viewer.text = "Home"
        home.measure(View.MeasureSpec.makeMeasureSpec(1920, View.MeasureSpec.EXACTLY),
            View.MeasureSpec.makeMeasureSpec(1080, View.MeasureSpec.EXACTLY))
        home.layout(0, 0, 1920, 1080)
        check(time.left >= viewer.right && time.top + time.baseline == viewer.top + viewer.baseline)
        val root = LinearLayout(context).apply {
            id = R.id.home_content
            layoutParams = LinearLayout.LayoutParams(800, 400)
        }
        root.addView(View(context).apply { id = R.id.collection_pane; visibility = View.GONE })
        root.addView(View(context).apply { id = R.id.catalog_pane; visibility = View.GONE })
        val grid = GridLayout(context).apply {
            columnCount = 4
            alignmentMode = GridLayout.ALIGN_BOUNDS
        }
        root.addView(ScrollView(context).apply { addView(grid, 800, 400) }, 800, 400)
        fun layout() {
            val width = View.MeasureSpec.makeMeasureSpec(800, View.MeasureSpec.EXACTLY)
            val height = View.MeasureSpec.makeMeasureSpec(400, View.MeasureSpec.EXACTLY)
            root.measure(width, height)
            root.layout(0, 0, 800, 400)
        }
        fun cards(row: Int, count: Int) = List(count) {
            Button(context).apply {
                layoutParams = GridLayout.LayoutParams().apply {
                    width = 200
                    height = 120
                    setMargins(0, 0, 0, 0)
                }
                setTag(R.id.browse_shelf, Shelf("yt:$row", "", horizontal = row != 3))
                isFocusableInTouchMode = true
            }
        }
        val shelves = BrowseShelves()
        val first = cards(0, 6) + cards(1, 7) + cards(2, 4)
        shelves.mount(grid, first, 1f, false, false) {}
        layout()
        var index = checkNotNull(shelves.move(0, KeyEvent.KEYCODE_DPAD_DOWN))
        repeat(9) { index = checkNotNull(shelves.move(index, KeyEvent.KEYCODE_DPAD_RIGHT)) }
        check(index == 12 && shelves.nearEnd(index, 4))
        val focus = first[index]
        check(focus.requestFocus())
        shelves.align(grid, index, false)
        val strip = focus.parent.parent as HorizontalScrollView
        val offset = strip.scrollX
        check(offset == 600) { "Expected the fourth visible slot to end at the focused tile, got $offset" }
        shelves.append(grid, cards(2, 3) + cards(1, 4), 1f, false, false) {}
        layout()
        check(focus.hasFocus() && focus.parent.parent === strip && strip.scrollX == offset)
        check(!shelves.nearEnd(index, 4))
        check(shelves.move(index, KeyEvent.KEYCODE_DPAD_RIGHT) == 20)
        check(shelves.move(20, KeyEvent.KEYCODE_DPAD_LEFT) == 12)
        check(shelves.move(12, KeyEvent.KEYCODE_DPAD_DOWN) == 13)
        shelves.append(grid, cards(3, 2) + cards(4, 1), 1f, false, false) {}
        shelves.append(grid, cards(3, 3), 1f, false, false) {}
        layout()
        check(shelves.move(25, KeyEvent.KEYCODE_DPAD_RIGHT) == 27)
        check(shelves.move(24, KeyEvent.KEYCODE_DPAD_DOWN) == 29)
        check(shelves.move(29, KeyEvent.KEYCODE_DPAD_DOWN) == 26)
        shelves.clear()
        check(!shelves.enabled && shelves.move(12, KeyEvent.KEYCODE_DPAD_RIGHT) == null)
    }
}
