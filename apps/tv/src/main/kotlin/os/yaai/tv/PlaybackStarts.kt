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

    // screen: docs/screens/tv-search.screen.md#behaviours
    /** Caller has checked the collection ticket. Only initial navigation can survive a pause. */
    fun acceptsOpen(ticket: Long, switching: Boolean, folder: Boolean) =
        accepts(ticket) || (!switching && folder)
}
