package os.yaai.tv

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

// screen: docs/screens/tv-screensaver.screen.md#behaviours
class ScreensaverTest {
    // screen: docs/screens/tv-screensaver.screen.md#lifecycle
    @Test fun onlyRestartedHomeInTheSameBootRecoversTheSaver() {
        assertTrue(restoreSaver(home = true, savedBoot = 20, boot = 20))
        assertFalse(restoreSaver(home = false, savedBoot = 20, boot = 20))
        assertFalse(restoreSaver(home = true, savedBoot = 20, boot = 21))
        assertFalse(restoreSaver(home = true, savedBoot = -1, boot = -1))
        assertFalse(restoreSaver(home = true, savedBoot = -1, boot = 20))
    }

    // screen: docs/screens/tv-screensaver.screen.md#lifecycle
    @Test fun aFullHdCanvasOnAUhdTvKeepsTheSourceGateButBoundsDecodedPixels() {
        val output = TvOutput(3840, 2160)
        val canvas = TvOutput(1920, 1080)
        assertEquals(null, output.decodeSize(1920, 1080, canvas))
        val photo = requireNotNull(output.decodeSize(7680, 4320, canvas))
        assertTrue(photo.width in 1920..2100 && photo.height in 1080..1180)
        assertEquals(output, output.decodeSize(3840, 2160, output))
        assertEquals(null, output.decodeSize(32768, 2160, canvas))
    }

    @Test fun slowFirstSceneGetsAFullMinuteBeforeFallback() {
        var now = 0L
        var deadline = 0L
        val rotation = SaverRotation { deadline = now + it }
        assertEquals(60_000L, deadline)
        now = 45_000L
        rotation.update()
        assertEquals(0, rotation.position)
        assertEquals(105_000L, deadline)
        now = deadline
        rotation.update(stalled = true)
        assertEquals(1, rotation.position)
        assertEquals(165_000L, deadline)
    }

    @Test fun rejectEmbeddedBarsButKeepDarkSkies() {
        for (edge in 0..3) {
            assertTrue(hasBlackBorder(320, 180) { x, y ->
                val distance = when (edge) {
                    0 -> x
                    1 -> 319 - x
                    2 -> y
                    else -> 179 - y
                }
                if (distance < 20) 0 else 0x5588bb
            })
        }
        assertFalse(hasBlackBorder(320, 180) { x, y ->
            if ((x - 160) * (x - 160) + (y - 90) * (y - 90) < 6400) 0xffffff else 0
        })
    }

    @Test fun requireBothSourceDimensionsAtOutputResolution() {
        val tv = TvOutput(3840, 2160)
        assertTrue(tv.accepts(3840, 2160))
        assertTrue(tv.accepts(5500, 4000))
        assertFalse(tv.accepts(3839, 5000))
        assertFalse(tv.accepts(4096, 2159))
        assertFalse(tv.accepts(1920, 1080))
    }

    @Test fun coverEveryEdgeWithoutEnlarging() {
        for ((w, h) in listOf(1920 to 1080, 1920 to 1280, 3840 to 2160, 2000 to 3200, 3600 to 1100)) {
            for (move in OrbitMove.entries) for (step in 0..100) {
                val p = framing(move, w, h, 1920, 1080, step / 100f, 1f, -1f)
                assertTrue(p.scale > 0f && p.scale <= 1f)
                assertTrue(p.x <= 0f && p.x + w * p.scale >= 1919.999f)
                assertTrue(p.y <= 0f && p.y + h * p.scale >= 1079.999f)
                if (move == OrbitMove.NATIVE) assertEquals(1f, p.scale)
                if (move == OrbitMove.COVER) assertEquals(maxOf(1920f / w, 1080f / h), p.scale)
            }
        }
    }

    @Test fun pansMoveInOppositeDirectionsWithRoomToCrop() {
        fun delta(move: OrbitMove) = framing(move, 2560, 1440, 1920, 1080, 1f).x -
            framing(move, 2560, 1440, 1920, 1080, 0f).x
        assertTrue(delta(OrbitMove.LEFT) < 0)
        assertTrue(delta(OrbitMove.RIGHT) > 0)
    }

    @Test fun detailMovesTowardTheLight() {
        fun target(x: Float) = framing(OrbitMove.DETAIL, 2560, 1440, 1920, 1080, 1f, x, 0f)
        assertTrue(target(1f).x < target(-1f).x)
    }

    @Test fun onlyActiveVideoKeepsThePicture() {
        assertTrue(IdleMedia("Film", false, false).blocksSaver)
        assertFalse(IdleMedia("Film", false, true).blocksSaver)
        assertFalse(IdleMedia("Track", true, false).blocksSaver)
        assertFalse(IdleMedia("Track", true, true).blocksSaver)
    }
}

// screen: docs/screens/tv-screensaver.screen.md#data
class DuskTest {
    @Test fun independentDrawsAllowBothRepeatsAndEveryPresetWithinBounds() {
        val random = kotlin.random.Random(132)
        val draws = List(10_000) { drawDusk(random) }
        assertTrue(draws.zipWithNext().any { (a, b) -> a == null && b == null })
        assertTrue(draws.zipWithNext().any { (a, b) -> a != null && b != null && a.seed != b.seed })
        val scenes = draws.filterNotNull()
        assertEquals(DuskStyle.entries.toSet(), scenes.map { it.style }.toSet())
        for (scene in scenes) with(scene) {
            assertTrue(grain in 12..19 && grainSize in 1..8)
            assertTrue(contrast in 25..70 && warmth in 30..85 && saturation in 35..80)
            assertTrue(exposure in 30..(if (style == DuskStyle.DUNES) 40 else 60))
            assertTrue(vignette in 10..55 && black in 40..70)
            assertTrue(speed in if (style == DuskStyle.FACETS) 35..60 else 10..20)
            val frame = inputs()
            advance(frame, 0f)
            val initial = frame.copyOf()
            advance(frame, 1f)
            assertEquals(1f, frame[34])
            assertEquals(initial[0], frame[0])
            for (i in 1..2) assertTrue(kotlin.math.abs(frame[i] - initial[i]) <= .0013f)
            advance(frame, 30f)
            for (i in 1..2) assertTrue(frame[i] != initial[i])
            advance(frame, 0f)
            assertTrue(initial.contentEquals(frame))
        }
    }

    @Test fun twoToFiveRandomAccentsStayFixedWhenTheViewerChanges() {
        val counts = mutableSetOf<Int>()
        val palettes = mutableSetOf<List<Float>>()
        for (seed in 0..255) {
            val colors = duskPalette(0xff31ab92.toInt(), seed)
            val other = duskPalette(0xff0055ff.toInt(), seed)
            assertEquals(listOf(49 / 255f, 171 / 255f, 146 / 255f), colors.take(3))
            assertEquals(colors.drop(3), other.drop(3))
            assertTrue(colors.all { it in 0f..1f })
            counts.add(colors.size / 3 - 1)
            palettes.add(colors.drop(3))
        }
        assertEquals(setOf(2, 3, 4, 5), counts)
        assertEquals(256, palettes.size)
    }
}
