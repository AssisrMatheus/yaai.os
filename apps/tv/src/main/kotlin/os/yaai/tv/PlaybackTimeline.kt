package os.yaai.tv

import android.content.Context
import android.graphics.Canvas
import android.graphics.Paint
import android.util.AttributeSet
import android.widget.SeekBar

// screen: docs/screens/youtube-playback-controls.screen.md#android-tv
// Keep SeekBar's range, accessibility actions and pointer mapping. Only paint its track.
internal class PlaybackTimeline(context: Context, attrs: AttributeSet) : SeekBar(context, attrs) {
    private val rail = context.getColor(R.color.transport_rail)
    private val buffer = context.getColor(R.color.transport_buffer)
    private val played = context.viewerPrimary()
    private val paper = context.getColor(R.color.foreground)
    private val ink = context.getColor(R.color.on_selected)
    private val track = resources.getDimension(R.dimen.transport_track)
    private val activeTrack = resources.getDimension(R.dimen.transport_seek_track)
    private val mark = resources.getDimension(R.dimen.transport_mark)
    private val handle = resources.getDimension(R.dimen.transport_handle)
    private val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply { strokeCap = Paint.Cap.ROUND }

    private val sponsor = context.getColor(R.color.transport_sponsor)
    var bands: List<SponsorBand> = emptyList()
        set(value) {
            field = value
            invalidate()
        }

    override fun onDraw(canvas: Canvas) {
        val start = paddingLeft.toFloat()
        val end = (width - paddingRight).toFloat()
        val middle = height / 2f
        paint.strokeWidth = if (isActivated) activeTrack else track
        paint.color = rail
        canvas.drawLine(start, middle, end, middle, paint)
        if (!isEnabled || max <= 0) return
        val unit = (end - start) / max
        val x = start + progress * unit
        if (secondaryProgress > progress) {
            paint.color = buffer
            val frontier = start + secondaryProgress * unit
            canvas.drawLine(start, middle, frontier, middle, paint)
            if (secondaryProgress < max) {
                paint.strokeWidth = track / 2
                canvas.drawLine(frontier, middle - track, frontier, middle + track, paint)
                paint.strokeWidth = if (isActivated) activeTrack else track
            }
        }
        paint.color = played
        canvas.drawLine(start, middle, x, middle, paint)
        if (bands.isNotEmpty()) {
            val half = paint.strokeWidth / 2
            val edge = resources.displayMetrics.density
            for (i in bands.indices) {
                val band = bands[i]
                if (!band.appliesTo(max)) continue
                val left = start + band.startMs.toFloat() * unit
                val right = minOf(end, start + band.endMs.toFloat() * unit)
                paint.color = ink
                canvas.drawRect(left - edge, middle - half, right + edge, middle + half, paint)
                paint.color = sponsor
                canvas.drawRect(left, middle - half, right, middle + half, paint)
            }
        }
        if (isActivated) {
            paint.color = ink
            canvas.drawCircle(x, middle, handle, paint)
        }
        paint.color = paper
        canvas.drawCircle(x, middle, if (isActivated) handle - track / 2 else mark, paint)
    }
}
