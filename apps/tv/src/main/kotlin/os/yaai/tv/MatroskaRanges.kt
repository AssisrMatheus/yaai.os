package os.yaai.tv

import android.net.Uri
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSpec
import androidx.media3.extractor.DefaultExtractorsFactory
import androidx.media3.extractor.Extractor
import androidx.media3.extractor.ExtractorInput
import androidx.media3.extractor.ExtractorsFactory
import androidx.media3.extractor.ForwardingExtractor
import androidx.media3.extractor.ForwardingExtractorInput
import androidx.media3.extractor.PositionHolder
import androidx.media3.extractor.mkv.EbmlProcessor
import androidx.media3.extractor.mkv.MatroskaExtractor
import java.io.IOException

// spec: docs/specs/android-video.spec.md#matroska-attachments
private const val ATTACHMENTS = 0x1941A469
private const val MIN_SKIP = 1024 * 1024

/** A short skip costs less than reopening the connection. Check the extent before adding it. */
internal fun attachmentEnd(position: Long, size: Int, length: Long): Long? =
    if (size >= MIN_SKIP && position >= 0 && length >= position && size <= length - position)
        position + size else null

/** Keep the normal sniff order and the same styled subtitle parser on every container. */
@UnstableApi
internal class LibraryExtractors : ExtractorsFactory {
    private val defaults = DefaultExtractorsFactory().setSubtitleParserFactory(StyledParsers())

    override fun createExtractors() = wrap(defaults.createExtractors())

    override fun createExtractors(uri: Uri, responseHeaders: Map<String, List<String>>) =
        wrap(defaults.createExtractors(uri, responseHeaders))

    private fun wrap(extractors: Array<Extractor>): Array<Extractor> {
        for (index in extractors.indices) {
            if (extractors[index] is MatroskaExtractor) extractors[index] = RangeReader(LibraryMatroska())
        }
        return extractors
    }
}

/** Only the ignored attachment collection is eligible. Never infer a skip from a block size. */
@UnstableApi
private class LibraryMatroska : MatroskaExtractor(StyledParsers()) {
    override fun getElementType(id: Int): Int =
        if (id == ATTACHMENTS) EbmlProcessor.ELEMENT_TYPE_BINARY else super.getElementType(id)

    override fun binaryElement(id: Int, size: Int, input: ExtractorInput) {
        if (id != ATTACHMENTS) return super.binaryElement(id, size, input)
        val end = attachmentEnd(input.position, size, input.length)
        if (end != null && input is RangeInput) input.resumeAt = end else input.skipFully(size)
    }
}

// Media3 1.11.1 resets the EBML element state *after* binaryElement returns, then queries
// the position before processing the next element. Yield there, never inside the callback.
private class Reopen(val offset: Long) : IOException()

@UnstableApi
private class RangeInput(val source: ExtractorInput) : ForwardingExtractorInput(source) {
    var resumeAt: Long? = null

    override fun getPosition(): Long {
        resumeAt?.let { throw Reopen(it) }
        return super.getPosition()
    }
}

@UnstableApi
private class RangeReader(extractor: LibraryMatroska) : ForwardingExtractor(extractor) {
    private var window: RangeInput? = null

    override fun read(input: ExtractorInput, seekPosition: PositionHolder): Int {
        val wrapper = window?.takeIf { it.source === input } ?: RangeInput(input).also { window = it }
        return try {
            super.read(wrapper, seekPosition)
        } catch (jump: Reopen) {
            window = null
            seekPosition.position = jump.offset
            Extractor.RESULT_SEEK
        }
    }
}

// spec: docs/specs/android-video.spec.md#matroska-attachments
/** Keep single-byte EBML reads out of CacheDataSource and OkHttp. One instance per loader. */
@UnstableApi
internal class LibraryWindow(private val source: DataSource) : DataSource by source {
    private val block = ByteArray(64 * 1024)
    private var offset = 0
    private var end = 0

    override fun open(dataSpec: DataSpec): Long {
        clear()
        return source.open(dataSpec)
    }

    override fun read(buffer: ByteArray, position: Int, length: Int): Int {
        if (length == 0) return 0
        if (offset == end) {
            if (length >= block.size) return source.read(buffer, position, length)
            val count = source.read(block, 0, block.size)
            if (count <= 0) return count
            offset = 0
            end = count
        }
        val count = minOf(length, end - offset)
        block.copyInto(buffer, position, offset, offset + count)
        offset += count
        return count
    }

    override fun close() {
        clear()
        source.close()
    }

    private fun clear() {
        offset = 0
        end = 0
    }
}
