package os.yaai.tv

// screen: docs/screens/livestreams.screen.md
internal enum class StreamSection { HOME, FOLLOWING, CATEGORIES }
internal enum class StreamOrder { RECOMMENDED, HIGH, LOW, NEW }
internal enum class StreamShelf { HISTORY, FOLLOWING, GAMES, POPULAR, DISCOVERY, RESULTS }

internal data class StreamItem(
    val key: String,
    val title: String,
    val image: String = "",
    val author: String = "",
    val language: String = "",
    val viewers: Long? = null,
    val started: String = "",
    val game: String = "",
    val category: String? = null,
    val login: String = "",
    val feed: String = "",
    val audience: String? = null,
    val alternatives: List<StreamItem> = emptyList(),
)

internal data class StreamRow(val shelf: StreamShelf, val cards: List<StreamItem>) {
    val portrait get() = shelf == StreamShelf.GAMES
}

internal data class StreamSpot(val row: Int, val column: Int)

// screen: docs/screens/livestreams.screen.md#behaviours
private val titleSpacing = Regex("\\s+")
internal fun String.broadcastTitle() = trim().lowercase().replace(titleSpacing, " ")

// Match only live entries. Never collapse unrelated same-service channels by title.
internal fun broadcastCards(items: List<StreamItem>): List<StreamItem> {
    val distinct = items.distinctBy { it.key }
    fun StreamItem.broadcast() = key.startsWith("youtube:") || key.startsWith("twitch:")
    val titles = distinct.filter { it.broadcast() }.groupBy { it.title.broadcastTitle() }
        .filter { (title, matches) ->
            title.isNotEmpty() && matches.any { it.key.startsWith("youtube:") } &&
                matches.any { it.key.startsWith("twitch:") }
        }
    return distinct.mapNotNull { item ->
        if (!item.broadcast()) return@mapNotNull item
        val matches = titles[item.title.broadcastTitle()] ?: return@mapNotNull item
        if (matches.first() === item) item.copy(alternatives = matches.drop(1)) else null
    }
}

// A late history response can move a focused broadcast onto a different shelf.
internal fun List<StreamRow>.locate(shelf: StreamShelf, key: String): StreamSpot? {
    var moved: StreamSpot? = null
    forEachIndexed { row, line ->
        val column = line.cards.indexOfFirst { it.key == key || it.alternatives.any { source -> source.key == key } }
        if (column >= 0) {
            if (line.shelf == shelf) return StreamSpot(row, column)
            moved = StreamSpot(row, column)
        }
    }
    return moved
}

internal fun List<StreamRow>.neighbor(spot: StreamSpot, vertical: Int, horizontal: Int): StreamSpot? {
    val row = spot.row + vertical
    val cards = getOrNull(row)?.cards ?: return null
    val column = if (vertical == 0) spot.column + horizontal else minOf(spot.column, cards.lastIndex)
    return if (column in cards.indices) StreamSpot(row, column) else null
}

internal data class StreamsState(
    val section: StreamSection = StreamSection.HOME,
    val detail: StreamItem? = null,
    val order: StreamOrder = StreamOrder.RECOMMENDED,
    val language: String = "",
    val feeds: Map<String, List<StreamItem>> = emptyMap(),
    val failed: Set<String> = emptySet(),
    val loading: Boolean = true,
    val recent: List<String> = emptyList(),
    val hidden: Set<String> = emptySet(),
) {
    val directory get() = detail?.let { "category:${it.category}" }
    val results get() = feeds[directory].orEmpty()
    val pending get() = directory?.let { it !in feeds && it !in failed } ?: loading
    val error get() = when {
        detail != null -> directory in failed
        section == StreamSection.CATEGORIES -> "categories" in failed
        section == StreamSection.FOLLOWING -> "following" in failed || "youtube" in failed
        else -> failed.isNotEmpty()
    }

    fun choose(target: StreamSection) = StreamsState(target, recent = recent, hidden = hidden, feeds = feeds.filterKeys { it != directory },
        failed = failed - listOfNotNull(directory).toSet(), loading = loading)

    fun explore(game: StreamItem) = choose(section).copy(detail = game)

    fun disconnect(twitch: Boolean): StreamsState {
        val previous = if (twitch) choose(section) else this
        val removed = if (twitch) setOf("following", "popular", "categories", "recent") else setOf("youtube", "discovery")
        val source = if (twitch) "twitch:" else "youtube:"
        val keep = previous.feeds - removed
        return previous.copy(feeds = keep.mapValues { (name, items) ->
            if (name == "history") items.filterNot { it.key.startsWith(source) } else items
        }, failed = previous.failed - removed)
    }

    fun receive(feed: String, cards: List<StreamItem>, error: Boolean): StreamsState {
        if (feed.startsWith("category:") && feed != directory) return this
        return if (error) copy(failed = failed + feed)
        else copy(feeds = feeds + (feed to cards), failed = failed - feed)
    }

    fun removeReturn(key: String) = copy(recent = recent - key, hidden = hidden + key)

    fun returns(): List<StreamItem> {
        val live = buildMap {
            for (name in listOf("youtube", "discovery", "recent")) {
                if (name in failed) continue
                for (item in feeds[name].orEmpty()) {
                    if (name == "recent") put("twitch:${item.login}", item)
                    else put(item.key, item)
                }
            }
        }
        val history = feeds["history"].orEmpty().map { it.key }
        return (recent + history).filterNot(hidden::contains).mapNotNull(live::get).distinctBy { it.key }
    }

    fun rows(columns: Int): List<StreamRow> {
        val rows = sections(columns)
        if (detail != null || section == StreamSection.CATEGORIES) return rows
        val remaining = broadcastCards(rows.flatMap { it.cards }).associateBy { it.key }.toMutableMap()
        return rows.mapNotNull { row ->
            val cards = row.cards.mapNotNull { remaining.remove(it.key) }
            if (cards.isEmpty()) null else row.copy(cards = cards)
        }
    }

    private fun sections(columns: Int): List<StreamRow> = buildList {
        fun shelf(type: StreamShelf, cards: List<StreamItem>) {
            if (cards.isEmpty()) return
            if (section == StreamSection.HOME && detail == null) add(StreamRow(type, cards))
            else cards.chunked(if (type == StreamShelf.GAMES) columns + 2 else columns)
                .forEach { add(StreamRow(type, it)) }
        }
        if (detail != null) {
            val matches = if (language.isEmpty()) results else results.filter { it.language == language }
            val selected = when (order) {
                StreamOrder.RECOMMENDED -> {
                    val followed = feeds["following"].orEmpty().mapTo(hashSetOf()) { it.key }
                    matches.sortedByDescending { it.key in followed }
                }
                StreamOrder.HIGH -> matches.sortedByDescending { it.viewers }
                StreamOrder.LOW -> matches.sortedBy { it.viewers ?: Long.MAX_VALUE }
                StreamOrder.NEW -> matches.sortedByDescending { it.started }
            }
            shelf(StreamShelf.RESULTS, selected)
        } else {
            if (section == StreamSection.HOME) shelf(StreamShelf.HISTORY, returns())
            if (section != StreamSection.CATEGORIES) {
                val following = feeds["following"].orEmpty() + feeds["youtube"].orEmpty()
                shelf(StreamShelf.FOLLOWING, following.distinctBy { it.key })
            }
            if (section != StreamSection.FOLLOWING) {
                val games = feeds["categories"].orEmpty()
                val favorites = feeds["following"].orEmpty().mapTo(hashSetOf()) { it.game }
                shelf(StreamShelf.GAMES, if (section == StreamSection.HOME)
                    games.sortedByDescending { it.title in favorites } else games)
            }
            if (section == StreamSection.HOME) {
                shelf(StreamShelf.POPULAR, feeds["popular"].orEmpty())
                shelf(StreamShelf.DISCOVERY, feeds["discovery"].orEmpty())
            }
        }
    }
}

// screen: docs/screens/livestreams.screen.md#behaviours
internal fun audienceLine(channel: String, viewers: String?): String =
    listOfNotNull(channel, viewers).filter { it.isNotBlank() }.joinToString("\u2003")
