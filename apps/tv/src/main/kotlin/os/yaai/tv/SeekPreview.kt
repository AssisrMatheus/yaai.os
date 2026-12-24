package os.yaai.tv

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.text.format.DateUtils
import android.view.View
import android.widget.ImageView
import android.widget.SeekBar
import android.widget.TextView
import androidx.media3.common.util.UnstableApi
import java.nio.ByteBuffer
import java.util.concurrent.Executor

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
// spec: docs/specs/android-video.spec.md#seek-previews
@UnstableApi
internal class SeekPreview(
    private val layer: View,
    private val player: () -> VideoSurface?,
    private val worker: Executor,
    private val lookup: ((Long, Int) -> ByteArray)?,
    private val video: Boolean,
    private val change: (Boolean, Boolean) -> Unit
) : SeekBar.OnSeekBarChangeListener {
    private val bar = layer.findViewById<SeekBar>(R.id.timeline)
    private val bubble = layer.findViewById<View>(R.id.seekPreview)
    private val image = layer.findViewById<ImageView>(R.id.seekImage)
    private val label = layer.findViewById<TextView>(R.id.seekTime)
    private val strip = layer.findViewById<View>(R.id.strip)
    private val minus = android.icu.text.DecimalFormatSymbols.getInstance(layer.resources.configuration.locales[0]).minusSignString
    private var active = false
    private var target = 0L
    private var adjusted = false
    val following get() = active && !adjusted
    private val follow = object : Runnable {
        override fun run() {
            if (!active || adjusted) return
            player()?.let {
                target = it.positionMs.coerceIn(0L, bar.max.toLong())
                bar.progress = target.toInt()
            }
            layer.postDelayed(this, 100)
        }
    }
    @Volatile private var generation = 0L
    private var sheet: Bitmap? = null
    private var sheetId = -1
    private var scheduled = false
    private val expire = Runnable {
        if (active && image.tag != target) {
            image.visibility = View.GONE
            image.setImageDrawable(null)
            place()
        }
    }
    private val fetch = Runnable {
        scheduled = false
        generation++
        val position = target
        val ticket = generation
        val valid = { ticket == generation }
        val owner = player() ?: return@Runnable
        val publish = { frame: Bitmap ->
            image.tag = position
            display(frame)
        }
        if (lookup == null) owner.preview(position, valid, publish)
        else worker.execute {
            if (!valid()) return@execute
            val bytes = lookup.invoke(position, sheetId)
            if (!valid()) return@execute
            val frame = cell(bytes)
            if (!valid()) return@execute
            layer.post {
                if (valid() && owner === player()) {
                    if (frame == null) owner.preview(position, valid, publish) else publish(frame)
                }
            }
        }
    }

    init { bar.setOnSeekBarChangeListener(this) }

    fun begin(position: Long) {
        if (bar.max <= 0 || !bar.isEnabled) return
        active = true
        adjusted = false
        change(true, false)
        target = position
        layer.removeCallbacks(follow)
        follow.run()
    }

    fun move(key: Int, command: (Int, Long, Long, Boolean) -> Long) {
        if (active) show(command(key, target, bar.max.toLong(), false))
    }

    private fun show(position: Long) {
        adjusted = true
        target = position.coerceIn(0, bar.max.toLong())
        bar.progress = target.toInt()
        val remaining = (bar.max - target) / 1000
        val live = player()?.live == true
        label.text = when {
            live && remaining == 0L -> layer.resources.getString(R.string.live)
            live -> layer.resources.getString(R.string.live_offset, DateUtils.formatElapsedTime(remaining))
            else -> layer.resources.getString(R.string.time_pair, DateUtils.formatElapsedTime(target / 1000),
                minus + DateUtils.formatElapsedTime(remaining))
        }
        bar.stateDescription = label.text
        place()
        if (live) return
        // Sample continuous drags at a bounded rate. Debouncing every move starves held keys.
        if (video) {
            layer.removeCallbacks(expire)
            layer.postDelayed(expire, 400)
        }
        if (video && !scheduled) {
            scheduled = true
            layer.postDelayed(fetch, 85)
        }
    }

    private fun place() {
        bubble.measure(View.MeasureSpec.UNSPECIFIED, View.MeasureSpec.UNSPECIFIED)
        val range = bar.width - bar.paddingLeft - bar.paddingRight
        val x = bar.x + bar.paddingLeft + range * (target.toFloat() / bar.max)
        val right = bar.x + (bar.width - bubble.measuredWidth).coerceAtLeast(0)
        bubble.x = (x - bubble.measuredWidth / 2f).coerceIn(bar.x, right)
        bubble.y = (strip.y + bar.y - bubble.measuredHeight).coerceAtLeast(0f)
        bubble.visibility = View.VISIBLE
    }

    private fun display(frame: Bitmap) {
        image.setImageBitmap(frame)
        image.visibility = View.VISIBLE
        place()
    }

    // Only the serial resolver touches this one-sheet cache.
    private fun cell(bytes: ByteArray): Bitmap? {
        if (bytes.size < 16) return null
        val input = ByteBuffer.wrap(bytes)
        val id = input.int
        val cell = input.int
        val cols = input.int
        val rows = input.int
        if (id < 0 || cols !in 1..100 || rows !in 1..100 || cell !in 0 until cols * rows) return null
        if (id != sheetId) {
            val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
            BitmapFactory.decodeByteArray(bytes, 16, bytes.size - 16, bounds)
            if (bounds.outWidth <= 0 || bounds.outHeight <= 0 || bounds.outWidth.toLong() * bounds.outHeight > 4194304) return null
            sheet = null
            sheetId = -1
            sheet = BitmapFactory.decodeByteArray(bytes, 16, bytes.size - 16) ?: return null
            sheetId = id
        }
        val bitmap = sheet ?: return null
        val width = bitmap.width / cols
        val height = bitmap.height / rows
        if (width <= 0 || height <= 0) return null
        return Bitmap.createBitmap(bitmap, cell % cols * width, cell / cols * height, width, height)
    }

    fun finish(commit: Boolean, silent: Boolean = false) {
        if (!active) return
        active = false
        bar.stateDescription = null
        generation++
        layer.removeCallbacks(expire)
        layer.removeCallbacks(follow)
        layer.removeCallbacks(fetch)
        scheduled = false
        bubble.visibility = View.INVISIBLE
        image.visibility = View.GONE
        image.setImageDrawable(null)
        if (commit && adjusted) player()?.seekTo(target)
        change(false, silent)
    }

    fun close() {
        generation++
        if (lookup != null) worker.execute { sheet = null }
        layer.removeCallbacks(expire)
        layer.removeCallbacks(follow)
        layer.removeCallbacks(fetch)
        bar.setOnSeekBarChangeListener(null)
        image.setImageDrawable(null)
    }

    override fun onStartTrackingTouch(bar: SeekBar) = begin(bar.progress.toLong())
    override fun onStopTrackingTouch(bar: SeekBar) = finish(true)
    override fun onProgressChanged(bar: SeekBar, progress: Int, user: Boolean) {
        if (!user || !bar.isEnabled) return
        if (active) show(progress.toLong())
        else player()?.seekTo(progress.toLong()) // Accessibility adjustments have no touch start or stop.
    }
}
