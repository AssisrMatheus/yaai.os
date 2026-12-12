package os.yaai.tv

import java.time.Instant
import java.time.format.DateTimeFormatterBuilder
import java.util.concurrent.atomic.AtomicLong

// spec: docs/specs/android-video.spec.md#playback-diagnostics
// invariant: INV-LOGGING-001
/** One native player open. All measurements are numeric, including absent times (-1). */
internal class PlaybackTrace(private val start: Long, private val emit: (String) -> Unit = System.err::println) {
    private val operation = sequence.incrementAndGet()
    private var ready = -1L
    private var picture = -1L
    private var stalls = 0

    fun buffering() {
        if (ready >= 0) stalls++
    }

    fun ready(now: Long) {
        if (ready < 0) ready = now - start
    }

    fun picture(now: Long) {
        if (picture >= 0) return
        picture = now - start
        emit(record("first frame", "elapsed_ms=$picture"))
    }

    fun finish(now: Long, width: Int, height: Int, rendered: Int, dropped: Int, burst: Int) {
        emit(record("player closed", "elapsed_ms=${now - start} ready_ms=$ready first_frame_ms=$picture " +
            "buffer_events=$stalls width=$width height=$height rendered=$rendered dropped=$dropped max_burst=$burst"))
    }

    fun spans(cues: Int, fonts: Int, colors: Int) {
        emit(record("text cues", "cues=$cues fonts=$fonts colors=$colors"))
    }

    fun preview(spent: Long, opens: Int, high: Long, skipped: Long) {
        emit(record("preview interrupted", "bytes=$spent opens=$opens high=$high skipped=$skipped"))
    }

    fun unsupported() = emit(record("preview unsupported", ""))

    private fun record(title: String, fields: String) = line(title, operation, fields)

    companion object {
        private val sequence = AtomicLong()
        private val utc = DateTimeFormatterBuilder().appendInstant(3).toFormatter()
        private fun line(title: String, operation: Long, fields: String) =
            "${utc.format(Instant.now())} debug tv.playback $title operation=$operation $fields"

        fun history(generation: Long, reported: Boolean) {
            System.err.println(line("history response", generation, "reported=$reported"))
        }
    }
}
