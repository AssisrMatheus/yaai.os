package os.yaai.tv

import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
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

    @Test fun absentPolicyAndAssetPermitRuntimeDiscoveryWhileMalformedPolicyRejects() {
        val absent = YouTubeRegistration.resolve(
            policyPresent = false,
            policyId = null,
            policySecret = null,
            assetPresent = false,
            assetId = null,
            assetSecret = null
        )
        assertEquals(YouTubeRegistration.State.Absent, absent)
        assertTrue(absent.allowsDiscovery())
        assertEquals("", absent.settingsClientId())
        assertArrayEquals(byteArrayOf(), absent.workerBytes())

        val rejectedPolicy = YouTubeRegistration.resolve(
            policyPresent = true,
            policyId = "policy.test",
            policySecret = "",
            assetPresent = true,
            assetId = "asset.test",
            assetSecret = "asset-secret"
        )
        assertEquals(YouTubeRegistration.State.Rejected, rejectedPolicy)
        assertFalse(rejectedPolicy.allowsDiscovery())
        assertEquals("", rejectedPolicy.settingsClientId())
        assertArrayEquals("{}".toByteArray(), rejectedPolicy.workerBytes())

        val configuredPolicy = YouTubeRegistration.resolve(
            policyPresent = true,
            policyId = "policy.test",
            policySecret = "policy-secret",
            assetPresent = true,
            assetId = "asset.test",
            assetSecret = "asset-secret"
        )
        assertTrue(configuredPolicy is YouTubeRegistration.State.Configured)
        assertFalse(configuredPolicy.allowsDiscovery())
        assertEquals("policy.test", configuredPolicy.settingsClientId())

        val configuredAsset = YouTubeRegistration.resolve(
            policyPresent = false,
            policyId = null,
            policySecret = null,
            assetPresent = true,
            assetId = "asset.test",
            assetSecret = "asset-secret"
        )
        assertTrue(configuredAsset is YouTubeRegistration.State.Configured)
        assertFalse(configuredAsset.allowsDiscovery())
        assertEquals("asset.test", configuredAsset.settingsClientId())

        val malformedAsset = YouTubeRegistration.resolve(
            policyPresent = false,
            policyId = null,
            policySecret = null,
            assetPresent = true,
            assetId = "asset.test",
            assetSecret = null
        )
        assertEquals(YouTubeRegistration.State.Rejected, malformedAsset)
        assertFalse(malformedAsset.allowsDiscovery())
    }
}
