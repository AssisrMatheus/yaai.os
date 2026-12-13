package os.yaai.tv

import org.json.JSONArray
import org.json.JSONObject

// screen: docs/screens/tv-home.screen.md#for-you
internal data class HomeLiveCard(val shelf: Shelf, val key: String, val record: JSONObject, val station: Boolean,
                                 val alternatives: List<JSONObject> = emptyList()) {
    val identity get() = shelf.key to key
    fun contains(sourceKey: String) = key == sourceKey || alternatives.any {
        it.optString("source") + ":" + it.optString("id") == sourceKey
    }
}

// A Home request owns the source records. History orders confirmed broadcasts but cannot supply playback.
internal class HomeLive(private val historyTitle: String) {
    var state = StreamsState()
    var revision = 0L
    private val records = mutableMapOf<String, Map<String, JSONObject>>()
    var stations = emptyList<HomeLiveCard>()
    // A matching YouTube tile can arrive before or after the live return shelf.
    fun cards(videos: JSONArray?): List<HomeLiveCard> {
        val shelf = Shelf("streams:history", historyTitle)
        val returns = state.returns()
        if (returns.isEmpty()) return stations
        val extra = mutableMapOf<String, JSONObject>()
        val tiles = buildList {
            for (i in 0 until (videos?.length() ?: 0)) {
                val video = videos?.getJSONObject(i) ?: continue
                if (!video.optBoolean("live")) continue
                val id = video.getString("id")
                val key = "youtube:$id"
                extra[key] = video
                add(StreamItem(key, video.getString("title"), feed = "tiles"))
            }
        }
        fun record(item: StreamItem): JSONObject? {
            if (item.feed != "tiles") return records[item.feed]?.get(item.key)
            val video = extra[item.key] ?: return null
            return JSONObject().put("source", "youtube").put("id", video.getString("id"))
                .put("video", video.getString("id")).put("title", item.title)
                .put("author", video.optString("channel")).put("views", video.opt("views"))
        }
        val cards = broadcastCards(returns + tiles).mapNotNull { item ->
            if (item.feed == "tiles") return@mapNotNull null
            val primary = record(item) ?: return@mapNotNull null
            HomeLiveCard(shelf, item.key, primary, false, item.alternatives.mapNotNull(::record))
        }
        return cards + stations
    }

    fun overlaps(video: JSONObject): Boolean = state.returns().any { item ->
        item.key == "youtube:" + video.getString("id") ||
            (video.optBoolean("live") && item.key.startsWith("twitch:") &&
                item.title.isNotBlank() && item.title.broadcastTitle() == video.getString("title").broadcastTitle())
    }

    fun receive(feed: String, result: JSONObject) {
        val rows = result.optJSONArray("rows")
        val (items, byKey) = streamRecords(feed, if (rows == null) emptyList() else List(rows.length(), rows::getJSONObject))
        records[feed] = byKey
        state = state.receive(feed, items, rows == null)
    }
}

internal fun stationCards(groups: JSONArray) = buildList {
    for (index in 0 until groups.length()) {
        val group = groups.getJSONObject(index)
        val name = group.getString("name")
        val shelf = Shelf("tv:" + group.optString("shelf", name), name)
        val stations = group.getJSONArray("stations")
        for (column in 0 until stations.length()) {
            val station = stations.getJSONObject(column)
            add(HomeLiveCard(shelf, station.getString("id"), station, true))
        }
    }
}.distinctBy { it.key }
