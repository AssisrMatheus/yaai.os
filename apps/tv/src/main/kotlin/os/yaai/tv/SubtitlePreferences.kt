package os.yaai.tv

import java.util.Locale
import java.util.MissingResourceException

// spec: docs/specs/android-video.spec.md#styled-dialogue
// screen: docs/screens/tv-home.screen.md#preferences
internal data class SubtitleLanguage(val tag: String?, val automatic: Boolean = false)

/** Retain manual alternatives even when an automatic track has a closer region match. */
internal fun preferredSubtitle(tracks: List<SubtitleLanguage>, preference: String, device: Locale): Int? {
    val locales = listOfNotNull(preference.takeIf { it.isNotBlank() }?.let(Locale::forLanguageTag), device)
    for (locale in locales) {
        val language = locale.language
        if (language.isBlank() || language == "und") continue
        val iso3 = try { locale.isO3Language } catch (_: MissingResourceException) { language }
        val best = tracks.indices.mapNotNull { index ->
            val track = tracks[index]
            val tag = track.tag?.replace('_', '-')?.lowercase(Locale.ROOT) ?: return@mapNotNull null
            val code = tag.substringBefore('-')
            if (code != language && code != iso3) return@mapNotNull null
            val rank = (if (track.automatic) 2 else 0) + (if (tag.equals(locale.toLanguageTag(), true)) 0 else 1)
            index to rank
        }.minByOrNull { it.second }
        if (best != null) return best.first
    }
    return tracks.indices.firstOrNull { tracks[it].tag.isNullOrBlank() || tracks[it].tag.equals("und", true) }
}
