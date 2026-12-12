package os.yaai.tv

import org.junit.Assert.assertEquals
import org.junit.Test

// screen: docs/screens/youtube-home.screen.md#tv-discussion
// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
class DiscussionTest {
    @Test fun failedVotesLeaveCommentAndReplyPaginationAvailable() {
        for (action in 24..27) {
            assertEquals(true, moreAfterFailure(action, true))
            assertEquals(false, moreAfterFailure(action, false))
        }
        for (action in 20..23) assertEquals(false, moreAfterFailure(action, true))
    }

    @Test fun placementKeepsAnOlderMessageAcrossMultiplePolls() {
        val first = chatSelection(100, 3, 42, 99)
        assertEquals(39, first)
        assertEquals(37, chatSelection(100, 2, first, 99))
        assertEquals(99, chatSelection(100, 2, 99, 99))
        assertEquals(4, chatSelection(5, 0, -1, -1))
    }

    @Test fun trackEndClearsNeighborsWithoutReplayingTheLastTransition() {
        val last = LyricContext(3, "Second", null)
        val end = LyricContext(3, null, null)
        assertEquals(0, end.stepFrom(last))
        assertEquals(0, last.stepFrom(end))
        assertEquals(null, last.stepFrom(last))
        assertEquals(1, last.stepFrom(LyricContext(2, "First", "Last")))
    }

    @Test fun oneVerticalStepPerMessageKeepsThreadIndices() {
        val expanded = discussionEntries(3, 1, 2)
        assertEquals(listOf(DiscussionEntry(false, 0), DiscussionEntry(false, 1),
            DiscussionEntry(true, 0),
            DiscussionEntry(true, 1), DiscussionEntry(false, 2)), expanded)
        val closed = discussionEntries(3, -1, 2)
        assertEquals(expanded.filterNot { it.reply }, closed)
    }

    @Test fun inlineThumbRoutesOnlyTheRequestedVoteToItsOwnThread() {
        assertEquals(24, commentVoteAction(reply = false, like = true))
        assertEquals(25, commentVoteAction(reply = true, like = true))
        assertEquals(26, commentVoteAction(reply = false, like = false))
        assertEquals(27, commentVoteAction(reply = true, like = false))
    }

    @Test fun readerStaysOnTheSameMessageWhileLatestFollowsNewArrivals() {
        assertEquals(99, chatAnchor(100, 5, 99, true))
        assertEquals(37, chatAnchor(100, 5, 42, false))
        assertEquals(0, chatAnchor(100, 5, 2, false))
        assertEquals(-1, chatAnchor(0, 0, -1, true))
    }
}
