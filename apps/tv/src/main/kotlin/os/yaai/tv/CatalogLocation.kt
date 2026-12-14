package os.yaai.tv

// screen: docs/screens/tv-show.screen.md#behaviours
/** A fixed permutation of matched rows, valid only on its originating catalog page. */
internal class CatalogShuffle private constructor(
    val ticket: Long, private val rows: List<Int>, private val position: Int
) {
    val row get() = rows[position]
    val steps get() = DirectSteps(previous = position > 0, next = position < rows.lastIndex)

    fun step(forward: Boolean): CatalogShuffle? {
        if (!steps.available(forward)) return null
        return CatalogShuffle(ticket, rows, position + if (forward) 1 else -1)
    }

    companion object {
        fun start(ticket: Long, playable: List<Int>, random: kotlin.random.Random = kotlin.random.Random.Default) =
            if (playable.isEmpty()) null else CatalogShuffle(ticket, playable.shuffled(random), 0)
    }
}

// screen: docs/screens/tv-show.screen.md
/** Position to restore after leaving a show opened outside Library. Never used for playback. */
internal data class ShowCaller(
    val query: String?,
    val category: String?,
    val title: String,
    val detail: String,
    val shelf: String?
)

// screen: docs/screens/tv-home.screen.md#library
internal data class CatalogLocation(
    val section: String = "",
    val path: String = "",
    val title: String = section,
    val parent: CatalogLocation? = null,
    val focus: Int = -1,
    val summary: String = "",
    val still: android.graphics.Bitmap? = null,
    val caller: ShowCaller? = null,
    val series: String? = null
) {
    val home get() = section.isEmpty() && path.isEmpty()

    // screen: docs/screens/tv-show.screen.md#navigation
    fun child(key: String, name: String, overview: String, position: Int, show: Boolean,
              picture: android.graphics.Bitmap?): CatalogLocation =
        CatalogLocation(section, key, name, parent = copy(focus = position, still = null),
            summary = overview, still = picture, series = if (show || path.isEmpty()) null else title)
}
