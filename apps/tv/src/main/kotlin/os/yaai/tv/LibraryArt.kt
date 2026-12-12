package os.yaai.tv

// screen: docs/screens/tv-home.screen.md#library
// Size the whole collection from the server's content types before artwork arrives.
internal enum class LibraryArt(private val extra: Int) {
    STILL(0), POSTER(2), SLEEVE(1), TRACK(0);

    fun columns(standard: Int) = if (this == TRACK) 1 else standard + extra

    fun height(width: Int) = when (this) {
        POSTER -> width * 3 / 2
        SLEEVE -> width
        STILL -> width * 9 / 16
        TRACK -> 0
    }

    companion object {
        fun collection(media: List<String>): LibraryArt = when {
            media.isEmpty() -> STILL
            media.all { it == "track" } -> TRACK
            media.all { it == "music" || it == "track" } -> SLEEVE
            media.any { it == "title" } -> POSTER
            else -> STILL
        }
    }
}
