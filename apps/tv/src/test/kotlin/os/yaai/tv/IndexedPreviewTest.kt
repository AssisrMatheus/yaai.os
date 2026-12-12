package os.yaai.tv

import androidx.media3.common.C
import androidx.media3.extractor.SeekMap
import androidx.media3.extractor.SeekPoint
import androidx.media3.extractor.TrackAwareSeekMap
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

// spec: docs/specs/android-video.spec.md#seek-previews
@androidx.media3.common.util.UnstableApi
class IndexedPreviewTest {
    @Test fun onlyClearMedia3VideoTracksSupplyPreviewHeaders() {
        assertNull(previewEntry(C.TRACK_TYPE_AUDIO, false, 2, 6806, 119))
        assertNull(previewEntry(C.TRACK_TYPE_VIDEO, true, 1, 4283, 2520))
        assertNull(previewEntry(C.TRACK_TYPE_VIDEO, false, 1, 4283, 262145))
        assertEquals(VideoEntry(4283, 2520, 1), previewEntry(C.TRACK_TYPE_VIDEO, false, 1, 4283, 2520))
    }

    private class Recording : ByteWindow {
        var at = 0L
        val opens = mutableListOf<Long>()
        override fun open(position: Long): Long {
            at = position
            opens.add(position)
            return 10_000_000_000L - position
        }
        override fun read(buffer: ByteArray, offset: Int, length: Int): Int {
            repeat(length) { buffer[offset + it] = (at + it).toByte() }
            at += length
            return length
        }
        override fun close() = Unit
    }

    private val map = object : TrackAwareSeekMap {
        override fun isSeekable() = true
        override fun isSeekable(track: Int) = track == 3
        override fun getDurationUs() = 5_000_000L
        override fun getSeekPoints(timeUs: Long) = error("Must use the video track")
        override fun getSeekPoints(timeUs: Long, track: Int): SeekMap.SeekPoints {
            assertEquals(3, track)
            assertEquals(1_800_000L, timeUs)
            return SeekMap.SeekPoints(SeekPoint(0, 4096), SeekPoint(2_000_000, 5_000_000_001L))
        }
    }

    @Test fun samplesOnlyTheNearestVideoClusterAndExtendsThePrefix() {
        val recording = Recording()
        val bytes = PreviewBytes(recording).also { it.begin { true } }
        val preview = IndexedPreview(VideoEntry(10, 3, 3), map)
        val sizes = mutableListOf<Int>()
        val sample = preview.sample(bytes, 1800, { true }) { entry, number, cluster ->
            assertArrayEquals(byteArrayOf(10, 11, 12), entry)
            assertEquals(3, number)
            assertEquals(1, cluster.first().toInt())
            assertEquals(0, cluster.last().toInt())
            sizes.add(cluster.size)
            if (cluster.size > 131072) byteArrayOf(42) else byteArrayOf()
        }
        assertArrayEquals(byteArrayOf(42), sample)
        assertEquals(listOf(131072, 524288), sizes)
        assertEquals(listOf(0L, 5_000_000_001L), recording.opens)
        assertEquals(5_000_524_289L, recording.at)
    }

    @Test fun discardACancelledClipAndAvoidMoreReads() {
        val recording = Recording()
        val bytes = PreviewBytes(recording).also { it.begin { true } }
        val preview = IndexedPreview(VideoEntry(10, 3, 3), map)
        var wanted = true
        assertNull(preview.sample(bytes, 1800, { wanted }) { _, _, _ ->
            wanted = false
            byteArrayOf(42)
        })
        val stopped = recording.at
        assertNull(preview.sample(bytes, 1800, { wanted }) { _, _, _ -> error("cancelled") })
        assertEquals(stopped, recording.at)
    }
}
