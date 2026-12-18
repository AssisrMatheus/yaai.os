package os.yaai.tv

// spec: docs/specs/tv-prefetch.spec.md#intents
// INV-UI-009: the content a focus points at is read before the viewer activates it.

/** Destinations whose first page comes from a service. Every other tab reads device data only. */
internal enum class PrefetchRoute { HOME, LIBRARY, VIDEOS, LIVE }

/** Navigation order: Search, Queue, Home, Library, Videos, Live, TV, Apps, Settings. */
private val tabRoutes = mapOf(2 to PrefetchRoute.HOME, 3 to PrefetchRoute.LIBRARY, 4 to PrefetchRoute.VIDEOS, 5 to PrefetchRoute.LIVE)

// spec: docs/specs/tv-prefetch.spec.md#intents
// BP-NAV-015: the focused tab first, then its right neighbour. The tab already on screen needs no read.
internal fun prefetchRoutes(focused: Int, current: Int): List<PrefetchRoute> =
    listOf(focused, focused + 1).filter { it != current }.mapNotNull(tabRoutes::get)

/** YouTube account actions that only fill the read-ahead buffer. */
internal object Warm {
    const val FEED = 48
    const val ROW = 49
    const val PAGE = 50
    const val RECORDING = 51
    const val BROADCASTS = 52
    val kinds = FEED..BROADCASTS
}

/** The part of a queued account action that decides whether a prefetch serves it. */
internal data class QueuedRead(val kind: Int, val index: Int, val term: String = "")

// spec: docs/specs/tv-prefetch.spec.md#handover
// A running prefetch is joined only by the read it serves. Any other activation ends it.
internal fun prefetchServes(warm: QueuedRead, next: QueuedRead): Boolean = when (warm.kind) {
    Warm.FEED -> next.kind == 0 && next.index == warm.index || warm.index == 2 && next.kind == 39
    Warm.ROW -> next.kind == 36 && next.index == warm.index
    Warm.PAGE -> next.kind == 5 && next.index == warm.index
    Warm.BROADCASTS -> next.kind == warm.index
    Warm.RECORDING -> next.kind == 28 && recordingOf(warm.term)?.let { it == recordingOf(next.term) } == true
    else -> false
}

private val leadingVideo = Regex("""^\["([A-Za-z0-9_-]{1,32})"""")

/** The video identifier leading a playback or prepare request. Identifiers never need JSON escapes. */
internal fun recordingOf(term: String): String? = leadingVideo.find(term)?.groupValues?.get(1)

// spec: docs/specs/tv-prefetch.spec.md#handover
// A prefetch stays current while no activation waits behind it, or the first waiting activation is the read it
// serves. Prefetches queued in between never shield it.
internal fun prefetchCurrent(warm: QueuedRead, queued: List<QueuedRead>): Boolean =
    queued.firstOrNull { it.kind !in Warm.kinds }?.let { prefetchServes(warm, it) } ?: true

// spec: docs/specs/tv-prefetch.spec.md#library-worker
// Prefetch generations never collide with the screen's request counter.
internal class PrefetchTickets {
    private var last = 1L shl 40
    fun next() = ++last
}

// spec: docs/specs/tv-prefetch.spec.md#intents
/** One read per shelf page: a row is prefetched again only after its previous page was shown. */
internal class OncePerPage<K> {
    private val asked = mutableSetOf<K>()
    fun first(key: K) = asked.add(key)
    fun shown(key: K) { asked.remove(key) }
    fun clear() = asked.clear()
}

// spec: docs/specs/tv-prefetch.spec.md#intents
/** Sustained focus before a playback plan is prepared. */
internal const val PREPARE_DWELL_MS = 350L

// spec: docs/specs/tv-prefetch.spec.md#handover
/** A prepared Twitch plan serves one start within two minutes. */
internal const val TWITCH_PLAN_MS = 120_000L

/** Single-use results keyed by what was asked, with an expiry. */
internal class TakeOnce<K, V>(private val lifetimeMs: Long, private val limit: Int = 8, private val clock: () -> Long) {
    private val entries = LinkedHashMap<K, Pair<Long, V>>()

    @Synchronized fun put(key: K, value: V) {
        entries.remove(key)
        entries[key] = clock() to value
        while (entries.size > limit) entries.remove(entries.keys.first())
    }

    @Synchronized fun take(key: K): V? {
        val (arrived, value) = entries.remove(key) ?: return null
        return value.takeIf { clock() - arrived <= lifetimeMs }
    }

    /** Whether [key] holds a result that could still be taken. */
    @Synchronized fun holds(key: K): Boolean = entries[key]?.let { clock() - it.first <= lifetimeMs } == true

    @Synchronized fun clear() = entries.clear()
}
