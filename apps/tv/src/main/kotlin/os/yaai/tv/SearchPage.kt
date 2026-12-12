package os.yaai.tv

import org.json.JSONObject

// Transient display data only. Rust owns provider identities and source reconciliation.
// screen: docs/screens/tv-search.screen.md
internal data class SearchChoice(val provider: String, val index: Int)

internal class SearchPage(val ticket: Long, val text: String, libraryEnabled: Boolean = true, accountEnabled: Boolean = true) {
    private var states = if (libraryEnabled) listOf("pending", "pending") else emptyList()
    private var youtube = if (accountEnabled) "pending" else "disabled"
    var videos: JSONObject? = null
        private set
    var rows = emptyList<JSONObject>()
        private set
    val pending get() = "pending" in states

    fun library(result: JSONObject): Boolean {
        val flags = result.optJSONArray("states")
        val next = if (flags == null) listOf("failed") else List(flags.length()) { flags.getString(it) }
        if (states == next) return false
        states = next
        val page = result.optJSONArray("rows")
        rows = if (page == null) emptyList() else List(page.length()) { page.getJSONObject(it) }
        return true
    }

    fun account(result: JSONObject?) {
        youtube = when {
            result == null || result.optBoolean("signIn") -> "offline"
            result.optJSONArray("videos") == null -> "failed"
            else -> "ready"
        }
        videos = result?.takeIf { youtube == "ready" }
    }

    fun choices(row: Int): List<SearchChoice> {
        val items = rows.getOrNull(row)?.getJSONArray("choices") ?: return emptyList()
        return List(items.length()) {
            val choice = items.getJSONObject(it)
            SearchChoice(choice.getString("provider"), choice.getInt("index"))
        }
    }

    fun feedback(): Int? = when {
        pending || youtube == "pending" -> R.string.find_pending
        "failed" in states || youtube == "failed" -> R.string.find_failed
        youtube != "ready" && "ready" !in states -> R.string.find_offline
        rows.isEmpty() && (videos?.getJSONArray("videos")?.length() ?: 0) == 0 -> R.string.find_empty
        else -> null
    }
}
