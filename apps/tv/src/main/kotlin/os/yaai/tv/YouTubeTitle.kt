package os.yaai.tv

import org.json.JSONObject

// screen: docs/screens/youtube-home.screen.md#behaviours
internal fun JSONObject.recordingTitle(dearrow: Boolean): String {
    val title = getString("title")
    return if (dearrow && !optBoolean("live")) youtubeTitle(title) else title
}

// screen: docs/screens/youtube-home.screen.md#behaviours
// Keep ordinary digits and punctuation, including # and *, outside emoji sequences.
private val decoration = Regex(
    """[0-9#*]\uFE0F?\u20E3|[\x{1F000}-\x{1FAFF}\x{E0020}-\x{E007F}\u231A\u231B\u23E9-\u23F3\u23F8-\u23FA\u25FD\u25FE\u2600-\u27BF\u2B1B\u2B1C\u2B50\u2B55\uFE0F\u200D]"""
)
private val titleSpaces = Regex("""\s+""")
private val titleWord = Regex("""[\p{L}\p{N}][\p{L}\p{M}\p{N}]*(?:['’\-][\p{L}\p{N}]+)*""")
private val initialisms = setOf("AI", "API", "CPU", "GPU", "HD", "HDR", "PC", "PS", "RPG", "TV", "UK", "US",
    "USB", "VR", "SSD", "RAM", "DVD", "GTA", "RTX", "FPS", "OLED", "DIY", "NASA", "NVIDIA", "AMD", "DJ")

/** Apply sentence case to display text only. A submitted > protects its next word. */
internal fun youtubeTitle(raw: String, submitted: Boolean = false): String {
    val clean = raw.replace(decoration, " ").replace(titleSpaces, " ").trim()
    if (clean.isEmpty()) return raw
    val words = titleWord.findAll(clean).toList()
    // Shouted words, numbers and acronyms aren't evidence of title case.
    val prose = words.filter { it.value.all(Char::isLetter) && it.value.any(Char::isLowerCase) }
    val titled = prose.count { it.value.first().isUpperCase() } * 2 > prose.size
    var previous = 0
    val result = buildString {
        for (match in words) {
            val gap = clean.substring(previous, match.range.first)
            val word = match.value
            val protected = submitted && gap.trimEnd().endsWith('>')
            append(if (submitted) gap.replace(">", "") else gap)
            val sentence = previous == 0 || gap.any { it in ".?!" }
            val mixed = word.any(Char::isLowerCase) && word.drop(1).any(Char::isUpperCase)
            val display = when {
                protected || mixed || word in initialisms || word.any(Char::isDigit) -> word
                word.length == 1 && word != "A" && word.first().isUpperCase() -> word
                word.startsWith("I'") || word.startsWith("I’") -> "I" + word.drop(1).lowercase()
                sentence -> word.lowercase().replaceFirstChar { it.titlecase() }
                word.endsWith("'s") || word.endsWith("’s") -> word
                !titled && word.any(Char::isLowerCase) -> word
                else -> word.lowercase()
            }
            append(display)
            previous = match.range.last + 1
        }
        val tail = clean.substring(previous)
        append(if (submitted) tail.replace(">", "") else tail)
    }
    return result.trim().ifEmpty { raw }
}
