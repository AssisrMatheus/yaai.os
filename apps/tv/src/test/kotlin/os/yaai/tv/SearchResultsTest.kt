package os.yaai.tv

import org.junit.Assert.assertEquals
import org.junit.Test

// screen: docs/screens/tv-search.screen.md#order
class SearchResultsTest {
    // screen: docs/screens/tv-search.screen.md#lifecycle
    @Test fun artworkStaysWithinOneViewportOfTheVisibleGrid() {
        val nearby = (0 until 1000).filter { nearbyResult(it * 100, it * 100 + 100, 500, 200) }
        assertEquals((3..8).toList(), nearby)
        assertEquals(false, nearbyResult(0, 100, 0, 0))
        assertEquals(true, nearbyResult(20, 350, 500, 200))
    }

    private fun hit(origin: Origin, title: String, position: Int) =
        SearchHit(origin, Frame.WIDE, "$origin:$position", title, "", position, position)

    @Test fun titleMatchOutranksTheServiceOrder() {
        assertEquals(0, matchRank("Dune", "dune"))
        assertEquals(0, matchRank("N.A.S.A.", "n a s a"))
        assertEquals(1, matchRank("Dune: Part Two", "Dune"))
        assertEquals(2, matchRank("Frank Herbert's Dune", "dune frank"))
        assertEquals(3, matchRank("Rundune", "dune"))
        assertEquals(4, matchRank("Anatomy of a Fall", "dune"))
        assertEquals(4, matchRank("Dune", "  "))
    }

    @Test fun everyOriginTakesATurnInsideARank() {
        val ranked = rankHits(listOf(
            hit(Origin.VIDEOS, "Why Dune looks so good", 0), hit(Origin.VIDEOS, "Dune", 1), hit(Origin.VIDEOS, "Dune", 2),
            hit(Origin.LIBRARY, "Dune", 0), hit(Origin.TV, "Dune TV", 0), hit(Origin.LIVE, "Dune", 0), hit(Origin.LIBRARY, "Dune", 1)
        ), "dune")
        assertEquals(listOf("LIBRARY:0", "LIVE:0", "VIDEOS:1", "LIBRARY:1", "VIDEOS:2", "TV:0", "VIDEOS:0"), ranked.map(SearchHit::key))
    }

    @Test fun aStationHoldingTheTermInsideAWordGoesLast() {
        val ranked = rankHits(listOf(
            hit(Origin.TV, "Wanasah", 0), hit(Origin.TV, "Nasa TV", 1), hit(Origin.VIDEOS, "Total solar eclipse", 0), hit(Origin.VIDEOS, "Wanasah", 1)
        ), "nasa")
        assertEquals(listOf("TV:1", "VIDEOS:1", "VIDEOS:0", "TV:0"), ranked.map(SearchHit::key))
    }

    // screen: docs/screens/tv-search.screen.md#view
    @Test fun masonryPutsEachCardInTheShortestColumn() {
        // Poster, video, video, poster, video across three columns with a gap of 10.
        val (slots, height) = packMasonry(listOf(150, 60, 60, 150, 60), 3, 10)
        assertEquals(listOf(Slot(0, 0), Slot(1, 0), Slot(2, 0), Slot(1, 70), Slot(2, 70)), slots)
        assertEquals(220, height)
        assertEquals(emptyList<Slot>() to 0, packMasonry(emptyList(), 5, 10))
    }

    // spec: docs/specs/profile-store.spec.md#searches
    @Test fun aRepeatedTermMovesToTheFrontAndTheRowStaysBounded() {
        assertEquals(listOf("b", "a", "c"), rememberTerm(listOf("a", "b", "c"), " b "))
        assertEquals(listOf("a"), rememberTerm(listOf("a"), "  "))
        assertEquals(20, rememberTerm(List(20) { "t$it" }, "new").size)
        assertEquals("new", rememberTerm(List(20) { "t$it" }, "new").first())
    }
}
