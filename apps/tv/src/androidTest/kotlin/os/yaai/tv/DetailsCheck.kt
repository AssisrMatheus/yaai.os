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
    checkChannelReturn(host)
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

// screen: docs/screens/youtube-home.screen.md#tv-collections
private fun Instrumentation.checkChannelReturn(host: android.app.Activity) {
    val visit = ChannelVisit(JSONObject().put("ticket", 1).put("name", "Channel").put("subscribed", false), "", true)
    repeat(40) { row ->
        val items = org.json.JSONArray()
        repeat(60) { column ->
            items.put(JSONObject().put("id", "$column").put("video", "$column").put("title", "$row / $column"))
        }
        visit.playlist(JSONObject().put("videos", items).put("title", "Playlist $row"))
    }
    lateinit var panel: ChannelPage
    var played: JSONObject? = null
    fun open() {
        runOnMainSync {
            panel = ChannelPage(host, visit, 1.2f, false, false, { _, _, _ -> null }, { false }, { _, _ -> }) { item, row ->
                check(row.size == 60)
                played = item
            }
            panel.present()
        }
        awaitFocus { panel.window?.decorView?.hasWindowFocus() == true && panel.currentFocus != null }
    }
    fun location(): List<Int> {
        val xy = IntArray(2)
        runOnMainSync { checkNotNull(panel.currentFocus).getLocationOnScreen(xy) }
        return xy.toList()
    }
    open()
    repeat(12) { sendKeyDownUpSync(KeyEvent.KEYCODE_DPAD_DOWN) }
    repeat(15) { sendKeyDownUpSync(KeyEvent.KEYCODE_DPAD_RIGHT) }
    val expected = visit.rows[11].items[15]
    awaitFocus { panel.currentFocus?.tag === expected }
    val before = location()
    sendKeyDownUpSync(KeyEvent.KEYCODE_DPAD_CENTER)
    awaitFocus { played === expected && !panel.isShowing }
    open()
    awaitFocus { panel.currentFocus?.tag === expected }
    check(location() == before) { "Returned to ${location()} instead of $before" }
    sendKeyDownUpSync(KeyEvent.KEYCODE_BACK)
    awaitFocus { !panel.isShowing }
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
