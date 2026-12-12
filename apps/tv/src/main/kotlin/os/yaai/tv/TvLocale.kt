package os.yaai.tv

import android.content.Context
import android.content.res.Configuration
import java.util.Locale

// spec: docs/architecture/platforms.md#tv-home-surface
internal fun interfaceLocale(requested: Locale, supported: List<Locale>): Locale =
    supported.firstOrNull { it.language == requested.language && it.country == requested.country }
        ?: supported.firstOrNull { it.language == requested.language }
        ?: supported.first()

internal fun tvConfiguration(base: Context, requested: Locale): Configuration {
    val supported = base.resources.getStringArray(R.array.supported_languages).map(Locale::forLanguageTag)
    return Configuration().apply { setLocale(interfaceLocale(requested, supported)) }
}

internal fun tvContext(base: Context): Context =
    base.createConfigurationContext(tvConfiguration(base, base.resources.configuration.locales[0]))
