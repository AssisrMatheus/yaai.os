package os.yaai.tv

import android.graphics.Typeface
import android.util.TypedValue
import androidx.media3.ui.CaptionStyleCompat
import androidx.media3.ui.SubtitleView

// screen: docs/screens/tv-settings.screen.md#subtitles
// screen: docs/screens/tv-subtitle-controls.screen.md
// INV-PLAYBACK-001: styles only text cues drawn by the native subtitle view.
internal enum class CaptionStyle(val key: String, val label: Int) {
    CLEAR("clear", R.string.subtitle_style_clear),
    OUTLINE("outline", R.string.subtitle_style_outline),
    SHADED("shaded", R.string.subtitle_style_shaded)
}

internal enum class CaptionInk(val key: String, val label: Int, val color: Int) {
    WHITE("white", R.string.subtitle_color_white, R.color.caption_white),
    YELLOW("yellow", R.string.subtitle_color_yellow, R.color.caption_yellow)
}

/** [lift] is the share of the subtitle area kept free below the last line. */
internal enum class CaptionPlacement(val key: String, val label: Int, val lift: Float) {
    LOW("low", R.string.subtitle_position_low, 0.05f),
    RAISED("raised", R.string.subtitle_position_raised, 0.17f)
}

internal val CAPTION_SIZES = listOf(80, 100, 120)

/** The viewer's subtitle appearance. Unknown or missing values read as the default look. */
internal data class SubtitleLook(
    val style: CaptionStyle = CaptionStyle.CLEAR,
    val ink: CaptionInk = CaptionInk.WHITE,
    val placement: CaptionPlacement = CaptionPlacement.LOW,
    val size: Int = 100
) {
    fun stored(): Map<String, Any> = mapOf(
        STYLE to style.key, COLOR to ink.key, POSITION to placement.key, SIZE to size
    )

    companion object {
        const val STYLE = "subtitle_style"
        const val COLOR = "subtitle_color"
        const val POSITION = "subtitle_position"
        const val SIZE = "subtitle_scale"

        fun read(value: (String) -> Any?): SubtitleLook = SubtitleLook(
            CaptionStyle.entries.firstOrNull { it.key == value(STYLE) } ?: CaptionStyle.CLEAR,
            CaptionInk.entries.firstOrNull { it.key == value(COLOR) } ?: CaptionInk.WHITE,
            CaptionPlacement.entries.firstOrNull { it.key == value(POSITION) } ?: CaptionPlacement.LOW,
            (value(SIZE) as? Number)?.toInt()?.takeIf { it in CAPTION_SIZES } ?: 100
        )

        fun from(prefs: org.json.JSONObject?): SubtitleLook = read { key -> prefs?.opt(key) }
    }
}

/** One Settings preference beyond the existing switch, language and size rows. */
internal class SubtitleChoice(val key: String, val title: Int, val values: List<String>, val labels: List<Int>)

internal val SUBTITLE_CHOICES = listOf(
    SubtitleChoice(SubtitleLook.STYLE, R.string.subtitle_style,
        CaptionStyle.entries.map { it.key }, CaptionStyle.entries.map { it.label }),
    SubtitleChoice(SubtitleLook.COLOR, R.string.subtitle_color,
        CaptionInk.entries.map { it.key }, CaptionInk.entries.map { it.label }),
    SubtitleChoice(SubtitleLook.POSITION, R.string.subtitle_position,
        CaptionPlacement.entries.map { it.key }, CaptionPlacement.entries.map { it.label })
)

/** The look previewed while focus rests on [values] index i of the preference [key]. */
internal fun lookPreview(saved: SubtitleLook, key: String, values: List<Any>): (Int) -> SubtitleLook = { index ->
    val value = values.getOrNull(index)
    SubtitleLook.read { name -> if (name == key) value else saved.stored()[name] }
}

/** Text height in pixels: the native default share of the usable height, scaled by the viewer size. */
@androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
internal fun captionTextSize(height: Int, margin: Int, size: Int): Float =
    ((height - 2 * margin).coerceAtLeast(0) * SubtitleView.DEFAULT_TEXT_SIZE_FRACTION * size / 100f)

/** Apply the whole look to a subtitle view of [height] pixels, playback and preview alike. */
@androidx.annotation.OptIn(androidx.media3.common.util.UnstableApi::class)
internal fun SubtitleView.wear(look: SubtitleLook, height: Int, margin: Int) {
    val context = context
    val ink = context.getColor(look.ink.color)
    val dark = context.getColor(R.color.caption_edge)
    val clear = android.graphics.Color.TRANSPARENT
    // A medium weight survives the drop shadow at couch distance without the heaviness of bold.
    val face = Typeface.create("sans-serif-medium", Typeface.NORMAL)
    val style = when (look.style) {
        CaptionStyle.CLEAR -> CaptionStyleCompat(ink, clear, clear, CaptionStyleCompat.EDGE_TYPE_DROP_SHADOW,
            context.getColor(R.color.caption_shadow), face)
        CaptionStyle.OUTLINE -> CaptionStyleCompat(ink, clear, clear, CaptionStyleCompat.EDGE_TYPE_OUTLINE,
            dark, face)
        CaptionStyle.SHADED -> CaptionStyleCompat(ink, context.getColor(R.color.caption_shade), clear,
            CaptionStyleCompat.EDGE_TYPE_NONE, dark, face)
    }
    setStyle(style)
    setBottomPaddingFraction(look.placement.lift)
    val size = captionTextSize(height, margin, look.size)
    if (size > 0) setFixedTextSize(TypedValue.COMPLEX_UNIT_PX, size)
}
