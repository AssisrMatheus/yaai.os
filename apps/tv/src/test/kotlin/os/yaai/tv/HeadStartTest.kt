package os.yaai.tv

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

// spec: docs/specs/tv-prefetch.spec.md#opening-bytes
class HeadStartTest {
    private val mib = 1024L * 1024
    private var clock = 0L
    private val store = HeadStore { clock }

    private fun plan(limit: Long, total: Long?): List<Pair<Long, Long>> {
        val windows = mutableListOf<Pair<Long, Long>>()
        var position = 0L
        while (true) {
            val size = headWindow(position, limit, total) ?: return windows
            windows += position to size
            position += size
        }
    }

    private fun bytes(start: Int, size: Int) = ByteArray(size) { (start + it).toByte() }

    private fun read(slice: HeadSlice): ByteArray {
        val out = ByteArray(slice.length.toInt())
        assertEquals(out.size, slice.copy(0, out, 0, out.size))
        return out
    }

    @Test fun headWindowsMatchTheRangesThePlayerRequestsFromZero() {
        assertEquals(listOf(0L to 2 * mib, 2 * mib to 2 * mib, 4 * mib to 2 * mib), plan(6 * mib, null))
        assertEquals(listOf(0L to 2 * mib, 2 * mib to mib), plan(6 * mib, 3 * mib))
        assertEquals(listOf(0L to 2 * mib), plan(2 * mib, null))
        assertEquals(listOf(0L to 100L), plan(2 * mib, 100))
    }

    @Test fun servesOnlyRequestsTheStoredBytesCoverEntirely() {
        val generation = store.begin(1, "a")
        assertTrue(store.append(generation, "v", 0, 10, bytes(0, 4)))
        assertTrue(store.append(generation, "v", 4, 10, bytes(4, 4)))
        assertArrayEquals(bytes(0, 8), read(store.take(1, "a", "v", 0, 8)!!))
        val across = store.take(1, "a", "v", 3, 3)!!
        assertArrayEquals(bytes(3, 3), read(across))
        assertEquals(10L, across.total)
        assertNull(store.take(1, "a", "v", 6, 4))
        assertNull(store.take(1, "a", "x", 0, 4))
        assertNotNull(store.take(1, "a", "v", 0, 4))
    }

    @Test fun refusesWindowsThatDoNotContinueTheStream() {
        val generation = store.begin(1, "a")
        assertFalse(store.append(generation, "v", 4, 10, bytes(4, 4)))
        assertTrue(store.append(generation, "v", 0, 10, bytes(0, 4)))
        assertFalse(store.append(generation, "v", 4, 11, bytes(4, 4)))
        assertNull(store.take(1, "a", "v", 0, 5))
    }

    @Test fun readingPastACompleteStreamDropsEveryStream() {
        val generation = store.begin(1, "a")
        store.append(generation, "v", 0, 10, bytes(0, 4))
        store.append(generation, "s", 0, 10, bytes(0, 4))
        assertNull(store.take(1, "a", "v", 4, 2))
        assertNotNull(store.take(1, "a", "s", 0, 4))
        store.finish(generation, "v")
        assertNull(store.take(1, "a", "v", 4, 2))
        assertNull(store.take(1, "a", "s", 0, 4))
        assertFalse(store.current(generation))
    }

    @Test fun anotherViewerOrRecordingNeverReadsAndDropsTheBytes() {
        val generation = store.begin(1, "a")
        store.append(generation, "v", 0, 10, bytes(0, 4))
        assertNull(store.take(2, "a", "v", 0, 4))
        assertNull(store.take(1, "a", "v", 0, 4))
        val next = store.begin(1, "a")
        store.append(next, "v", 0, 10, bytes(0, 4))
        assertNull(store.take(1, "b", "v", 0, 4))
        assertNull(store.take(1, "a", "v", 0, 4))
    }

    @Test fun bytesExpireAfterFiveMinutes() {
        val generation = store.begin(1, "a")
        store.append(generation, "v", 0, 10, bytes(0, 4))
        clock = 5 * 60 * 1000 - 1
        assertNotNull(store.take(1, "a", "v", 0, 4))
        clock = 5 * 60 * 1000
        assertNull(store.take(1, "a", "v", 0, 4))
        assertFalse(store.append(generation, "v", 4, 10, bytes(4, 4)))
    }

    @Test fun clearDropsBytesAndStopsTheRunningRead() {
        val generation = store.begin(1, "a")
        store.append(generation, "v", 0, 10, bytes(0, 4))
        store.clear()
        assertNull(store.take(1, "a", "v", 0, 4))
        assertFalse(store.current(generation))
        assertFalse(store.append(generation, "v", 4, 10, bytes(4, 4)))
    }

    @Test fun aNewerPrepareReplacesTheEarlierRecording() {
        val first = store.begin(1, "a")
        store.append(first, "v", 0, 10, bytes(0, 4))
        val second = store.begin(1, "b")
        assertFalse(store.current(first))
        assertFalse(store.append(first, "v", 4, 10, bytes(4, 4)))
        assertNull(store.take(1, "b", "v", 0, 4))
        assertTrue(store.append(second, "v", 0, 10, bytes(10, 4)))
        assertArrayEquals(bytes(10, 4), read(store.take(1, "b", "v", 0, 4)!!))
        store.expire(first)
        assertTrue(store.current(second))
    }

    @Test fun rotatedSignedAddressesOfTheSameFormatShareOneKey() {
        val keys = RecordingCache(1, "youtube", "a", emptyMap())
        val url = "https://r1.googlevideo.com/videoplayback?itag=137&clen=9&lmt=4&expire=1&sig=x"
        assertEquals(keys.resource(url), keys.resource(url.replace("expire=1&sig=x", "expire=2&sig=y")))
    }
}
