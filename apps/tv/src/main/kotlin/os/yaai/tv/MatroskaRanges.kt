package os.yaai.tv

import android.net.Uri
import androidx.media3.common.C
import androidx.media3.common.util.UnstableApi
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSpec
import androidx.media3.extractor.DefaultExtractorsFactory
import androidx.media3.extractor.Extractor
import androidx.media3.extractor.ExtractorInput
import androidx.media3.extractor.ExtractorsFactory
import androidx.media3.extractor.ExtractorOutput
import androidx.media3.extractor.ForwardingExtractorOutput
import androidx.media3.extractor.SeekMap
import androidx.media3.extractor.TrackAwareSeekMap
import androidx.media3.extractor.ForwardingExtractor
import androidx.media3.extractor.ForwardingExtractorInput
import androidx.media3.extractor.PositionHolder
import androidx.media3.extractor.mkv.EbmlProcessor
import androidx.media3.extractor.mkv.MatroskaExtractor
import java.io.IOException

// spec: docs/specs/android-video.spec.md#matroska-attachments
private const val ATTACHMENTS = 0x1941A469
private const val TRACK_ENTRY = 0xae
private const val MIN_SKIP = 1024 * 1024

/** A short skip costs less than reopening the connection. Check the extent before adding it. */
internal fun attachmentEnd(position: Long, size: Int, length: Long): Long? =
    if (size >= MIN_SKIP && position >= 0 && length >= position && size <= length - position)
        position + size else null

/** Keep the normal sniff order and the same styled subtitle parser on every container. */
@UnstableApi
internal class LibraryExtractors(private val library: Boolean = true) : ExtractorsFactory {
    @Volatile var index: SeekMap? = null
        private set
    @Volatile var preview: IndexedPreview? = null
        private set
    private val defaults = DefaultExtractorsFactory().setSubtitleParserFactory(StyledParsers())

    override fun createExtractors() = wrap(defaults.createExtractors())

    override fun createExtractors(uri: Uri, responseHeaders: Map<String, List<String>>) =
        wrap(defaults.createExtractors(uri, responseHeaders))

    private fun wrap(extractors: Array<Extractor>): Array<Extractor> {
        for (index in extractors.indices) {
            val source = if (library && extractors[index] is MatroskaExtractor)
                RangeReader(LibraryMatroska()) { preview = it } else extractors[index]
            extractors[index] = object : ForwardingExtractor(source) {
                override fun init(output: ExtractorOutput) {
                    super.init(object : ForwardingExtractorOutput(output) {
                        override fun seekMap(map: SeekMap) {
                            this@LibraryExtractors.index = map.takeIf { it.isSeekable }
                            super.seekMap(map)
                        }
                    })
                }
            }
        }
        return extractors
    }
}

/** Media3 has translated the Matroska type by the time TrackEntry ends. */
@UnstableApi
internal fun previewEntry(type: Int, encrypted: Boolean, number: Int, position: Long, size: Long): VideoEntry? =
    if (type == C.TRACK_TYPE_VIDEO && !encrypted && number > 0 && position >= 0 && size in 1..262144L)
        VideoEntry(position, size.toInt(), number) else null

/** Only the ignored attachment collection is eligible. Never infer a skip from a block size. */
@UnstableApi
private class LibraryMatroska : MatroskaExtractor(StyledParsers()) {
    private var entryPosition = 0L
    private var entrySize = 0L
    private var video: VideoEntry? = null
    private var skipped = false

    fun preview(map: SeekMap): IndexedPreview? {
        val track = video ?: return null
        if (!skipped || map !is TrackAwareSeekMap || !map.isSeekable(track.number)) return null
        return IndexedPreview(track, map)
    }

    override fun startMasterElement(id: Int, position: Long, size: Long) {
        super.startMasterElement(id, position, size)
        if (id == TRACK_ENTRY) {
            entryPosition = position
            entrySize = size
        }
    }

    override fun endMasterElement(id: Int) {
        if (id == TRACK_ENTRY && video == null) {
            val track = getCurrentTrack(id)
            video = previewEntry(track.type, track.hasContentEncryption, track.number, entryPosition, entrySize)
        }
        super.endMasterElement(id)
    }

    override fun getElementType(id: Int): Int =
        if (id == ATTACHMENTS) EbmlProcessor.ELEMENT_TYPE_BINARY else super.getElementType(id)

    override fun binaryElement(id: Int, size: Int, input: ExtractorInput) {
        if (id != ATTACHMENTS) return super.binaryElement(id, size, input)
        val end = attachmentEnd(input.position, size, input.length)
        if (end != null && input is RangeInput) {
            skipped = true
            input.resumeAt = end
        } else input.skipFully(size)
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
private class RangeReader(
    private val extractor: LibraryMatroska,
    private val publish: (IndexedPreview?) -> Unit,
) : ForwardingExtractor(extractor) {
    override fun init(output: ExtractorOutput) {
        super.init(object : ForwardingExtractorOutput(output) {
            override fun seekMap(map: SeekMap) {
                publish(extractor.preview(map))
                super.seekMap(map)
            }
        })
    }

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
