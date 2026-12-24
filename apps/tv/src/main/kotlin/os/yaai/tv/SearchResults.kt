package os.yaai.tv

// screen: docs/screens/tv-search.screen.md#view
internal enum class Origin { LIBRARY, TV, LIVE, VIDEOS }

// screen: docs/screens/tv-search.screen.md#lifecycle
internal fun nearbyResult(top: Int, bottom: Int, scroll: Int, height: Int): Boolean =
    height > 0 && bottom > scroll - height && top < scroll + 2 * height

/** Artwork height over width. Every card takes one column, so the proportion alone varies its height. */
internal enum class Frame(val ratio: Float) {
    POSTER(1.5f), WIDE(9f / 16f), SQUARE(1f), LOGO(1f), ROUND(1f)
}

/** One displayed result. `position` is the service's own order and `target` its activation handle. */
internal data class SearchHit(
    val origin: Origin, val frame: Frame, val key: String, val title: String, val context: String,
    val position: Int, val target: Any, val mark: String? = null, val facts: HitFacts = HitFacts()
)

private fun words(text: String) = text.lowercase().split(Regex("[^\\p{L}\\p{N}]+")).filter(String::isNotEmpty)

// screen: docs/screens/tv-search.screen.md#order
internal fun matchRank(title: String, term: String): Int {
    val wanted = words(term)
    val shown = words(title)
    if (wanted.isEmpty()) return 4
    val joined = shown.joinToString(" ")
    val query = wanted.joinToString(" ")
    return when {
        joined == query -> 0
        joined.startsWith(query) -> 1
        wanted.all { word -> shown.any { it.startsWith(word) } } -> 2
        joined.contains(query) -> 3
        else -> 4
    }
}

// screen: docs/screens/tv-search.screen.md#order
/**
 * Order by title match, then take one result from each origin in turn in the service's own order.
 * Stations match by name alone, so one holding the term only inside a word goes last.
 */
internal fun rankHits(hits: List<SearchHit>, term: String): List<SearchHit> =
    hits.groupBy { hit -> matchRank(hit.title, term).let { if (hit.origin == Origin.TV && it >= 3) 5 else it } }.toSortedMap().values.flatMap { tier ->
        val lanes = Origin.entries.map { origin -> tier.filter { it.origin == origin }.sortedBy(SearchHit::position) }
        (0 until (lanes.maxOfOrNull { it.size } ?: 0)).flatMap { turn -> lanes.mapNotNull { it.getOrNull(turn) } }
    }

internal data class Slot(val column: Int, val top: Int)

// screen: docs/screens/tv-search.screen.md#view
/**
 * Masonry of equal columns. Each item joins the shortest column, leftmost on a tie.
 * Returns one slot per item and the total height, with `gap` between items.
 */
internal fun packMasonry(heights: List<Int>, columns: Int, gap: Int): Pair<List<Slot>, Int> {
    val skyline = IntArray(columns)
    val slots = heights.map { height ->
        val column = skyline.indices.minBy { skyline[it] }
        Slot(column, skyline[column]).also { skyline[column] += height + gap }
    }
    return slots to (skyline.max() - gap).coerceAtLeast(0)
}

// spec: docs/specs/profile-store.spec.md#searches
/** Mirror the stored order at once so the pill row never waits for a reload. */
internal fun rememberTerm(recent: List<String>, term: String): List<String> {
    val text = term.trim()
    return if (text.isEmpty()) recent else (listOf(text) + recent.filter { it != text }).take(20)
}
