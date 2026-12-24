package os.yaai.tv

import android.content.Context
import android.graphics.Canvas
import android.graphics.Typeface
import android.text.SpannableString
import android.text.Spanned
import android.text.style.TypefaceSpan
import android.text.StaticLayout
import android.text.TextPaint
import android.text.TextUtils
import android.util.AttributeSet
import android.widget.Button
import org.json.JSONObject

// screen: docs/screens/youtube-home.screen.md#behaviours
internal data class RecordingLabels(val channel: String?, val age: String?, val views: String?) {
    val incomplete get() = channel.isNullOrBlank() || age.isNullOrBlank()
    fun fill(other: RecordingLabels) = RecordingLabels(
        channel ?: other.channel, age ?: other.age, views ?: other.views
    )

    private fun join(separator: String, vararg labels: String?) =
        labels.filterNotNull().filter(String::isNotBlank).joinToString(separator)

    fun credit(separator: String) = join(separator, channel, age)
    fun byline(separator: String, duration: String?) = join(separator, duration, age)
    fun playback(separator: String) = join(separator, channel, age, views)
}

internal fun JSONObject.recordingLabels() = RecordingLabels(
    opt("channel") as? String, opt("published") as? String, opt("views") as? String
)

// screen: docs/screens/youtube-home.screen.md#behaviours
// Keep the Button's actual text as the title for playback, queueing and community replacements.
internal class YouTubeCard(context: Context, attrs: AttributeSet) : Button(context, attrs) {
    // Every card uses the same Control font axes. Deriving the credit weight from each
    // inflated variation separately retains a native font collection per card.
    private companion object {
        var controlFace: Typeface? = null
        var creditFace: Typeface? = null
    }

    init {
        typeface = controlFace ?: typeface.also { controlFace = it }
    }

    var labels: RecordingLabels? = null
        set(value) {
            field = value
            credit = null
            requestLayout()
            invalidate()
        }
    var requestedCredit = false
    private var credit: StaticLayout? = null
    private val separator = context.getString(R.string.metadata_separator)
    val creditHeight get() = if (labels == null) 0 else kotlin.math.ceil(textSize * 1.35f).toInt()

    fun describe(title: CharSequence, clock: String?) {
        contentDescription = listOfNotNull(title, labels?.credit(separator), clock)
            .filter(CharSequence::isNotBlank).joinToString(separator)
    }

    override fun getCompoundPaddingBottom() = super.getCompoundPaddingBottom() + creditHeight

    override fun onLayout(changed: Boolean, left: Int, top: Int, right: Int, bottom: Int) {
        super.onLayout(changed, left, top, right, bottom)
        val recording = labels ?: return
        val space = width - paddingLeft - paddingRight
        if (space <= 0 || !changed && credit != null) return
        val ink = TextPaint(paint).apply { textSize = this@YouTubeCard.textSize * 0.88f }
        val age = recording.age.orEmpty()
        val name = recording.channel.orEmpty()
        val suffix = if (name.isBlank() || age.isBlank()) age else separator + age
        val available = (space - ink.measureText(suffix)).coerceAtLeast(0f)
        val emphasis = creditFace ?: Typeface.create(ink.typeface, 650, false).also { creditFace = it }
        val channelInk = TextPaint(ink).apply { typeface = emphasis }
        val channel = TextUtils.ellipsize(name, channelInk, available, TextUtils.TruncateAt.END)
        val label = SpannableString(if (channel.isBlank()) age else channel.toString() + suffix)
        if (channel.isNotBlank()) label.setSpan(TypefaceSpan(emphasis), 0, channel.length, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        credit = StaticLayout.Builder.obtain(label, 0, label.length, ink, space)
            .setMaxLines(1).setEllipsize(TextUtils.TruncateAt.END).setIncludePad(false).build()
    }

    override fun onDraw(canvas: Canvas) {
        super.onDraw(canvas)
        val line = credit ?: return
        line.paint.color = if (currentTextColor == context.getColor(R.color.foreground))
            context.getColor(R.color.credit) else currentTextColor
        val saved = canvas.save()
        canvas.translate(paddingLeft.toFloat(), (height - paddingBottom - line.height).toFloat())
        line.draw(canvas)
        canvas.restoreToCount(saved)
    }
}
