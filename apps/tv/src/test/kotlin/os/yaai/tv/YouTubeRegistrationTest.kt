package os.yaai.tv

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Test

// spec: docs/specs/youtube-source.spec.md#device-authorization
class YouTubeRegistrationTest {
    @Test fun completeRegistrationOnlyExposesTheIdToSettings() {
        val client = requireNotNull(YouTubeRegistration.from("device.test", "private-value"))
        assertEquals("device.test", client.clientId)
        assertFalse(client.toString().contains("private-value"))
    }

    @Test fun missingMalformedOrOversizedFieldsCannotStartAnAccount() {
        for (invalid in listOf(null, true, 3, "", " ", "a b", "p\n", "x".repeat(4097))) {
            assertNull(YouTubeRegistration.from(invalid, "private-value"))
            assertNull(YouTubeRegistration.from("device.test", invalid))
        }
    }
}
