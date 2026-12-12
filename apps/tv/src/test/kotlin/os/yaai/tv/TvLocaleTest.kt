package os.yaai.tv

import java.util.Locale
import org.junit.Assert.assertEquals
import org.junit.Test

// spec: docs/architecture/platforms.md#tv-home-surface
class TvLocaleTest {
    @Test fun matchesRegionThenLanguageThenCatalogueDefault() {
        val supported = listOf(Locale.ENGLISH, Locale.CANADA_FRENCH, Locale.FRANCE)
        assertEquals(Locale.FRANCE, interfaceLocale(Locale.FRANCE, supported))
        assertEquals(Locale.CANADA_FRENCH, interfaceLocale(Locale.FRENCH, supported))
        assertEquals(Locale.ENGLISH, interfaceLocale(Locale.JAPAN, supported))
    }
}
