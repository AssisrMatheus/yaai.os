package os.yaai.tv

// screen: docs/screens/tv-home.screen.md#lifecycle
/** Playback requests issued before a pause stay invalid after returning to Home. */
internal class PlaybackStarts {
    var resumed = false
        private set
    var generation = 0L
        private set

    fun resume() { resumed = true }
    fun pause() {
        resumed = false
        invalidate()
    }

    fun invalidate() { generation++ }
    fun accepts(ticket: Long) = resumed && ticket == generation
}
