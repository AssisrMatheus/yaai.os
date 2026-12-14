package os.yaai.tv

import android.util.TypedValue
import android.view.LayoutInflater
import android.view.View
import android.widget.Button
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView

// screen: docs/screens/tv-home.screen.md#getting-started-and-recovery
// screen: docs/screens/livestreams.screen.md#states
internal class ServiceSetup(val view: View) {
    private val symbol = view.findViewById<ImageView>(R.id.setup_symbol)
    private val title = view.findViewById<TextView>(R.id.setup_title)
    private val detail = view.findViewById<TextView>(R.id.setup_detail)
    private val actions = view.findViewById<LinearLayout>(R.id.setup_actions)

    fun show(icon: Int, heading: Int, description: Int, labels: List<Int>, scale: Float): List<Button> {
        symbol.setImageResource(icon)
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
        symbol.setColorFilter(view.context.viewerPrimary())
        for (text in listOf(title, detail) + List(actions.childCount) { actions.getChildAt(it) as Button }) {
            val base = text.getTag(R.id.base_text_size) as? Float ?: text.textSize.also { text.setTag(R.id.base_text_size, it) }
            text.setTextSize(TypedValue.COMPLEX_UNIT_PX, base * scale)
        }
    }

    fun hide() {
        view.visibility = View.GONE
        actions.removeAllViews()
    }
}
