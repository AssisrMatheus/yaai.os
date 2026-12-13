package os.yaai.tv

import org.junit.Assert.assertEquals
import org.junit.Test

// screen: docs/screens/youtube-home.screen.md#behaviours
class YouTubeCardTest {
    @Test fun historyFillsOnlyMissingLabels() {
        val tile = RecordingLabels("Channel", null, "12K views")
        val filled = tile.fill(RecordingLabels("Channel", "2d ago", "12,450 views"))
        assertEquals(false, filled.incomplete)
        assertEquals("Channel\u20032d ago", filled.credit("\u2003"))
        assertEquals("Channel\u20032d ago\u200312K views", filled.playback("\u2003"))
    }

    @Test fun recordingViewsAreOnlyInThePlaybackHeading() {
        val labels = RecordingLabels("Les pêches", "il y a 3 jours", "18 k vues")
        assertEquals("Les pêches\u2003il y a 3 jours", labels.credit("\u2003"))
        assertEquals("1:04:23\u2003il y a 3 jours", labels.byline("\u2003", "1:04:23"))
        assertEquals("Les pêches\u2003il y a 3 jours\u200318 k vues", labels.playback("\u2003"))
    }

    @Test fun missingLabelsLeaveNoOrphanSeparator() {
        val history = RecordingLabels("Canal", null, "13 mil visualizações")
        assertEquals("Canal", history.credit("\u2003"))
        assertEquals("", history.byline("\u2003", null))
        assertEquals("Canal\u200313 mil visualizações", history.playback("\u2003"))
        assertEquals("2 days ago", RecordingLabels(" ", "2 days ago", null).credit("\u2003"))
    }
}
