package os.yaai.tv

// screen: docs/screens/tv-search.screen.md
internal fun searchBroadcasts(
    owner: Long,
    query: String,
    liveTv: LiveTv,
    account: TwitchAccount,
    publish: (String, List<HomeLiveCard>, Boolean) -> Unit
) {
    liveTv.search(query) { cards, failed -> publish("tv", cards, failed) }
    account.restore(owner) { status ->
        if (status != TwitchStatus.CONNECTED) {
            publish("twitch", emptyList(), status == TwitchStatus.UNAVAILABLE)
            return@restore
        }
        account.read("search", query) { reply ->
            val rows = reply.optJSONArray("rows")
            val shelf = Shelf("streams:search", "")
            val cards = List(rows?.length() ?: 0) { index ->
                val row = requireNotNull(rows).getJSONObject(index)
                HomeLiveCard(shelf, "twitch:" + row.getString("id"), row, false)
            }
            publish("twitch", cards, rows == null)
        }
    }
}
