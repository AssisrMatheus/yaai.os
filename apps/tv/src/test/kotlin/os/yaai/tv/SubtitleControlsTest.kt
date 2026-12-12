package os.yaai.tv

import androidx.media3.common.text.Cue
import androidx.media3.extractor.text.Subtitle
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

// screen: docs/screens/tv-subtitle-controls.screen.md#behaviours
class SubtitleControlsTest {
    @Test fun stepTimingByTenthsWithinTenSeconds() {
        assertEquals(100, stepTiming(0, 1, 0))
        assertEquals(-100, stepTiming(0, -1, 0))
        assertEquals(TIMING_LIMIT_MS, stepTiming(TIMING_LIMIT_MS, 1, 0))
        assertEquals(-TIMING_LIMIT_MS, stepTiming(-TIMING_LIMIT_MS, -1, 30))
    }

    @Test fun holdingStepsFasterOnAHalfSecondGrid() {
        assertEquals(100, stepTiming(0, 1, TIMING_FAST_AFTER - 1))
        assertEquals(1500, stepTiming(1300, 1, TIMING_FAST_AFTER))
        assertEquals(1000, stepTiming(1300, -1, TIMING_FAST_AFTER))
        assertEquals(-1500, stepTiming(-1300, -1, TIMING_FAST_AFTER))
        assertEquals(2000, stepTiming(1500, 1, TIMING_FAST_AFTER))
    }

    @Test fun readTimingAsDirectionAndSeconds() {
        assertEquals(TimingDirection.IN_SYNC to 0.0, timingReading(0))
        assertEquals(TimingDirection.LATER to 0.4, timingReading(400))
        assertEquals(TimingDirection.EARLIER to 1.5, timingReading(-1500))
    }

    @Test fun laterSubtitlesReadAnEarlierMediaTime() {
        assertEquals(9_600L, captionClock(10_000, 400))
        assertEquals(10_400L, captionClock(10_000, -400))
    }

    @Test fun delayedFirstCueClearsBeforeItsStartAndReappearsAfterSeekingBack() {
        // Record when the native track is asked for its first cue, without constructing Android text.
        val reads = mutableListOf<Long>()
        val track = object : Subtitle {
            override fun getEventTimeCount() = 1
            override fun getEventTime(index: Int) = 0L
            override fun getNextEventTimeIndex(timeUs: Long) = if (timeUs < 0) 0 else -1
            override fun getCues(timeUs: Long): List<Cue> {
                reads.add(timeUs)
                return emptyList()
            }
        }
        val cursor = CaptionCursor(track)
        fun frame(position: Long) = cursor.frame(captionClock(position, 400))
        assertEquals(emptyList<Cue>(), frame(100))
        assertNull(frame(399))
        assertEquals(emptyList<Long>(), reads)
        frame(400)
        assertEquals(listOf(0L), reads)
        assertEquals(emptyList<Cue>(), frame(0))
        frame(500)
        assertEquals(listOf(0L, 100_000L), reads)
    }

    @Test fun styleAndPositionWrapWhileSizeStops() {
        assertEquals(CaptionStyle.CLEAR, CaptionStyle.entries.cycle(CaptionStyle.SHADED, 1))
        assertEquals(CaptionStyle.SHADED, CaptionStyle.entries.cycle(CaptionStyle.CLEAR, -1))
        assertEquals(CaptionPlacement.LOW, CaptionPlacement.entries.cycle(CaptionPlacement.RAISED, 1))
    }
}

// screen: docs/screens/tv-settings.screen.md#subtitles
class SubtitleLookTest {
    @Test fun missingOrUnknownValuesReadAsTheClearDefault() {
        assertEquals(SubtitleLook(CaptionStyle.CLEAR, CaptionInk.WHITE, CaptionPlacement.LOW, 100), SubtitleLook.read { null })
        val odd = mapOf("subtitle_style" to "neon", "subtitle_color" to 3, "subtitle_scale" to 150)
        assertEquals(SubtitleLook(), SubtitleLook.read { odd[it] })
    }

    @Test fun storedValuesRoundTrip() {
        val look = SubtitleLook(CaptionStyle.SHADED, CaptionInk.YELLOW, CaptionPlacement.RAISED, 120)
        assertEquals(look, SubtitleLook.read { look.stored()[it] })
    }

    @Test fun previewFollowsFocusForOnePreferenceOnly() {
        val saved = SubtitleLook(size = 80)
        val styles = CaptionStyle.entries.map { it.key }
        val preview = lookPreview(saved, SubtitleLook.STYLE, styles)
        assertEquals(saved.copy(style = CaptionStyle.OUTLINE), preview(1))
        assertEquals(saved.copy(size = 120), lookPreview(saved, SubtitleLook.SIZE, CAPTION_SIZES)(2))
    }

    @Test fun sizeScalesTheUsableHeight() {
        val base = captionTextSize(1080, 24, 100)
        assertEquals(base * 1.2f, captionTextSize(1080, 24, 120), 0.01f)
        assertEquals(0f, captionTextSize(20, 24, 100), 0f)
    }
}
