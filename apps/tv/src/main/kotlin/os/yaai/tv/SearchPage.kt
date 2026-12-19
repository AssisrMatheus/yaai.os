package os.yaai.tv

import org.json.JSONObject

// Transient display data only. Rust owns provider identities and source reconciliation.
// screen: docs/screens/tv-search.screen.md
internal data class SearchChoice(val provider: String, val index: Int)

internal class SearchPage(
    val ticket: Long, val text: String, libraryEnabled: Boolean = true, accountEnabled: Boolean = true,
    private val visibleShelves: Set<String>? = null
) {
    private var states = if (libraryEnabled) listOf("pending", "pending") else emptyList()
    private var youtube = if (accountEnabled) "pending" else "disabled"
    var videos: JSONObject? = null
        private set
    // screen: docs/screens/tv-search.screen.md#filters
    /** Paid-promotion answers by video ID. A null answer is a lookup that failed. */
    val sponsored = HashMap<String, Boolean?>()
    val sponsorAsked = HashSet<String>()
    var rows = emptyList<JSONObject>()
        private set
    val pending get() = "pending" in states
    // screen: docs/screens/tv-home.screen.md#for-you
    var followHomeLead = false
    fun readyForHome(order: List<String>) = homeReady(order, rows.map { it.optString("shelf", "resume") }, pending, youtube == "pending")
    // screen: docs/screens/tv-search.screen.md#data
    var channels = emptyList<JSONObject>()
        private set
    /** Twitch broadcasts and TV stations by service, absent while that service is pending. */
    val broadcasts = mutableMapOf<String, List<HomeLiveCard>>()
    val broadcastFailures = mutableSetOf<String>()
    var broadcastsExpected = 0
    /** The channel whose uploads narrow the grid until Back. */
    var scope: JSONObject? = null
    /** Uploads already read for a channel, by channel id, as positions in the video list. */
    val uploads = mutableMapOf<String, List<Int>>()
    /** Uploads the search itself did not return. They stay out of the unscoped grid. */
    val uploadOnly = HashSet<Int>()
    val searching get() = pending || youtube == "pending" || broadcasts.size < broadcastsExpected
    /** Videos in the first answer. Later pages follow the ranked grid instead of joining it. */
    var firstVideos = 0
        private set
    var laterPages = 0
        private set
    /** A thin first page asks for one more on its own, once. */
    var topUpAsked = false

    fun library(result: JSONObject): Boolean {
        val flags = result.optJSONArray("states")
        val next = if (flags == null) listOf("failed") else List(flags.length()) { flags.getString(it) }
        if (states == next) return false
        states = next
        val page = result.optJSONArray("rows")
        rows = if (page == null) emptyList() else List(page.length()) { page.getJSONObject(it) }.filter {
            val shelf = it.opt("shelf") as? String
            visibleShelves == null || shelf == null || shelf == "for_you" || shelf in visibleShelves
        }
        return true
    }

    fun account(result: JSONObject?) {
        youtube = when {
            result == null || result.optBoolean("signIn") || result.optBoolean("unpaired") -> "offline"
            result.optJSONArray("videos") == null -> "failed"
            else -> "ready"
        }
        videos = result?.takeIf { youtube == "ready" }
        val found = videos?.optJSONArray("channels")
        channels = if (found == null) emptyList() else List(found.length(), found::getJSONObject)
        firstVideos = videos?.optJSONArray("videos")?.length() ?: 0
        laterPages = 0
    }

    /** Keep a channel's uploads playable beside the results without showing them among those. */
    fun uploads(channel: String, result: JSONObject) {
        val start = videos?.optJSONArray("videos")?.length() ?: return
        append(result)
        uploadOnly += start until (videos?.optJSONArray("videos")?.length() ?: start)
        val order = result.getJSONArray("order")
        uploads[channel] = List(order.length(), order::getInt)
    }

    fun append(result: JSONObject) {
        val items = videos?.optJSONArray("videos") ?: return
        val batch = result.getJSONArray("videos")
        laterPages++
        for (i in 0 until batch.length()) items.put(batch.getJSONObject(i))
        videos = JSONObject().put("videos", items)
    }

    fun choices(row: Int): List<SearchChoice> {
        val items = rows.getOrNull(row)?.getJSONArray("choices") ?: return emptyList()
        return List(items.length()) {
            val choice = items.getJSONObject(it)
            SearchChoice(choice.getString("provider"), choice.getInt("index"))
        }
    }

    fun failedServices() = failedServices(states, youtube)

    fun feedback(): Int? = when {
        pending || youtube == "pending" -> R.string.find_pending
        "failed" in states || youtube == "failed" -> R.string.find_failed
        youtube != "ready" && "ready" !in states -> R.string.find_offline
        rows.isEmpty() && (videos?.getJSONArray("videos")?.length() ?: 0) == 0 -> R.string.find_empty
        else -> null
    }
}

// Rust returns the two library states in Plex, Jellyfin order. Never name an ambiguous failure.
internal fun failedServices(states: List<String>, youtube: String): List<Int> = buildList {
    if (states.size == 2) {
        if (states[0] == "failed") add(R.string.plex)
        if (states[1] == "failed") add(R.string.jellyfin)
    } else if ("failed" in states) return emptyList()
    if (youtube == "failed") add(R.string.youtube)
}

// screen: docs/screens/tv-home.screen.md#for-you
// Keep the first visible title through a late arrival, even when two sources merge.
// A null index represents the next YouTube tile in provider order.
internal fun homeOrder(rows: List<List<SearchChoice>>, videos: Int, first: SearchChoice?,
                       grouped: Boolean = false, videoFirst: Boolean = false): List<Int?> {
    val lead = rows.indexOfFirst { first in it }
    val local = rows.indices.toMutableList()
    if (lead > 0) local.add(0, local.removeAt(lead))
    if (grouped) {
        val feed = List<Int?>(videos) { null }
        return if (videoFirst) feed + local else local + feed
    }
    return buildList {
        for (i in 0 until maxOf(local.size, videos)) {
            if (lead < 0 && i < videos) add(null)
            local.getOrNull(i)?.let { add(it) }
            if (lead >= 0 && i < videos) add(null)
        }
    }
}

// screen: docs/screens/tv-search.screen.md#states
// Provider row indices are meaningful only inside one request.
internal fun continuesPress(previous: Long?, ticket: Long, held: SearchChoice?, choices: List<SearchChoice>?): Boolean =
    previous == ticket && held != null && held in choices.orEmpty()

// screen: docs/screens/tv-home.screen.md#for-you
/** A fresh grid starts with two rows. Always include the focus row and its successor. */
internal fun homeBatch(size: Int, columns: Int, attached: Int, focus: Int): Int {
    val row = focus.coerceAtLeast(0) / columns
    val required = if (row == 0) 2 * columns else (row + 3) * columns
    return minOf(size, maxOf(attached, required))
}

// screen: docs/screens/tv-home.screen.md#for-you
internal fun homeReady(order: List<String>, library: List<String>, pending: Boolean, accountPending: Boolean): Boolean {
    if (!pending) return library.isNotEmpty() || !accountPending
    val preferred = order.firstOrNull { it.startsWith("library:") }?.substringAfter(':') ?: "resume"
    return preferred in library
}
