package os.yaai.tv

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

// screen: docs/screens/livestreams.screen.md
class StreamsTest {
    @Test fun onlyLiveReturnTargetsAppearInLocalOrderBeforeProviderHistory() {
        val channel = a.copy(login = "alex", game = game.title)
        val older = d.copy(key = "youtube:2")
        val other = game.copy(key = "game:7", title = "Other", category = "7")
        val state = StreamsState(recent = listOf("twitch:offline", d.key, "twitch:alex"))
            .receive("history", listOf(older, d), false)
            .receive("discovery", listOf(older, d), false)
            .receive("recent", listOf(channel), false)
            .receive("following", listOf(channel), false)
            .receive("categories", listOf(other, game), false)
        assertEquals(listOf(d, channel, older), state.rows(3).first().cards)
        assertEquals(listOf(game, other), state.rows(3).single { it.shelf == StreamShelf.GAMES }.cards)
        val detail = state.explore(game).receive("category:4", listOf(b, channel), false)
        assertEquals(listOf(channel, b), detail.rows(3).single().cards)
        assertEquals(listOf(b, channel), detail.copy(order = StreamOrder.HIGH).rows(3).single().cards)
    }

    @Test fun historyCannotReviveEndedOrUnconfirmedStreams() {
        val entry = a.copy(login = "alex")
        val order = StreamsState(recent = listOf("twitch:alex", d.key))
            .receive("following", listOf(entry), false)
            .receive("history", listOf(d), false)
        fun history(state: StreamsState) = state.rows(3).firstOrNull { it.shelf == StreamShelf.HISTORY }?.cards
        assertNull(history(order))
        val live = order.receive("recent", listOf(entry), false).receive("youtube", listOf(d), false)
        assertEquals(listOf(entry, d), history(live))
        assertNull(history(live.receive("recent", emptyList(), false).receive("youtube", emptyList(), true)))
        assertEquals("Alex\u20031,234 viewers", audienceLine("Alex", "1,234 viewers"))
        assertEquals("Alex", audienceLine("Alex", null))
    }

    @Test fun removalSurvivesRefreshAndLeavesFollowingAlone() {
        val live = StreamsState(recent = listOf("twitch:alex", d.key))
            .receive("recent", listOf(a.copy(login = "alex")), false)
            .receive("following", listOf(a), false)
            .receive("youtube", listOf(d), false)
            .receive("history", listOf(d), false)
        val removed = live.removeReturn("twitch:alex").removeReturn(d.key)
            .choose(StreamSection.FOLLOWING).choose(StreamSection.HOME)
            .receive("history", listOf(d), false)
        assertEquals(listOf(StreamRow(StreamShelf.FOLLOWING, listOf(a, d))), removed.rows(3))
        assertEquals(listOf(d), removed.copy(hidden = emptySet(), recent = listOf(d.key)).rows(3).first().cards)
    }

    @Test fun pollingRespectsTheProviderDelayAndStopsOnDenial() {
        assertEquals(5L, nextPollSeconds("authorization_pending", 5))
        assertEquals(10L, nextPollSeconds("slow_down", 5))
        assertNull(nextPollSeconds("unauthorized", 10))
    }

    private val game = StreamItem("game:4", "Puzzle", category = "4")
    private val a = StreamItem("twitch:1", "A", language = "pt", viewers = 42, started = "2026-09-03T00:00:00Z")
    private val b = StreamItem("twitch:2", "B", language = "fr", viewers = 81, started = "2026-10-03T00:00:00Z")
    private val c = StreamItem("twitch:3", "C", language = "pt", viewers = 4, started = "2026-11-03T00:00:00Z")
    private val d = StreamItem("youtube:1", "D")

    @Test fun lateHistoryMovesTheFocusedBroadcastWithoutRepeatingIt() {
        val first = StreamsState().receive("youtube", listOf(d), false)
        val merged = first.receive("history", listOf(d, a), false)
            .receive("following", listOf(a, a), false)
            .receive("categories", listOf(game), false)
            .receive("popular", listOf(b), false)
            .receive("discovery", listOf(d), false)
        val home = merged.rows(3)
        assertEquals(listOf(d), home.first().cards)
        assertEquals(StreamSpot(0, 0), home.locate(StreamShelf.FOLLOWING, d.key))
        assertEquals(listOf(a, d), merged.choose(StreamSection.FOLLOWING).rows(3).single().cards)
        assertEquals(listOf(game), merged.choose(StreamSection.CATEGORIES).rows(3).single().cards)
        assertEquals(listOf(StreamShelf.HISTORY, StreamShelf.FOLLOWING, StreamShelf.GAMES,
            StreamShelf.POPULAR), home.map { it.shelf })
    }

    @Test fun matchingLiveTitlesKeepEveryChannelAndOnlyOneVisibleCard() {
        val twitch = a.copy(title = " Cup  Final ", feed = "following")
        val youtube = d.copy(title = "cup final", feed = "discovery")
        val other = b.copy(title = "Cup Final", feed = "popular")
        val state = StreamsState().receive("following", listOf(twitch), false)
            .receive("popular", listOf(twitch, other), false).receive("discovery", listOf(youtube), false)
        val card = state.rows(4).single().cards.single()
        assertEquals(twitch.key, card.key)
        assertEquals(listOf(other, youtube), card.alternatives)
        assertEquals(listOf(twitch, other), broadcastCards(listOf(twitch, other)))
        assertEquals(2, broadcastCards(listOf(a.copy(title = ""), d.copy(title = ""))).size)
        assertEquals(StreamSpot(0, 0), state.rows(4).locate(StreamShelf.DISCOVERY, youtube.key))
        assertEquals(listOf(twitch, other), state.disconnect(false).rows(4).flatMap { it.cards })
    }

    @Test fun gameCategoryNeverBecomesAPlaybackSourceForMatchingBroadcasts() {
        val chess = game.copy(title = "Chess")
        val twitch = a.copy(title = "Chess")
        val youtube = d.copy(title = "Chess")
        val state = StreamsState().receive("categories", listOf(chess), false)
            .receive("popular", listOf(twitch), false).receive("discovery", listOf(youtube), false)
        val rows = state.rows(4)
        assertEquals(listOf(chess), rows.first().cards)
        assertEquals(twitch.copy(alternatives = listOf(youtube)), rows.last().cards.single())
        assertEquals(listOf(StreamShelf.GAMES, StreamShelf.POPULAR), rows.map { it.shelf })
    }

    @Test fun oneFailedSourceNeverRemovesGoodResultsOrBlocksRecovery() {
        val partial = StreamsState().receive("youtube", listOf(d), false).receive("following", emptyList(), true)
        assertTrue(partial.error)
        assertEquals(listOf(d), partial.rows(3).single().cards)
        assertFalse(partial.choose(StreamSection.CATEGORIES).error)
        val fresh = partial.receive("following", listOf(c), false)
        assertFalse(fresh.error)
        assertEquals(listOf(c, d), fresh.receive("youtube", emptyList(), true).rows(3).single().cards)
    }

    @Test fun directoryOrdersLanguageAndBackAreLocalToOneGame() {
        val directory = StreamsState(loading = false).receive("categories", listOf(game), false).explore(game)
        assertTrue(directory.pending)
        val full = directory.receive("category:4", listOf(a, b, c), false)
        assertFalse(full.pending)
        fun cards(order: StreamOrder, code: String = "") = full.copy(order = order, language = code)
            .rows(2).flatMap { it.cards }
        assertEquals(listOf(a, b, c), cards(StreamOrder.RECOMMENDED))
        assertEquals(listOf(b, a, c), cards(StreamOrder.HIGH))
        assertEquals(listOf(c, a, b), cards(StreamOrder.LOW))
        assertEquals(listOf(c, b, a), cards(StreamOrder.NEW))
        assertEquals(listOf(c, a), cards(StreamOrder.NEW, "pt"))
        assertTrue(cards(StreamOrder.HIGH, "en").isEmpty())
        val back = full.copy(order = StreamOrder.HIGH, language = "fr").choose(StreamSection.HOME)
        assertEquals(StreamOrder.RECOMMENDED, back.order)
        assertEquals("", back.language)
        assertEquals(back, back.receive("category:4", listOf(b), false))
        assertEquals(StreamSpot(0, 0), back.rows(3).locate(StreamShelf.GAMES, game.key))
    }

    @Test fun directionalMovementStopsAtEdgesAndClampsTheFinalGridRow() {
        val grid = StreamsState(StreamSection.FOLLOWING).receive("following", listOf(a, b, c), false).rows(2)
        assertNull(grid.neighbor(StreamSpot(0, 0), 0, -1))
        assertNull(grid.neighbor(StreamSpot(0, 1), 0, 1))
        assertEquals(StreamSpot(1, 0), grid.neighbor(StreamSpot(0, 1), 1, 0))
        assertNull(grid.neighbor(StreamSpot(1, 0), 1, 0))
    }

    @Test fun disconnectRemovesOnlyTheAffectedViewerRowsAndLeavesAnyOpenGameSafely() {
        val open = StreamsState().receive("following", listOf(a), false)
            .receive("youtube", listOf(d), false)
            .receive("history", listOf(a, d), false)
            .receive("categories", listOf(game), false)
            .explore(game).receive("category:4", listOf(a), false)
        val remaining = open.disconnect(twitch = true)
        assertNull(remaining.detail)
        assertEquals(listOf(d), remaining.rows(3).flatMap { it.cards })
        val twitchOnly = open.disconnect(twitch = false)
        assertEquals(game, twitchOnly.detail)
        assertEquals(listOf(a), twitchOnly.results)
        assertEquals(listOf(a), twitchOnly.feeds["history"])
    }

    @Test fun artworkAcceptsOnlyVideoAndCoverPathsOnApprovedPublicHosts() {
        assertTrue(streamArtwork("https://static-cdn.jtvnw.net/ttv-boxart/4-285x380.jpg"))
        assertTrue(streamArtwork("https://static-cdn.jtvnw.net/previews-ttv/live_user_example-640x360.jpg"))
        assertTrue(streamArtwork("https://i.ytimg.com/vi_live/abc/hqdefault.jpg?x=1"))
        for (url in listOf("http://i.ytimg.com/vi/a", "https://i.ytimg.com@other.test/vi/a",
            "https://i.ytimg.com:8443/vi/a", "https://static-cdn.jtvnw.net/other/a",
            "https://i.ytimg.com/vi/../other", "https:bad", "bad url")) {
            assertFalse(url, streamArtwork(url))
        }
    }
}
