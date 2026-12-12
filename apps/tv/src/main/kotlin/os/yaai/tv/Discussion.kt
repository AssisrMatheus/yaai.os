package os.yaai.tv

import android.app.Activity
import android.app.AlertDialog
import org.json.JSONObject

// screen: docs/screens/youtube-home.screen.md#tv-discussion
internal class Discussion(
    private val host: Activity,
    private val send: (Int, Int, Long, String) -> Unit
) {
    private class Page {
        val rows = mutableListOf<JSONObject>()
        var focus = 0
        var more = false
    }

    private var top = Page()
    private var replies = Page()
    private var sheet: AlertDialog? = null
    private var video = ""
    private var ticket = 0L

    fun close() {
        ticket++
        sheet?.dismiss()
        sheet = null
        video = ""
        top = Page()
        replies = Page()
    }

    fun open(id: String) {
        close()
        video = id
        request(20, 0)
    }

    private fun request(action: Int, index: Int) {
        sheet?.dismiss()
        sheet = AlertDialog.Builder(host).setMessage(R.string.comments_loading)
            .setOnCancelListener { close() }.show()
        send(action, index, ++ticket, video)
    }

    private fun title(row: JSONObject) = listOf("author", "published")
        .filterNot(row::isNull).map { row.getString(it) }.joinToString("  ·  ")

    private fun back(page: Page) {
        if (page === replies) list(top) else close()
    }

    fun receive(id: Long, action: Int, result: JSONObject) {
        if (ticket != id || video.isEmpty()) return
        sheet?.dismiss()
        val page = if (action in listOf(22, 23, 25, 27)) replies else top
        if (result.optBoolean("error")) {
            sheet = AlertDialog.Builder(host).setMessage(R.string.comments_failed)
                .setPositiveButton(android.R.string.ok) { _, _ -> close() }
                .setOnCancelListener { close() }.show()
            return
        }
        if (result.has("liked")) {
            // A vote consumes its capability. A fresh read is needed to vote again.
            page.rows[page.focus].remove("vote")
            list(page)
            return
        }
        val rows = result.optJSONArray("rows")
        val offset = page.rows.size
        if (rows != null) for (i in 0 until rows.length()) page.rows.add(rows.getJSONObject(i))
        if (page.rows.isEmpty()) {
            val reason = if (result.optBoolean("disabled")) R.string.comments_disabled else R.string.comments_empty
            sheet = AlertDialog.Builder(host).setMessage(reason)
                .setPositiveButton(android.R.string.ok) { _, _ -> back(page) }
                .setOnCancelListener { back(page) }.show()
            return
        }
        page.focus = offset.coerceAtMost(page.rows.lastIndex)
        page.more = result.optBoolean("more") && page.rows.size > offset
        list(page)
    }

    private fun list(page: Page) {
        val thread = page === replies
        val labels = page.rows.map { row ->
            val body = row.getString("body").replace('\n', ' ')
            val sample = if (body.codePointCount(0, body.length) > 96)
                body.substring(0, body.offsetByCodePoints(0, 96)) + "…" else body
            listOf(title(row), sample).filter(String::isNotBlank).joinToString("\n")
        }.toMutableList()
        if (page.more) labels.add(host.getString(R.string.yt_more))
        val dialog = AlertDialog.Builder(host)
            .setTitle(if (thread) R.string.replies else R.string.comments)
            .setItems(labels.toTypedArray()) { _, index ->
                if (index == page.rows.size) request(if (thread) 23 else 21, 0)
                else {
                    page.focus = index
                    detail(page)
                }
            }
            .setOnCancelListener { back(page) }.show()
        sheet = dialog
        dialog.listView.setSelection(page.focus)
    }

    private fun detail(page: Page) {
        val row = page.rows[page.focus]
        val builder = AlertDialog.Builder(host).setTitle(title(row)).setMessage(row.getString("body"))
            .setOnCancelListener { list(page) }
            .setNegativeButton(android.R.string.ok) { _, _ -> list(page) }
        if (row.getBoolean("replies")) builder.setPositiveButton(R.string.replies) { _, _ ->
            replies = Page()
            request(22, page.focus)
        }
        if (!row.isNull("vote")) {
            val like = row.getBoolean("vote")
            builder.setNeutralButton(if (like) R.string.yt_like else R.string.yt_unlike) { _, _ ->
                request((if (like) 24 else 26) + (if (page === replies) 1 else 0), page.focus)
            }
        }
        sheet = builder.show()
    }
}
