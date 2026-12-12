package os.yaai.tv

// spec: docs/specs/android-video.spec.md#disk-read-ahead
internal data class MediaBoundary(val timeMs: Long, val offset: Long)

// The extractor may return the same preceding keyframe for many adjacent times.
// Bisect time, never the ratio of bytes to duration.
internal fun indexedEnd(
    memory: Long,
    duration: Long,
    boundary: (Long) -> MediaBoundary,
    contiguousBytes: (Long) -> Long
): Long {
    if (memory !in 0 until duration) return memory
    val anchor = boundary(memory)
    if (anchor.timeMs !in 0..memory || anchor.offset < 0) return memory
    val length = contiguousBytes(anchor.offset)
    if (length <= 0) return memory
    var low = memory
    var high = duration
    var end = memory
    while (low < high) {
        val middle = low + (high - low + 1) / 2
        val point = boundary(middle)
        if (point.offset < anchor.offset || point.timeMs !in anchor.timeMs..middle) return memory
        if (point.offset - anchor.offset <= length) {
            low = middle
            end = maxOf(end, point.timeMs)
        } else high = middle - 1
    }
    return end
}

internal inline fun segmentEnd(
    memoryUs: Long, count: Int, start: (Int) -> Long, duration: (Int) -> Long, cached: (Int) -> Boolean
): Long {
    var low = 0
    var high = count
    while (low < high) {
        val mid = (low + high) ushr 1
        if (start(mid) + duration(mid) <= memoryUs) low = mid + 1 else high = mid
    }
    var end = memoryUs
    for (index in low until count) {
        val time = start(index)
        if (time > end || !cached(index)) break
        end = maxOf(end, time + duration(index))
    }
    return end
}
