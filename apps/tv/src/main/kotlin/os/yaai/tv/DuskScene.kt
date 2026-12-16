package os.yaai.tv

import kotlin.math.sin
import kotlin.random.Random

// screen: docs/screens/tv-screensaver.screen.md#data
internal enum class DuskStyle(val geometry: List<Int>, val fringe: Int) {
    // First sixteen inspector controls, then chromatic aberration.
    FLOW(listOf(54, 42, 16, 50, 50, 50, 12, 0, 74, 47, 44, 68, 43, 52, 38, 48), 22),
    ORBIT(listOf(24, 18, 10, 50, 50, 44, 0, 56, 30, 42, 14, 85, 38, 66, 34, 96), 29),
    DUNES(listOf(14, 0, 0, 50, 50, 72, 83, 0, 16, 52, 94, 0, 30, 22, 17, 0), 6),
    FACETS(listOf(0, 0, 0, 50, 50, 54, 0, 0, 85, 38, 22, 0, 0, 0, 0, 0), 36),
    NEBULA(listOf(38, 23, 12, 50, 50, 50, 0, 0, 0, 36, 9, 0, 56, 32, 27, 0), 12)
}

internal fun drawDusk(random: Random): DuskScene? {
    if (!random.nextBoolean()) return null
    val style = DuskStyle.entries.random(random)
    fun pick(low: Int, high: Int) = random.nextInt(low, high + 1)
    return DuskScene(style, random.nextInt(1 shl 24),
        grain = pick(12, 19), grainSize = pick(1, 8), contrast = pick(25, 70),
        warmth = pick(30, 85), saturation = pick(35, 80),
        exposure = pick(30, if (style == DuskStyle.DUNES) 40 else 60),
        vignette = pick(10, 55), black = pick(40, 70),
        speed = if (style == DuskStyle.FACETS) pick(35, 60) else pick(10, 20))
}

internal data class DuskScene(
    val style: DuskStyle, val seed: Int, val grain: Int, val grainSize: Int,
    val contrast: Int, val warmth: Int, val saturation: Int, val exposure: Int,
    val vignette: Int, val black: Int, val speed: Int
) {
    // Same uniform offsets and quadratic master clock as the Dusk inspector.
    fun inputs() = FloatArray(40).also { s ->
        s[0] = seed.toFloat()
        style.geometry.forEachIndexed { i, amount -> s[i + 1] = amount / 100f }
        listOf(grain, grainSize, style.fringe, contrast, warmth, saturation, exposure, vignette)
            .forEachIndexed { i, amount -> s[i + 17] = amount / 100f }
        s[25] = style.ordinal.toFloat()
        s[35] = black / 100f
        s[36] = .62f
        if (style == DuskStyle.NEBULA) {
            s[37] = .8f
            s[38] = .52f
            s[39] = .68f
        }
    }

    fun advance(s: FloatArray, seconds: Float) {
        s[34] = seconds // Star clock, independent of camera speed.
        val phase = seconds * speed * speed / 28000f
        for (i in 26..33) s[i] = phase
        // A small travelling offset also moves the presets with zero base strength.
        val slow = seconds * .025f
        s[1] = style.geometry[0] / 100f + .05f * (1f + sin(seed % 37 + slow))
        s[2] = style.geometry[1] / 100f + .025f * (1f + sin(seed % 53 - slow))
    }
}

// Stop zero belongs to the viewer. Replaying the seed keeps the other stops
// fixed as the picker changes focus, including during a dissolve.
internal fun duskPalette(primary: Int, seed: Int): FloatArray {
    val random = Random(seed)
    val accents = random.nextInt(2, 6)
    val colors = FloatArray(3 * (1 + accents))
    for (i in 0..2) colors[i] = ((primary shr (16 - 8 * i)) and 255) / 255f
    for (stop in 1..accents) {
        // Shuffle a bright, a midtone and a dark channel to avoid muddy greys.
        val channels = listOf(random.nextInt(180, 256), random.nextInt(80, 180), random.nextInt(16, 80))
        channels.shuffled(random).forEachIndexed { i, value -> colors[3 * stop + i] = value / 255f }
    }
    return colors
}
