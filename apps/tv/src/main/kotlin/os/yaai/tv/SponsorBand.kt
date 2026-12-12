package os.yaai.tv

// spec: docs/specs/youtube-source.spec.md#community-services
// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
internal data class SponsorBand(val startMs: Double, val endMs: Double, val recordedMs: Double?) {
    fun appliesTo(durationMs: Int): Boolean = durationMs > 0 && startMs >= 0 && startMs < durationMs &&
        endMs.isFinite() && endMs > startMs &&
        (recordedMs == null || kotlin.math.abs(recordedMs - durationMs) <= 2000)
}
