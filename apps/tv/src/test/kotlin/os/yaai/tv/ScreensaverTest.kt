package os.yaai.tv

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

// screen: docs/screens/tv-screensaver.screen.md#behaviours
class ScreensaverTest {
    @Test fun requireBothSourceDimensionsAtOutputResolution() {
        val tv = TvOutput(3840, 2160)
        assertTrue(tv.accepts(3840, 2160))
        assertTrue(tv.accepts(5500, 4000))
        assertFalse(tv.accepts(3839, 5000))
        assertFalse(tv.accepts(4096, 2159))
        assertFalse(tv.accepts(1920, 1080))
    }

    @Test fun neverEnlargeOrLoseTheFrame() {
        for ((w, h) in listOf(640 to 480, 1920 to 1280, 3840 to 2160, 1080 to 1920)) {
            for (move in OrbitMove.entries) for (step in 0..100) {
                val p = framing(move, w, h, 1920, 1080, step / 100f)
                assertTrue(p.scale > 0f && p.scale <= 1f)
                assertTrue(p.x < 1920 && p.x + w * p.scale > 0)
                assertTrue(p.y < 1080 && p.y + h * p.scale > 0)
                if (move == OrbitMove.NATIVE) assertEquals(1f, p.scale)
                if (move == OrbitMove.FIT) {
                    assertTrue(p.x >= 0 && p.y >= 0)
                    assertEquals(minOf(1f, 1920f / w, 1080f / h), p.scale)
                }
            }
        }
    }

    @Test fun pansMoveInOppositeDirectionsAtScreenWidth() {
        fun delta(move: OrbitMove) = framing(move, 1920, 1280, 1920, 1080, 1f).x -
            framing(move, 1920, 1280, 1920, 1080, 0f).x
        assertTrue(delta(OrbitMove.LEFT) < 0)
        assertTrue(delta(OrbitMove.RIGHT) > 0)
    }

    @Test fun detailMovesTowardTheLight() {
        fun target(x: Float) = framing(OrbitMove.DETAIL, 1920, 1280, 1920, 1080, 1f, x, 0f)
        assertTrue(target(1f).x < target(-1f).x)
    }

    @Test fun onlyActiveVideoKeepsThePicture() {
        assertTrue(IdleMedia("Film", false, false).blocksSaver)
        assertFalse(IdleMedia("Film", false, true).blocksSaver)
        assertFalse(IdleMedia("Track", true, false).blocksSaver)
        assertFalse(IdleMedia("Track", true, true).blocksSaver)
    }
}
