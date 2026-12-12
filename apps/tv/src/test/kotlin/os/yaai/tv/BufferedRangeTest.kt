package os.yaai.tv

import org.junit.Assert.assertEquals
import org.junit.Test

// spec: docs/specs/android-video.spec.md#disk-read-ahead
class BufferedRangeTest {
    @Test fun variableBitrateUsesIndexedTimeAndStopsAtTheFirstHole() {
        val offsets = listOf(0L, 100L, 150L, 700L, 750L)
        fun end(length: Long) = indexedEnd(14, 49, {
            val index = (it / 10).toInt()
            MediaBoundary(index * 10L, offsets[index])
        }) { assertEquals(100L, it); length }
        assertEquals(14L, end(-1))
        assertEquals(14L, end(49))
        assertEquals(20L, end(599))
        assertEquals(30L, end(600))
        assertEquals(40L, end(650))
    }

    @Test fun segmentsOverlapMemoryOnlyOnceAndCannotBridgeMissingMedia() {
        val starts = listOf(0L, 9L, 20L, 30L, 45L)
        fun end(from: Long, missing: Int) = segmentEnd(from, starts.size,
            { starts[it] }, { if (it == 1) 11 else 10 }, { it != missing })
        assertEquals(13L, end(13, 1))
        assertEquals(30L, end(13, 3))
        assertEquals(40L, end(20, 1))
        assertEquals(55L, end(46, 1))
    }
}
