package os.yaai.tv

import android.graphics.Typeface
import android.text.Annotation
import android.text.style.BackgroundColorSpan
import android.text.SpannableString
import android.text.Spanned
import android.text.style.ForegroundColorSpan
import android.text.style.RelativeSizeSpan
import android.text.style.StrikethroughSpan
import android.text.style.StyleSpan
import android.text.style.TypefaceSpan
import android.text.style.UnderlineSpan
import androidx.media3.common.Format
import androidx.media3.common.MimeTypes
import androidx.media3.common.text.Cue
import androidx.media3.common.util.Consumer
import androidx.media3.common.util.UnstableApi
import androidx.media3.extractor.text.CuesWithTiming
import androidx.media3.extractor.text.DefaultSubtitleParserFactory
import androidx.media3.extractor.text.SubtitleParser
import org.json.JSONObject

// spec: docs/specs/android-video.spec.md#styled-dialogue
@UnstableApi
internal class StyledParsers(
    private val native: SubtitleParser.Factory = DefaultSubtitleParserFactory()
) : SubtitleParser.Factory by native {
    override fun create(format: Format): SubtitleParser {
        val parser = native.create(format)
        if (format.sampleMimeType != MimeTypes.TEXT_SSA) return parser
        val init = format.initializationData
        if ((init.firstOrNull()?.size ?: 0) > 4096) return parser
        val header = init.getOrNull(1)?.let(::styleHeader).orEmpty()
        val columns = init.firstOrNull()?.toString(Charsets.UTF_8)?.let { "$it\n" }.orEmpty()
        return StyledDialogue(parser, header, columns)
    }
}

// Keep native timing and geometry even if the source contains unsupported tags.
@UnstableApi
internal class StyledDialogue(
    private val native: SubtitleParser,
    private val header: String,
    private val columns: String
) : SubtitleParser by native {
    private var sequence = 0L
    private external fun styles(header: String, sample: String): String

    override fun parse(data: ByteArray, offset: Int, length: Int, options: SubtitleParser.OutputOptions,
                       output: Consumer<CuesWithTiming>) {
        if (length !in 1..65536) {
            native.parse(data, offset, length, options, output)
            return
        }
        val sample = String(data, offset, length, Charsets.UTF_8).trimEnd('\u0000')
        val lines = org.json.JSONArray(styles(header, columns + sample))
        val events = List(lines.length()) { i ->
            val line = lines.getJSONObject(i)
            val interval = line.optJSONArray("interval")
            DialogueEvent(++sequence, nativeDialogue(line.getString("field")),
                interval?.getLong(0), interval?.getLong(1), line.getString("text").isEmpty(), line)
        }.groupBy { it.native }
        native.parse(data, offset, length, options) { group ->
            val slice = group.startTimeUs.coerceAtLeast(0) / 1000
            val counts = group.cues.groupingBy { it.text?.toString() }.eachCount()
            val matches = counts.mapValues { (text, count) ->
                activeEvents(events[text].orEmpty(), slice, count).iterator()
            }
            val cues = group.cues.mapNotNull { cue ->
                val text = cue.text?.toString() ?: return@mapNotNull cue
                val optionsForText = matches[text] ?: return@mapNotNull cue
                if (!optionsForText.hasNext()) return@mapNotNull cue
                val event = optionsForText.next()
                if (event.silent) return@mapNotNull null
                decorate(cue, event.value, event.id, (event.start ?: slice) - slice)
            }
            if (cues.isNotEmpty()) output.accept(CuesWithTiming(cues, group.startTimeUs, group.durationUs))
        }
    }

    private fun decorate(cue: Cue, line: JSONObject, id: Long, offset: Long): Cue {
        val text = line.getString("text")
        val runs = line.getJSONArray("runs")
        val result = SpannableString(text)
        var timed = false
        val base = line.optInt("base", 0)
        val original = cue.text as? Spanned
        original?.getSpans(0, original.length, BackgroundColorSpan::class.java)?.forEach {
            result.setSpan(it, 0, text.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        }
        for (i in 0 until runs.length()) {
            val run = runs.getJSONObject(i)
            val start = run.getInt("start")
            val end = run.getInt("end")
            if (!validRun(text, start, end)) return cue
            fun span(value: Any) = result.setSpan(value, start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
            val font = run.opt("font") as? String
            if (font != null && font.length in 1..96 && '/' !in font && '\\' !in font) span(TypefaceSpan(font))
            val style = (if (run.optBoolean("bold")) Typeface.BOLD else 0) or
                (if (run.optBoolean("italic")) Typeface.ITALIC else 0)
            if (style != 0) span(StyleSpan(style))
            if (run.optBoolean("underline")) span(UnderlineSpan())
            if (run.optBoolean("strike")) span(StrikethroughSpan())
            val size = run.optInt("size")
            if (base > 0 && size > 0 && base != size) span(RelativeSizeSpan((size.toFloat() / base).coerceIn(0.6f, 2f)))
            val timing = run.optJSONArray("timing")
            if (timing != null) {
                timed = true
                span(Annotation(KARAOKE, "${timing.getLong(0)}:${timing.getLong(1)}"))
            }
            if (!run.isNull("color")) span(ForegroundColorSpan(run.getLong("color").toInt()))
        }
        if (timed) result.setSpan(Annotation(EVENT, "$id:$offset"), 0, text.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        return cue.buildUpon().setText(result).build()
    }

}

// Match Media3's SSA cue before replacing vector coordinates with styled speech.
internal fun nativeDialogue(field: String): String = buildString {
    var start = 0
    while (start < field.length) {
        val open = field.indexOf('{', start)
        val close = if (open >= 0) field.indexOf('}', open + 1) else -1
        if (close < 0) {
            append(field, start, field.length)
            break
        }
        append(field, start, open)
        start = close + 1
    }
}.replace("\\N", "\n").replace("\\n", "\n").replace("\\h", "\u00a0")

internal fun validRun(text: String, start: Int, end: Int): Boolean =
    start >= 0 && start < end && end <= text.length && !text[start].isLowSurrogate() &&
        !text[end - 1].isHighSurrogate()

internal fun styleHeader(data: ByteArray): String {
    val size = minOf(data.size, 128 * 1024)
    val prefix = String(data, 0, size, Charsets.UTF_8)
    val complete = if (data.size > size) prefix.substringBeforeLast('\n', "") else prefix
    return complete.lineSequence().takeWhile { !it.trim().equals("[Events]", ignoreCase = true) }
        .joinToString("\n")
}

internal class DialogueEvent<T>(val id: Long, val native: String, val start: Long?, val end: Long?,
                                val silent: Boolean, val value: T)

internal fun <T> activeEvents(rows: List<DialogueEvent<T>>, slice: Long, count: Int): List<DialogueEvent<T>> {
    if (rows.isEmpty()) return emptyList()
    val active = rows.filter { it.start == null || it.end == null || slice in it.start until it.end }
    if (active.size == count) return active
    if (rows.all { it.silent }) return List(count) { rows.first() }
    return emptyList()
}

internal class DialogueAnchors {
    private var previous = mutableMapOf<Long, Long>()
    private var current = mutableMapOf<Long, Long>()

    fun anchor(id: Long, slice: Long, offset: Long): Long {
        val start = previous[id] ?: (slice + offset)
        current[id] = start
        return start
    }

    fun finish() {
        previous = current
        current = mutableMapOf()
    }

    fun clear() {
        previous.clear()
        current.clear()
    }
}

private const val EVENT = "yaai.ass.event"
private const val KARAOKE = "yaai.ass.word"

// The extractor must not queue future highlights ahead of the next packet.
@UnstableApi
internal class DialogueClock {
    private class Word(val start: Long, val end: Long, val from: Int, val to: Int)
    private class Line(val cue: Cue, val words: List<Word>)
    private var lines = emptyList<Line>()
    private var next = Long.MAX_VALUE
    private var last = Long.MIN_VALUE
    val active get() = lines.isNotEmpty()

    private val anchors = DialogueAnchors()
    fun clear() { lines = emptyList(); anchors.clear() }

    fun receive(cues: List<Cue>, time: Long) {
        lines = cues.map { cue ->
            val text = cue.text as? Spanned ?: return@map Line(cue, emptyList())
            val tags = text.getSpans(0, text.length, Annotation::class.java)
            val key = tags.firstOrNull { it.key == EVENT }?.value
            val id = key?.substringBefore(':')?.toLongOrNull() ?: return@map Line(cue, emptyList())
            val offset = key.substringAfter(':').toLongOrNull() ?: return@map Line(cue, emptyList())
            val origin = anchors.anchor(id, time, offset)
            val words = tags.mapNotNull { tag ->
                if (tag.key != KARAOKE) return@mapNotNull null
                val start = tag.value.substringBefore(':').toLongOrNull() ?: return@mapNotNull null
                val end = tag.value.substringAfter(':').toLongOrNull() ?: return@mapNotNull null
                Word(origin + start, origin + end, text.getSpanStart(tag), text.getSpanEnd(tag))
            }
            Line(cue, words)
        }.takeIf { rows -> rows.any { it.words.isNotEmpty() } }.orEmpty()
        anchors.finish()
        next = Long.MIN_VALUE
    }

    fun frame(time: Long): List<Cue>? {
        if (!active || (time >= last && time < next)) return null
        last = time
        next = Long.MAX_VALUE
        return lines.map { line ->
            var changed: SpannableString? = null
            for (word in line.words) {
                if (word.start > time) next = minOf(next, word.start)
                if (time !in word.start until word.end) continue
                next = minOf(next, word.end)
                val text = changed ?: SpannableString(line.cue.text).also { changed = it }
                text.setSpan(UnderlineSpan(), word.from, word.to, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                text.setSpan(StyleSpan(Typeface.BOLD), word.from, word.to, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
            }
            changed?.let { line.cue.buildUpon().setText(it).build() } ?: line.cue
        }
    }
}
