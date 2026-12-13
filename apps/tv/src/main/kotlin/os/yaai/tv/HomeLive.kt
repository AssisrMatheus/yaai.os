package os.yaai.tv

import org.json.JSONArray
import org.json.JSONObject

// screen: docs/screens/tv-home.screen.md#for-you
internal data class HomeLiveCard(val shelf: Shelf, val key: String, val record: JSONObject, val station: Boolean) {
    val identity get() = shelf.key to key
}

// A Home request owns the source records. History orders confirmed broadcasts but cannot supply playback.
internal class HomeLive(private val historyTitle: String) {
    var state = StreamsState()
    var revision = 0L
    private val records = mutableMapOf<String, Map<String, JSONObject>>()
    var stations = emptyList<HomeLiveCard>()
    val cards: List<HomeLiveCard> get() {
        val shelf = Shelf("streams:history", historyTitle)
        val returns = state.returns().mapNotNull { item ->
            records[item.feed]?.get(item.key)?.let { HomeLiveCard(shelf, item.key, it, false) }
        }
        return returns + stations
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
}
