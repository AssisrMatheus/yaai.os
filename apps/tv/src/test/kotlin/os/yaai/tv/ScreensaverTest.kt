package os.yaai.tv

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

// screen: docs/screens/tv-screensaver.screen.md#behaviours
class ScreensaverTest {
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
