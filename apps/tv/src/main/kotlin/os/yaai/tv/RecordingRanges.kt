package os.yaai.tv

import androidx.media3.common.C
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSpec
import java.io.EOFException
import java.io.IOException

// spec: docs/specs/android-video.spec.md#transport
private const val WINDOW = 2L * 1024 * 1024

/** Reject responses starting at the wrong offset, truncated windows and changing lengths. */
internal fun recordingSize(header: String?, start: Long, bytes: Long, known: Long?): Long? {
    val value = header?.takeIf { it.startsWith("bytes ") }?.substring(6) ?: return null
    val total = value.substringAfter('/', "").toLongOrNull() ?: return null
    val last = value.substringAfter('-', "").substringBefore('/').toLongOrNull() ?: return null
    if (value.substringBefore('-').toLongOrNull() != start || start < 0 || start >= total) return null
    if (known != null && known != total) return null
    if (bytes !in 1..WINDOW || last < start || last >= total || last - start != minOf(bytes, total - start) - 1) return null
    return total
}

/** Expose one logical file to Media3, using finite byte intervals on the wire.
 * Cache keys stay at the original URI. Each window reuses the same restricted client.
 */
// spec: docs/specs/android-video.spec.md#transport
@UnstableApi
internal class RecordingRanges(private val input: DataSource) : DataSource by input {
    private var request: DataSpec? = null
    private var position = 0L
    private var end = 0L
    private var windowEnd = 0L
    private var total: Long? = null

    override fun open(dataSpec: DataSpec): Long {
        request = dataSpec
        position = dataSpec.position
        total = null
        end = if (dataSpec.length == C.LENGTH_UNSET.toLong()) Long.MAX_VALUE
            else position + minOf(dataSpec.length, Long.MAX_VALUE - position)
        next()
        return end - position
    }

    private fun next() {
        val spec = request ?: throw IOException("Recording closed")
        val size = minOf(WINDOW, end - position)
        if (size <= 0) throw EOFException()
        input.open(spec.buildUpon().setPosition(position).setLength(size).build())
        val range = input.responseHeaders.entries.firstOrNull { it.key.equals("Content-Range", true) }
            ?.value?.singleOrNull()
        val length = recordingSize(range, position, size, total) ?: throw IOException("Invalid recording interval")
        total = length
        end = minOf(end, length)
        windowEnd = position + minOf(size, end - position)
    }

    override fun read(buffer: ByteArray, offset: Int, length: Int): Int {
        if (length == 0) return 0
        if (position == end) return C.RESULT_END_OF_INPUT
        if (position == windowEnd) {
            input.close()
            next()
        }
        val count = input.read(buffer, offset, minOf(length.toLong(), windowEnd - position).toInt())
        if (count == C.RESULT_END_OF_INPUT) throw EOFException()
        position += count
        return count
    }

    override fun close() {
        request = null
        input.close()
    }
}
