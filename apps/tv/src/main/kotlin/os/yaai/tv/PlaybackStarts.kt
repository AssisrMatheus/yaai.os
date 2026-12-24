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

// screen: docs/screens/tv-queue.screen.md#behaviours
/** Compare the media clock without multiplying a potentially unbounded duration. */
internal fun watchedEnough(positionMs: Long, durationMs: Long) =
    durationMs > 0 && positionMs >= durationMs - durationMs / 10

/** A removed occurrence has no retry target. Its saved order still owns terminal events. */
internal fun shouldAdvance(state: String, run: QueueRun?) =
    state == "ended" || (state == "failed" && run != null)

/** A detached player finishes its remaining time after its occurrence has been removed. */
internal class QueueRun(val resume: (() -> Unit)?) {
    fun steps(head: Long?) = DirectSteps(entry = head, next = resume != null)
}

// screen: docs/screens/tv-queue.screen.md#events
/** Retain at most one terminal event while a queue edit is in flight. */
internal class QueueCompletion {
    private var pending: Pair<Long, String>? = null

    fun record(entry: Long, state: String) {
        pending = entry to state
    }

    fun clear() { pending = null }

    fun take(entry: Long, state: String, busy: Boolean): String? {
        if (busy) return null
        val event = pending ?: return null
        clear()
        if (event.first != entry || event.second != state) return null
        return if (state == "failed") "failed" else "next"
    }
}
