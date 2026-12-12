package os.yaai.tv

import android.graphics.Bitmap
import android.media.MediaDataSource
import android.media.MediaMetadataRetriever
import androidx.media3.common.util.UnstableApi
import androidx.media3.extractor.TrackAwareSeekMap

// spec: docs/specs/android-video.spec.md#seek-previews
internal data class VideoEntry(val position: Long, val size: Int, val number: Int)

/** Use the existing immutable track index. Only the serial preview worker touches the sample data. */
@UnstableApi
internal class IndexedPreview(private val track: VideoEntry, private val map: TrackAwareSeekMap) {
    private external fun clip(entry: ByteArray, number: Int, cluster: ByteArray): ByteArray
    private var entry: ByteArray? = null

    fun frame(bytes: PreviewBytes, timeMs: Long, current: () -> Boolean): Bitmap? =
        sample(bytes, timeMs, current, ::clip)?.let(::decode)

    /** Only read successively longer prefixes when the sync block did not fit yet. */
    internal fun sample(
        bytes: PreviewBytes,
        timeMs: Long,
        current: () -> Boolean,
        pack: (ByteArray, Int, ByteArray) -> ByteArray,
    ): ByteArray? {
        if (!current()) return null
        val timeUs = timeMs.coerceIn(0, Long.MAX_VALUE / 1000) * 1000
        val points = map.getSeekPoints(timeUs, track.number)
        val target = if (points.second.timeUs - timeUs < timeUs - points.first.timeUs) points.second else points.first
        val length = bytes.size()
        if (length <= 0 || target.position !in 0 until length || track.position > length - track.size) return null
        val header = entry ?: ByteArray(track.size).also {
            if (!bytes.fillAt(track.position, it, 0)) return null
            entry = it
        }
        var cluster = byteArrayOf()
        for (limit in intArrayOf(128 * 1024, 512 * 1024, 2 * 1024 * 1024, 8 * 1024 * 1024)) {
            val size = minOf(limit.toLong(), length - target.position).toInt()
            if (size <= cluster.size || !current()) return null
            val previous = cluster.size
            cluster = cluster.copyOf(size)
            if (!bytes.fillAt(target.position, cluster, previous) || !current()) return null
            val sample = pack(header, track.number, cluster)
            if (sample.isNotEmpty()) return sample.takeIf { current() }
        }
        return null
    }

    private fun decode(sample: ByteArray): Bitmap? {
        val reader = MediaMetadataRetriever()
        return try {
            reader.setDataSource(ClipSource(sample))
            reader.getScaledFrameAtTime(0, MediaMetadataRetriever.OPTION_CLOSEST_SYNC, PREVIEW_WIDTH, PREVIEW_HEIGHT)
        } finally {
            reader.release()
        }
    }

    private fun PreviewBytes.fillAt(start: Long, data: ByteArray, previous: Int): Boolean {
        var filled = previous
        while (filled < data.size) {
            val count = read(start + filled, data, filled, data.size - filled)
            if (count <= 0) return false
            filled += count
        }
        return true
    }
}

/** The decoder receives one sync frame, no locator or reference to the network source. */
private class ClipSource(private val sample: ByteArray) : MediaDataSource() {
    override fun readAt(position: Long, buffer: ByteArray, offset: Int, size: Int): Int {
        if (position !in 0 until sample.size.toLong()) return -1
        val count = minOf(size, sample.size - position.toInt())
        sample.copyInto(buffer, offset, position.toInt(), position.toInt() + count)
        return count
    }

    override fun getSize() = sample.size.toLong()
    override fun close() = Unit
}
