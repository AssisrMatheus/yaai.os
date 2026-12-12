package os.yaai.tv

import kotlin.math.abs

// screen: docs/screens/tv-subtitle-controls.screen.md#behaviours
// A positive offset shows each line later than authored, a negative one earlier.
internal const val TIMING_STEP_MS = 100
internal const val TIMING_FAST_STEP_MS = 500
internal const val TIMING_LIMIT_MS = 10_000
internal const val TIMING_FAST_AFTER = 10

/** The offset after one press, or one key repeat, in [direction] (-1 earlier, 1 later). */
internal fun stepTiming(offsetMs: Int, direction: Int, repeat: Int): Int {
    val step = if (repeat >= TIMING_FAST_AFTER) TIMING_FAST_STEP_MS else TIMING_STEP_MS
    val sign = direction.coerceIn(-1, 1)
    val below = offsetMs - Math.floorMod(offsetMs, step)
    // Snap onto the step grid first so fast steps read 1.5 s, never 1.3 s then 1.8 s.
    val snapped = when {
        below == offsetMs -> offsetMs + sign * step
        sign > 0 -> below + step
        sign < 0 -> below
        else -> offsetMs
    }
    return snapped.coerceIn(-TIMING_LIMIT_MS, TIMING_LIMIT_MS)
}

internal enum class TimingDirection { IN_SYNC, LATER, EARLIER }

/** The words and tenths of a second the panel reads out for [offsetMs]. */
internal fun timingReading(offsetMs: Int): Pair<TimingDirection, Double> = when {
    offsetMs > 0 -> TimingDirection.LATER to abs(offsetMs) / 1000.0
    offsetMs < 0 -> TimingDirection.EARLIER to abs(offsetMs) / 1000.0
    else -> TimingDirection.IN_SYNC to 0.0
}

/** [tenths] formats one decimal place in the interface locale; the caller owns and reuses it (BP-I18N-022). */
internal fun timingLabel(context: android.content.Context, tenths: android.icu.text.NumberFormat, offsetMs: Int): String {
    val (direction, seconds) = timingReading(offsetMs)
    return when (direction) {
        TimingDirection.IN_SYNC -> context.getString(R.string.subtitle_in_sync)
        TimingDirection.LATER -> context.getString(R.string.subtitle_later, tenths.format(seconds))
        TimingDirection.EARLIER -> context.getString(R.string.subtitle_earlier, tenths.format(seconds))
    }
}

/** Negative times precede even a cue authored at zero. */
internal fun captionClock(positionMs: Long, offsetMs: Int): Long = positionMs - offsetMs
