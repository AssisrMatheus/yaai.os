package os.yaai.tv

import java.time.LocalDate
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

// screen: docs/screens/tv-search.screen.md#filters
class SearchFiltersTest {
    private fun hit(origin: Origin = Origin.VIDEOS, facts: HitFacts = HitFacts()) =
        SearchHit(origin, Frame.WIDE, "key", "Title", "", 0, 0, null, facts)

    @Test fun aLengthFallsBetweenThePreviousBoundAndItsOwn() {
        assertEquals(0, rangeOf(599, LENGTH_BOUNDS))
        assertEquals(1, rangeOf(600, LENGTH_BOUNDS))
        assertEquals(5, rangeOf(3599, LENGTH_BOUNDS))
        assertEquals(6, rangeOf(3600, LENGTH_BOUNDS))
        assertEquals(7, rangeOf(10799, LENGTH_BOUNDS))
        assertEquals(8, rangeOf(10800, LENGTH_BOUNDS))
    }

    @Test fun aSingularAgeLabelOpensTheRangeItNames() {
        fun range(label: String) = rangeOf(requireNotNull(ageDays(label)), AGE_BOUNDS)
        assertEquals(0, range("5 hours ago"))
        assertEquals(1, range("1 day ago"))
        assertEquals(1, range("há 6 dias"))
        assertEquals(2, range("1 week ago"))
        assertEquals(2, range("il y a 1 semaine"))
        assertEquals(2, range("há 4 semanas"))
        assertEquals(3, range("1 month ago"))
        assertEquals(3, range("há 1 mês"))
        assertEquals(3, range("il y a 11 mois"))
        assertEquals(4, range("1 year ago"))
        assertEquals(4, range("il y a 1 an"))
        assertEquals(4, range("há 4 anos"))
        assertEquals(5, range("5 years ago"))
    }

    @Test fun clocksAndRelativeAgesAreReadOrLeftUnknown() {
        assertEquals(725, clockSeconds("12:05"))
        assertEquals(5325, clockSeconds("1:28:45"))
        assertNull(clockSeconds("LIVE"))
        assertNull(clockSeconds("1:75"))
        assertEquals(0, ageDays("5 hours ago"))
        assertEquals(3, ageDays("há 3 dias"))
        assertEquals(14, ageDays("Streamed 2 weeks ago"))
        assertEquals(60, ageDays("il y a 2 mois"))
        assertEquals(730, ageDays("il y a 2 ans"))
        assertEquals(365, ageDays("há 1 ano"))
        assertNull(ageDays("vor 3 Tagen"))
        assertNull(ageDays(null))
        assertEquals(351, yearAgeDays("2026, 2 h 4 min", LocalDate.of(2026, 12, 18)))
        assertNull(yearAgeDays("Album", LocalDate.of(2026, 12, 18)))
    }

    @Test fun everyFilterIsAMultipleChoiceAndAnEmptyOneAcceptsAll() {
        val short = hit(facts = HitFacts(seconds = 300, ageDays = 2, channel = "NASA"))
        val long = hit(facts = HitFacts(seconds = 12000, ageDays = 900, channel = "ESA"))
        assertTrue(SearchFilter().accepts(short))
        assertFalse(SearchFilter().set)
        val lengths = SearchFilter(lengths = setOf(0, 8))
        assertTrue(lengths.accepts(short) && lengths.accepts(long))
        assertFalse(SearchFilter(lengths = setOf(3)).accepts(short))
        assertTrue(SearchFilter(ages = setOf(1)).accepts(short))
        assertFalse(SearchFilter(ages = setOf(1)).accepts(long))
        assertTrue(SearchFilter(ages = setOf(4)).accepts(long))
        assertTrue(SearchFilter(channels = setOf("ESA", "NASA")).accepts(long))
        assertFalse(SearchFilter(origins = setOf(Origin.TV, Origin.LIBRARY)).accepts(short))
    }

    @Test fun aResultLackingWhatASetFilterReadsIsHidden() {
        val station = hit(Origin.TV, HitFacts(tags = listOf("News")))
        assertFalse(SearchFilter(lengths = setOf(0)).accepts(station))
        assertFalse(SearchFilter(ages = setOf(0)).accepts(station))
        assertFalse(SearchFilter(channels = setOf("NASA")).accepts(station))
        assertTrue(SearchFilter(tags = setOf("News", "Sports")).accepts(station))
        assertFalse(SearchFilter(tags = setOf("Sports")).accepts(station))
    }

    @Test fun everythingElseIsWhatIsNotShownToBeMusicAPodcastOrSponsored() {
        val rest = SearchFilter(kinds = setOf(Kind.OTHER))
        assertTrue(rest.accepts(hit()))
        assertTrue(rest.accepts(hit(facts = HitFacts(sponsored = false))))
        assertFalse(rest.accepts(hit(facts = HitFacts(music = true))))
        assertFalse(rest.accepts(hit(facts = HitFacts(sponsored = true))))
        val paid = hit(facts = HitFacts(podcast = true, sponsored = true))
        assertTrue(SearchFilter(kinds = setOf(Kind.SPONSORED)).accepts(paid))
        assertTrue(SearchFilter(kinds = setOf(Kind.PODCAST, Kind.MUSIC)).accepts(paid))
        assertTrue(namesPodcast("The WAN Show Podcast", null))
        assertTrue(namesPodcast("Episode 4", "NASA Podcasts"))
        assertFalse(namesPodcast("Podcasting gear review", "Linus Tech Tips"))
    }
}
