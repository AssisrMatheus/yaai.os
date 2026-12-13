package os.yaai.tv

// spec: docs/specs/youtube-source.spec.md#community-services
// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
internal data class SponsorBand(val startMs: Double, val endMs: Double, val recordedMs: Double?, val mute: Boolean = false) {
    fun appliesTo(durationMs: Int): Boolean = durationMs > 0 && startMs >= 0 && startMs < durationMs &&
        endMs.isFinite() && endMs > startMs &&
        (recordedMs == null || kotlin.math.abs(recordedMs - durationMs) <= 2000)
}

internal fun List<SponsorBand>.mutedAt(positionMs: Long, durationMs: Int) =
    any { it.mute && it.appliesTo(durationMs) && positionMs >= it.startMs && positionMs < it.endMs }

// The source returns start-ordered intervals. Subtract their union without changing the seek scale.
internal fun List<SponsorBand>.durationWithoutSkips(durationMs: Int): Long? {
    var through = 0.0
    var removed = 0.0
    for (band in this) {
        if (band.mute || !band.appliesTo(durationMs)) continue
        val start = maxOf(through, band.startMs)
        val end = minOf(durationMs.toDouble(), band.endMs)
        if (end > start) {
            removed += end - start
            through = end
        }
    }
    return if (removed > 0) (durationMs - removed).coerceAtLeast(0.0).toLong() else null
}

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
// Keep the existing controls deadline through buffering and its matching ready event.
internal class SponsorSeek {
    var active = false
        private set

    fun begin() { active = true }
    fun cancel() { active = false }

    fun onState(state: String): Boolean {
        if (!active) return false
        if (state == "buffering") return true
        cancel()
        return state == "ready"
    }
}
