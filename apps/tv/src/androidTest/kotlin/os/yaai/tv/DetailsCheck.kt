package os.yaai.tv

import android.app.Instrumentation
import android.content.Intent
import android.os.SystemClock
import android.view.KeyEvent
import android.widget.Button
import android.widget.TextView
import android.widget.ScrollView
import org.json.JSONObject

// screen: docs/screens/tv-home.screen.md#queue
/** Exercise real text layout and remote focus, including an absent synopsis. */
internal fun Instrumentation.checkDetails() {
    val host = startActivitySync(Intent(targetContext, HomeActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    waitForIdleSync()
    // screen: docs/screens/tv-home.screen.md#library
    for (watched in listOf(true, false)) {
        var result: Boolean? = null
        lateinit var panel: TitlePage
        runOnMainSync {
            val fields = JSONObject().put("playable", !watched)
            panel = host.titleDetails(Button(host).apply { text = "Title" }, fields, false,
                extra = watchedActions { result = it }) { error("Unexpected play or queue") }
        }
        awaitFocus { panel.listView.hasWindowFocus() }
        repeat(if (watched) 1 else 3) { sendKeyDownUpSync(KeyEvent.KEYCODE_DPAD_DOWN) }
        val label = if (watched) R.string.mark_watched else R.string.mark_unwatched
        awaitFocus { panel.listView.selectedItem == host.getString(label) }
        sendKeyDownUpSync(KeyEvent.KEYCODE_DPAD_CENTER)
        awaitFocus { !panel.isShowing && result == watched }
    }
    for (longTitle in listOf(false, true)) {
        val title = "Long title ".repeat(if (longTitle) 260 else 1).trim()
        val credits = "Artist and album ".repeat(if (longTitle) 1 else 180).trim()
        lateinit var panel: TitlePage
        runOnMainSync {
            val card = Button(host).apply {
                setTag(R.id.detail_title, title)
                setTag(R.id.detail_context_labels, credits)
            }
            panel = host.titleDetails(card, JSONObject(), false) { error("Unexpected action") }
        }
        awaitFocus { panel.listView.hasWindowFocus() && panel.listView.count == 2 }
        runOnMainSync {
            val list = panel.listView
            check(list.count == 2 && list.getItemAtPosition(1) == host.getString(R.string.full_details))
            list.restoreRow(1)
        }
        waitForIdleSync()
        sendKeyDownUpSync(KeyEvent.KEYCODE_DPAD_CENTER)
        lateinit var scroll: ScrollView
        awaitFocus {
            val reader = android.view.inspector.WindowInspector.getGlobalWindowViews()
                .singleOrNull { it.hasWindowFocus() }
            val message = reader?.findViewById<TextView>(android.R.id.message)
            if (message?.text?.toString() != "$title\n\n$credits") return@awaitFocus false
            scroll = generateSequence(message.parent) { it.parent }.filterIsInstance<ScrollView>().firstOrNull()
                ?: return@awaitFocus false
            scroll.canScrollVertically(1)
        }
        sendKeyDownUpSync(KeyEvent.KEYCODE_DPAD_DOWN)
        awaitFocus { scroll.scrollY > 0 }
        sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
        awaitFocus { panel.listView.hasWindowFocus() }
        runOnMainSync {
            check(panel.isShowing && panel.listView.selectedItemPosition == 1)
            panel.dismiss()
        }
    }
}

/** An idle looper may still be waiting for the window manager to assign focus. */
private fun Instrumentation.awaitFocus(ready: () -> Boolean) {
    val deadline = SystemClock.uptimeMillis() + 3000
    while (SystemClock.uptimeMillis() < deadline) {
        var found = false
        runOnMainSync { found = ready() }
        if (found) return
        SystemClock.sleep(20)
    }
    error("Expected focused window did not appear")
}
