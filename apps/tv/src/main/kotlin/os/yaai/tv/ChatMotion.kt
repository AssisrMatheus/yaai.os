package os.yaai.tv

import android.graphics.ImageDecoder
import android.graphics.drawable.AnimatedImageDrawable
import android.graphics.drawable.BitmapDrawable
import android.graphics.drawable.Drawable
import android.os.Handler
import android.os.Looper
import android.text.Spanned
import android.text.style.ImageSpan
import android.view.View
import android.widget.TextView
import java.io.IOException
import java.nio.ByteBuffer

// spec: docs/specs/twitch-chat.spec.md#emotes
internal class ChatImage(val drawable: Drawable, val bytes: Int)

internal fun decodeChatMotion(data: ByteArray): ChatImage? {
    val image = try {
        ImageDecoder.decodeDrawable(ImageDecoder.createSource(ByteBuffer.wrap(data))) { decoder, info, _ ->
            val size = maxOf(info.size.width, info.size.height)
            if (size !in 1..512) throw IOException("Invalid emote dimensions")
            decoder.allocator = ImageDecoder.ALLOCATOR_SOFTWARE
            decoder.setTargetSampleSize((size + 127) / 128)
        }
    } catch (_: IOException) {
        return null
    } catch (_: IllegalArgumentException) {
        return null
    }
    return when (image) {
        is AnimatedImageDrawable -> ChatImage(image, data.size + 16 * image.intrinsicWidth * image.intrinsicHeight)
        is BitmapDrawable -> ChatImage(image, image.bitmap.allocationByteCount)
        else -> null
    }
}

/** A repeated code shares one animation. Frame changes only repaint its attached rows. */
internal class ChatMotion : Drawable.Callback, View.OnAttachStateChangeListener {
    private val main = Handler(Looper.getMainLooper())
    private val rows = mutableMapOf<AnimatedImageDrawable, MutableSet<TextView>>()
    private var closed = false

    fun bind(label: TextView) {
        label.removeOnAttachStateChangeListener(this)
        val text = label.text as? Spanned
        val icons = text?.getSpans(0, text.length, ImageSpan::class.java)
            ?.mapNotNull { it.drawable as? AnimatedImageDrawable }.orEmpty()
        if (icons.isNotEmpty()) label.addOnAttachStateChangeListener(this)
        if (label.isAttachedToWindow) update(label, icons)
    }

    override fun onViewAttachedToWindow(view: View) {
        if (!closed) bind(view as TextView)
    }

    override fun onViewDetachedFromWindow(view: View) = update(view as TextView, emptyList())

    private fun update(label: TextView, icons: List<AnimatedImageDrawable>) {
        val iterator = rows.iterator()
        while (iterator.hasNext()) {
            val (image, labels) = iterator.next()
            if (image !in icons && labels.remove(label) && labels.isEmpty()) {
                stop(image)
                iterator.remove()
            }
        }
        for (image in icons) {
            rows.getOrPut(image) {
                image.callback = this
                image.repeatCount = AnimatedImageDrawable.REPEAT_INFINITE
                image.start()
                mutableSetOf()
            }.add(label)
        }
    }

    override fun invalidateDrawable(who: Drawable) {
        rows[who]?.forEach { it.postInvalidateOnAnimation() }
    }

    override fun scheduleDrawable(who: Drawable, what: Runnable, time: Long) {
        main.postAtTime(what, who, time)
    }

    override fun unscheduleDrawable(who: Drawable, what: Runnable) {
        main.removeCallbacks(what, who)
    }

    private fun stop(image: AnimatedImageDrawable) {
        image.stop()
        image.callback = null
        main.removeCallbacksAndMessages(image)
    }

    fun close() {
        closed = true
        rows.keys.forEach(::stop)
        rows.clear()
    }
}
