package os.yaai.tv

import java.time.LocalDate
import java.time.temporal.ChronoUnit

// screen: docs/screens/tv-search.screen.md#filters
internal enum class Kind { MUSIC, PODCAST, SPONSORED, OTHER }

/** What the filters read from one result. A null is unknown, never a guess. */
internal data class HitFacts(
    val seconds: Int? = null, val ageDays: Int? = null, val channel: String? = null, val tags: List<String> = emptyList(),
    val music: Boolean = false, val podcast: Boolean = false, val sponsored: Boolean? = null
) {
    /** Everything else is whatever is not shown to be music, a podcast or sponsored. */
    val kinds: Set<Kind>
        get() = setOfNotNull(Kind.MUSIC.takeIf { music }, Kind.PODCAST.takeIf { podcast }, Kind.SPONSORED.takeIf { sponsored == true })
            .ifEmpty { setOf(Kind.OTHER) }
}

/** One dropdown: its choices as key and label, and the keys now chosen. */
internal data class FilterMenu(val id: String, val label: String, val choices: List<Pair<String, String>>, val chosen: Set<String>)

/** Bounds in seconds. A range starts at the bound before it and ends just short of its own, so 10:00 is 10 to 15 min. */
internal val LENGTH_BOUNDS = listOf(600, 900, 1500, 2100, 2700, 3600, 7200, 10800)

/** Bounds in days, read the same way, so “1 year ago” is 1 to 5 years ago. */
internal val AGE_BOUNDS = listOf(1, 7, 30, 365, 1825)

internal fun rangeOf(value: Int, bounds: List<Int>) = bounds.indexOfFirst { value < it }.let { if (it < 0) bounds.size else it }

// screen: docs/screens/tv-search.screen.md#filters
/** Every set is a multiple choice, and an empty set lets everything through. */
internal data class SearchFilter(
    val origins: Set<Origin> = emptySet(), val tags: Set<String> = emptySet(), val channels: Set<String> = emptySet(),
    val lengths: Set<Int> = emptySet(), val ages: Set<Int> = emptySet(), val kinds: Set<Kind> = emptySet()
) {
    val set get() = this != SearchFilter()

    /** A result lacking what a set filter reads cannot be shown to pass, so it is hidden. */
    fun accepts(hit: SearchHit): Boolean {
        val facts = hit.facts
        return (origins.isEmpty() || hit.origin in origins) &&
            (tags.isEmpty() || facts.tags.any(tags::contains)) &&
            (channels.isEmpty() || facts.channel in channels) &&
            (lengths.isEmpty() || facts.seconds?.let { rangeOf(it, LENGTH_BOUNDS) in lengths } == true) &&
            (ages.isEmpty() || facts.ageDays?.let { rangeOf(it, AGE_BOUNDS) in ages } == true) &&
            (kinds.isEmpty() || facts.kinds.any(kinds::contains))
    }
}

/** Seconds in a clock such as 12:05 or 1:28:45. */
internal fun clockSeconds(clock: String?): Int? {
    val parts = clock?.trim()?.split(':')?.map { it.toIntOrNull() ?: return null } ?: return null
    if (parts.size !in 2..3 || parts.drop(1).any { it !in 0..59 } || parts.any { it < 0 }) return null
    return parts.fold(0) { total, part -> total * 60 + part }
}

private val relativeAge = Regex("(\\d+)\\s+(\\p{L}+)")
private val ageUnits = listOf(
    0 to listOf("sec", "seg", "min", "hour", "hora", "heure"),
    1 to listOf("day", "dia", "jour"),
    7 to listOf("week", "semana", "semaine"),
    30 to listOf("month", "mes", "mês", "mois"),
    365 to listOf("year", "ano", "an")
)

/** Days in a provider's relative label in English, Portuguese or French. Any other wording is unknown. */
internal fun ageDays(label: String?): Int? {
    val (count, unit) = relativeAge.find(label ?: return null)?.destructured ?: return null
    val word = unit.lowercase()
    val days = ageUnits.firstOrNull { (_, stems) -> stems.any { word == it || (it.length > 2 && word.startsWith(it)) || word == it + "s" } }
    return days?.first?.times(count.toIntOrNull() ?: return null)
}

private val yearShown = Regex("\\b(19|20)\\d{2}\\b")

/** A household title counts from the first day of the year its detail names. */
internal fun yearAgeDays(detail: String, today: LocalDate): Int? {
    val year = yearShown.find(detail)?.value?.toInt() ?: return null
    return ChronoUnit.DAYS.between(LocalDate.of(year, 1, 1), today).toInt().takeIf { it >= 0 }
}

private val podcastWord = Regex("\\b(podcasts?|balados?)\\b", RegexOption.IGNORE_CASE)

/** No source marks an episode, so a result is a podcast only when its title or channel says so. */
internal fun namesPodcast(vararg labels: String?) = labels.any { it != null && podcastWord.containsMatchIn(it) }
