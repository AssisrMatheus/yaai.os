package os.yaai.tv

import android.graphics.BitmapFactory
import android.util.TypedValue
import android.view.LayoutInflater
import android.view.View
import android.widget.Button
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import java.util.concurrent.Executor

// screen: docs/screens/tv-home.screen.md#getting-started-and-recovery
// screen: docs/screens/livestreams.screen.md#states
internal class ServiceSetup(val view: View, private val art: ImageView, private val worker: Executor) {
    private val title = view.findViewById<TextView>(R.id.setup_title)
    private val detail = view.findViewById<TextView>(R.id.setup_detail)
    private val actions = view.findViewById<LinearLayout>(R.id.setup_actions)

    fun show(heading: Int, description: Int, labels: List<Int>, scale: Float): List<Button> {
        if (view.visibility != View.VISIBLE) {
            art.visibility = View.VISIBLE
            val resources = view.resources
            worker.execute {
                val lake = BitmapFactory.decodeResource(resources, R.drawable.setup_lake)
                view.post {
                    if (view.isAttachedToWindow && view.visibility == View.VISIBLE) art.setImageBitmap(lake)
                }
            }
        }
        title.setText(heading)
        detail.setText(description)
        actions.removeAllViews()
        val buttons = labels.map { label ->
            val button = LayoutInflater.from(view.context).inflate(R.layout.setup_action, actions, false) as Button
            button.setText(label)
            actions.addView(button)
            button
        }
        view.visibility = View.VISIBLE
        refresh(scale)
        return buttons
    }

    fun describe(message: Int) = detail.setText(message)

    fun refresh(scale: Float) {
        for (text in listOf(title, detail) + List(actions.childCount) { actions.getChildAt(it) as Button }) {
            val base = text.getTag(R.id.base_text_size) as? Float ?: text.textSize.also { text.setTag(R.id.base_text_size, it) }
            text.setTextSize(TypedValue.COMPLEX_UNIT_PX, base * scale)
        }
    }

    fun hide() {
        art.visibility = View.GONE
        art.setImageDrawable(null)
        view.visibility = View.GONE
        actions.removeAllViews()
    }
}
