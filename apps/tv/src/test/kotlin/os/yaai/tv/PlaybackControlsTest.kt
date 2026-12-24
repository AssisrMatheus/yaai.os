package os.yaai.tv

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
// screen: docs/screens/now-playing.screen.md#behaviours
class PlaybackControlsTest {
    @Test fun completionWaitsForReadsAndEditsAndClosesOnlyAtAConfirmedBoundary() {
        assertEquals(CompletionAction.WAIT, directCompletion(null, false, false))
        assertEquals(CompletionAction.WAIT, directCompletion(DirectSteps(next = true), true, false))
        assertEquals(CompletionAction.WAIT, directCompletion(DirectSteps(), false, true))
        assertEquals(CompletionAction.NEXT, directCompletion(DirectSteps(entry = 9), false, true))
        assertEquals(CompletionAction.NEXT, directCompletion(DirectSteps(next = true), false, false))
        assertEquals(CompletionAction.CLOSE, directCompletion(DirectSteps(previous = true), false, false))
    }

    @Test fun continuationStaysWithinItsShelfAndStopsAtBothEdges() {
        val ids = listOf("a", "foreign", null, "a", "b")
        fun step(index: Int, forward: Boolean) = shelfNeighbor(index, ids.size, forward,
            { if (it == 1) "later" else "yt:1" }, ids::get)
        assertEquals(4, step(0, true))
        assertEquals(3, step(4, false))
        assertNull(step(0, false))
        assertNull(step(4, true))
        assertNull(step(1, true))
        assertNull(step(2, false))
    }

    @Test fun queueOverridesDirectNeighborsAndTransportKeepsThemBesidePause() {
        val steps = DirectSteps(entry = 7, previous = true)
        assertFalse(steps.available(false))
        assertTrue(steps.available(true))
        assertFalse(DirectSteps(previous = true).available(true))
        val icons = listOf(R.string.queue_previous, R.string.pause, R.string.queue_next)
        assertEquals(icons, transportActions(icons).direct)
    }

    // screen: docs/screens/live-tv.screen.md#behaviours
    @Test fun broadcastsOfferBothGuidesAndOnlySeekableRecordingsOfferSkips() {
        assertEquals(listOf(R.string.pause, R.string.jump_live, R.string.live_simple, R.string.live_guide),
            tvActions(broadcast = true, failed = false, autoplay = true, seekable = true))
        assertEquals(listOf(R.string.live_rewind, R.string.play, R.string.live_forward),
            tvActions(broadcast = false, failed = false, autoplay = false, seekable = true))
        assertEquals(listOf(R.string.pause), tvActions(false, false, true, false))
        assertEquals(listOf(R.string.retry), tvActions(false, true, false, true))
    }

    // spec: docs/specs/live-tv.spec.md#playback
    @Test fun stalledVideoRequiresContinuousPlaybackWithoutPositionChanges() {
        val initial = playbackSample(null, true, 7000, 2000)
        val repeated = playbackSample(initial, true, 7000, 4900)!!
        assertFalse(repeated.stalled(4999))
        assertTrue(repeated.stalled(5000))
        assertFalse(playbackSample(repeated, true, 7050, 5100)!!.stalled(5100))
        val paused = playbackSample(repeated, false, 7000, 8000)
        assertNull(paused)
        assertFalse(playbackSample(paused, true, 7000, 12000)!!.stalled(12000))
    }

    @Test fun backDismissesOneLayerEvenWhilePaused() {
        assertEquals(OverlayLayer.TRANSPORT, backLayer(true, true))
        assertEquals(OverlayLayer.CHAT, backLayer(false, true))
        assertNull(backLayer(false, false))
        assertTrue(transportHidden(false, false, true, false, false))
        assertFalse(transportHidden(false, false, false, false, true))
        assertTrue(transportHidden(true, true, false, false, false))
    }

    @Test fun chatYieldsFocusToTransportWithoutClosing() {
        assertEquals(ChatRoute.TRANSPORT, chatRoute(android.view.KeyEvent.KEYCODE_MENU, false, true))
        assertEquals(ChatRoute.TRANSPORT, chatRoute(android.view.KeyEvent.KEYCODE_DPAD_LEFT, true, true))
        assertEquals(ChatRoute.MESSAGES, chatRoute(android.view.KeyEvent.KEYCODE_DPAD_DOWN, true, true))
        assertEquals(ChatRoute.STAY, chatRoute(android.view.KeyEvent.KEYCODE_DPAD_DOWN, true, false))
    }

    @Test fun transportKeepsAccessibleTracksAndGroupsSecondaryActionsOnce() {
        val primary = listOf(R.string.pause, R.string.track_audio, R.string.track_text)
        val secondary = listOf(R.string.speed, R.string.quality, R.string.comments)
        val actions = transportActions(primary + secondary)
        assertEquals(primary + R.string.playback_more, actions.direct)
        assertEquals(secondary, actions.more)
        assertEquals(primary, transportActions(primary).direct)
        assertTrue(transportActions(emptyList()).direct.isEmpty())
    }

    @Test fun elapsedAndBufferAdvanceIndependentlyWithoutRebindingActions() {
        fun sample(ms: Long, buffered: Long) = playbackReadout(ms, 90000, buffered, false, 0, false)
        val initial = sample(1800, 8000)
        val moved = sample(1900, 8000)
        assertEquals(initial.time, moved.time)
        assertEquals(1900, moved.elapsed)
        val playing = sample(2100, 9200)
        assertEquals(2L, playing.time.position)
        val bufferedAtSamePosition = sample(2100, 18000)
        assertEquals(playing.time, bufferedAtSamePosition.time)
        assertEquals(playing.elapsed, bufferedAtSamePosition.elapsed)
        assertEquals(18000, bufferedAtSamePosition.buffered)
        assertEquals(400, sample(400, 90000).elapsed)
        assertFalse(playbackRefreshNeeded(true, false, false, false))
    }

    @Test fun onlyVisibilityAndLiveActionTransitionsNeedChromeOnATick() {
        assertTrue(playbackRefreshNeeded(true, true, false, false))
        assertFalse(playbackRefreshNeeded(false, true, false, true))
        assertTrue(playbackRefreshNeeded(false, false, false, true))
        assertTrue(playbackRefreshNeeded(true, false, true, false))
        assertFalse(playbackRefreshNeeded(true, false, true, true))
    }

    @Test fun rollingLiveRangeEndsAtTheJumpTargetAndKeepsOneReturnAction() {
        val behind = playbackReadout(5000, 60000, 59000, true, 40000, true, 45000)
        assertEquals(45000, behind.maximum)
        assertEquals(45000, behind.buffered)
        assertEquals(5000, behind.elapsed)
        assertEquals(40L, behind.time.position)
        val edge = playbackReadout(47000, 60000, 59000, true, 0, false, 45000)
        assertEquals(edge.maximum, edge.elapsed)
        val direct = listOf(R.string.pause, R.string.jump_live, R.string.track_audio)
        val actions = transportActions(direct + R.string.chat)
        assertEquals(direct + R.string.playback_more, actions.direct)
        assertEquals(listOf(R.string.chat), actions.more)
    }

    @Test fun liveAndUnknownTimesDisableFixedSeekingAndRecordedRangesAreBounded() {
        val live = playbackReadout(9000, 50000, 10000, true, 37000, true)
        assertEquals(0, live.maximum)
        assertEquals(37L, live.time.position)
        assertEquals(0, playbackReadout(500, 0, 5000, false, 0, false).maximum)
        val recording = playbackReadout(-1, 20000, 22000, false, 0, false)
        assertEquals(0, recording.elapsed)
        assertEquals(20000, recording.buffered)
    }

    @Test fun nextSkipsFailuresAndChecksEarlierRemainingOccurrencesBeforeLeavingQueue() {
        fun pick(id: Long) = QueuePick(id, "Track", "plex", id == 3L)
        val queue = (1L..4L).map(::pick)
        val result = upcoming(queue, 2)
        assertEquals(listOf(1L, 4L), result.items.map { it.entry })
        assertEquals(1, result.next)
        assertEquals(0, upcoming(queue, 4).next)
        assertEquals(0, upcoming(queue, 0).next)
        assertNull(upcoming(listOf(pick(3)), 0).next)
    }

    @Test fun watchedRemovalKeepsTheNextOccurrenceAheadOfAnEarlierStop() {
        val a = QueuePick(1, "A", "plex", false)
        val b = QueuePick(2, "B", "plex", false, selected = true)
        val c = QueuePick(3, "C", "plex", false)
        val d = QueuePick(4, "D", "plex", false)
        fun next(order: Upcoming) = order.next?.let { order.items[it].entry }
        assertEquals(3L, next(upcoming(listOf(a, b, c), 2)))
        val remaining = listOf(a, c.copy(selected = true))
        assertEquals(3L, next(upcoming(remaining, 0, removed = true)))
        assertEquals(1L, next(upcoming(remaining, 0)))
        val failed = c.copy(selected = true, failed = true)
        assertEquals(4L, next(upcoming(listOf(a, failed, d), 0, removed = true)))
        assertEquals(1L, next(upcoming(listOf(a, failed), 0, removed = true)))
    }

    @Test fun removingAnOccurrenceFocusesTheNextOneThenThePreviousOne() {
        assertEquals(3L, focusAfterRemoval(listOf(1, 2, 3), 2))
        assertEquals(2L, focusAfterRemoval(listOf(1, 2, 3), 3))
        assertNull(focusAfterRemoval(listOf(1), 1))
        assertNull(focusAfterRemoval(listOf(1, 2), 9))
    }

    // INV-PRODUCT-001
    @Test fun unrelatedFeedItemsAndMissingOrNumericCreditsAreExcluded() {
        assertFalse(relatedPlayback(true, false, false, "Channel", "Other"))
        assertFalse(relatedPlayback(true, false, false, "", ""))
        assertTrue(relatedPlayback(true, false, false, "Channel", "Channel"))
        assertFalse(relatedPlayback(false, false, false, "2025", "2025"))
        assertFalse(relatedPlayback(false, false, false, "S1E2 · Series", "S1E3 · Series"))
        assertFalse(relatedPlayback(false, false, false, "Artist · Album", "Artist · Other"))
        assertTrue(relatedPlayback(false, true, false, "", ""))
        assertFalse(relatedPlayback(true, false, true, "One", "Two"))
    }
}
