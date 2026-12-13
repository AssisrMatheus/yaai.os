package os.yaai.tv

import android.app.Instrumentation
import android.content.Intent
import android.os.SystemClock
import android.view.KeyEvent
import android.widget.TextView
import org.json.JSONObject

// screen: docs/screens/livestreams.screen.md
/** Deliberately deliver history after the first focused stream. No account or network required. */
internal fun Instrumentation.checkStreams() {
    val host = startActivitySync(Intent(targetContext, HomeActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
    waitForIdleSync()
    lateinit var page: StreamsPage
    var played = ""
    fun waitFor(label: String, test: () -> Boolean) {
        val deadline = SystemClock.uptimeMillis() + 4000
        while (SystemClock.uptimeMillis() < deadline) {
            var ready = false
            runOnMainSync { ready = test() }
            if (ready) return
            SystemClock.sleep(20)
        }
        error("Missing $label")
    }
    fun key(code: Int) {
        runOnMainSync { check(page.key(KeyEvent(KeyEvent.ACTION_DOWN, code))) }
        waitForIdleSync()
    }
    fun card(name: String) = waitFor(name) { host.currentFocus?.contentDescription?.startsWith(name) == true }
    fun channels(source: String) = List(12) { index ->
        JSONObject().put("title", "$source $index").put("source", source).put("id", index.toString())
            .put("author", "Channel $index").put("language", if (index % 2 == 0) "fr" else "en")
            .put("viewers", 500 + index)
    }
    runOnMainSync {
        page = StreamsPage(host, { 1.1f }, { false }, {}, {}, {}, { game ->
            page.submit("category:$game", channels("twitch"))
        }, { played = it.getString("title") })
        page.open(true)
        page.submit("following", channels("twitch"))
        page.submit("categories", List(10) { JSONObject().put("id", "$it").put("title", "Game $it") })
        page.finish()
    }
    try {
        waitFor("first row") { host.window.decorView.findViewsWithTextForStreams("twitch 0") }
        key(22)
        card("twitch 0")
        key(22)
        card("twitch 1")
        runOnMainSync { host.findViewById<android.view.View>(R.id.streams).requestFocusFromTouch() }
        runOnMainSync { page.submit("history", channels("youtube")) }
        waitFor("late shelf") { host.window.decorView.findViewsWithTextForStreams("youtube 0") }
        runOnMainSync { page.restore() }
        card("twitch 1")
        key(KeyEvent.KEYCODE_BUTTON_A)
        check(played == "twitch 1")
        key(20)
        card("Game 1")
        key(KeyEvent.KEYCODE_BUTTON_A)
        waitFor("filters") { (host.currentFocus as? TextView)?.text == host.getString(R.string.live_language) }
        waitFor("results") { host.window.decorView.findViewsWithTextForStreams("twitch 0") }
        key(20)
        card("twitch 0")
        key(KeyEvent.KEYCODE_BUTTON_B)
        card("Game 1")
    } finally {
        runOnMainSync { page.destroy() }
    }
}

private fun android.view.View.findViewsWithTextForStreams(label: String): Boolean {
    val matches = arrayListOf<android.view.View>()
    findViewsWithText(matches, label, android.view.View.FIND_VIEWS_WITH_TEXT)
    return matches.any { it.isShown }
}
