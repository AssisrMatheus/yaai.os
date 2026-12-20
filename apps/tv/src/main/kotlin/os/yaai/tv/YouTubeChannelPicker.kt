package os.yaai.tv

import android.app.Activity
import android.app.Dialog
import android.graphics.Bitmap
import android.graphics.drawable.GradientDrawable
import android.text.TextUtils
import android.view.Gravity
import android.view.View
import android.view.ViewOutlineProvider
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.FrameLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import org.json.JSONObject

// screen: docs/screens/youtube-channel-picker.screen.md
internal class YouTubeChannelPicker(
    private val host: Activity,
    private val scale: Float,
    private val accent: Int,
    private val glass: Boolean,
    private val load: (String, (Bitmap) -> Unit) -> Unit,
    private val send: (Int, Int, String) -> Unit,
    private val finish: (Boolean) -> Unit
) {
    private fun dp(size: Int) = (size * host.resources.displayMetrics.density * scale).toInt()
    private val content = host.layoutInflater.inflate(R.layout.settings_page, null)
    private val sheet = Dialog(host, R.style.vision).apply { setOnCancelListener { finish(false) } }
    private val preview = content.findViewById<ImageView>(R.id.setting_art)
    private val caption = content.findViewById<TextView>(R.id.setting_viewer)
    private val rows = LinearLayout(host).apply { orientation = LinearLayout.VERTICAL }
    private val scroll = ScrollView(host).apply {
        addView(rows)
        isFocusable = false
    }

    private fun label(value: String, size: Int) = TextView(host).apply {
        typeface = resources.getFont(R.font.allo)
        includeFontPadding = false
        text = value
        textSize = size * scale
        setTextColor(host.getColor(R.color.foreground))
        maxLines = 1
        ellipsize = TextUtils.TruncateAt.END
    }

    fun open(): Dialog {
        VisionAccent(host, accent).tintCanvas(content)
        content.findViewById<OrbitBackdrop>(R.id.settings_backdrop).requestedMotion =
            host.findViewById<OrbitBackdrop>(R.id.orbit_backdrop).requestedMotion
        content.findViewById<TextView>(R.id.setting_heading).apply {
            setText(R.string.yt_choose_channel)
            textSize = 30f * scale
        }
        content.findViewById<View>(R.id.setting_brand).visibility = View.GONE
        preview.apply {
            outlineProvider = ViewOutlineProvider.BACKGROUND
            clipToOutline = true
            background = GradientDrawable().apply {
                shape = GradientDrawable.OVAL
                setColor(host.getColor(R.color.surface))
                setStroke(dp(1), host.getColor(R.color.glass_rim))
            }
            scaleType = ImageView.ScaleType.CENTER_CROP
        }
        caption.textSize = 22f * scale
        val list = content.findViewById<View>(R.id.setting_rows)
        val column = list.parent as LinearLayout
        column.removeView(list)
        val panel = FrameLayout(host).apply {
            setBackgroundResource(if (glass) R.drawable.sheet else R.drawable.sheet_solid)
            addView(scroll, -1, -2)
        }
        column.addView(panel, list.layoutParams)
        sheet.setContentView(content)
        sheet.show()
        requestList()
        return sheet
    }

    private fun preview(name: String, bitmap: Bitmap?) {
        caption.text = name
        if (bitmap == null) {
            preview.imageTintList = android.content.res.ColorStateList.valueOf(accent)
            preview.setImageResource(R.drawable.player_playlist)
        } else {
            preview.imageTintList = null
            preview.setImageBitmap(bitmap)
        }
    }

    private fun requestList() {
        preview(host.getString(R.string.youtube), null)
        pending(false)
        send(54, 0, "")
    }

    private fun pending(saving: Boolean) {
        sheet.setCancelable(!saving)
        rows.removeAllViews()
        rows.addView(label(host.getString(R.string.loading), 17).apply {
            setPadding(dp(14), dp(16), dp(14), dp(16))
            accessibilityLiveRegion = View.ACCESSIBILITY_LIVE_REGION_POLITE
        })
    }

    fun reply(kind: Int, result: JSONObject) {
        if (!sheet.isShowing) return
        if (kind == 55 && result.optBoolean("channelSaved")) {
            sheet.dismiss()
            finish(true)
            return
        }
        sheet.setCancelable(true)
        rows.removeAllViews()
        val list = result.optJSONArray("identities")
        val ticket = result.optInt("ticket")
        if (list == null || list.length() == 0 || ticket <= 0) {
            rows.addView(label(host.getString(R.string.yt_connection_failed), 16).apply {
                maxLines = 3
                setPadding(dp(14), dp(8), dp(14), dp(12))
            })
            val retry = label(host.getString(R.string.retry), 17).apply {
                setBackgroundResource(R.drawable.control)
                setTextColor(host.getColorStateList(R.color.label))
                setPadding(dp(14), dp(12), dp(14), dp(12))
                isFocusable = true
                setOnFocusChangeListener { view, focused -> view.isSelected = focused }
                setOnClickListener { requestList() }
            }
            rows.addView(retry)
            retry.requestFocusFromTouch()
            return
        }
        var current = 0
        for (index in 0 until list.length()) {
            val item = list.getJSONObject(index)
            if (item.optBoolean("selected")) current = index
            rows.addView(row(item) {
                pending(true)
                send(55, index, ticket.toString())
            })
        }
        val target = rows.getChildAt(current)
        target.post { if (target.isAttachedToWindow) target.requestFocusFromTouch() }
    }

    private fun row(item: JSONObject, pick: () -> Unit): View {
        val name = item.getString("name")
        val handle = (item.opt("handle") as? String)?.takeIf { it.isNotBlank() }
        val checked = item.optBoolean("selected")
        val row = LinearLayout(host).apply {
            gravity = Gravity.CENTER_VERTICAL
            setBackgroundResource(R.drawable.sheet_row)
            minimumHeight = dp(48)
            setPadding(dp(14), dp(5), dp(14), dp(5))
            isFocusable = true
            contentDescription = listOfNotNull(name, handle).joinToString(", ")
            importantForAccessibility = View.IMPORTANT_FOR_ACCESSIBILITY_YES
            accessibilityDelegate = object : View.AccessibilityDelegate() {
                override fun onInitializeAccessibilityNodeInfo(host: View, info: AccessibilityNodeInfo) {
                    super.onInitializeAccessibilityNodeInfo(host, info)
                    info.isCheckable = true
                    info.isChecked = checked
                    info.isSelected = checked
                }
            }
            setOnClickListener { pick() }
        }
        val face = FrameLayout(host).apply {
            background = GradientDrawable().apply {
                shape = GradientDrawable.OVAL
                setColor(accent)
            }
            outlineProvider = ViewOutlineProvider.BACKGROUND
            clipToOutline = true
            addView(label(channelInitial(name), 18).apply {
                gravity = Gravity.CENTER
                setTextColor(host.getColor(R.color.on_selected))
            }, -1, -1)
        }
        row.addView(face, dp(36), dp(36))
        var avatar: Bitmap? = null
        (item.opt("image") as? String)?.takeIf { it.isNotBlank() }?.let { image ->
            load(image) { bitmap ->
                if (sheet.isShowing && face.isAttachedToWindow) {
                    avatar = bitmap
                    if (row.hasFocus()) preview(name, bitmap)
                    face.addView(ImageView(host).apply {
                        scaleType = ImageView.ScaleType.CENTER_CROP
                        setImageBitmap(bitmap)
                    }, -1, -1)
                }
            }
        }
        val nameLabel = label(name, 17).apply { fontVariationSettings = "'wght' 625" }
        val secondary = handle?.let { label(it, 14) }
        row.addView(LinearLayout(host).apply {
            orientation = LinearLayout.VERTICAL
            setPadding(dp(12), 0, dp(10), 0)
            addView(nameLabel)
            if (secondary != null) addView(secondary)
        }, LinearLayout.LayoutParams(0, -2, 1f))
        val mark = ImageView(host).apply {
            setImageResource(R.drawable.vision_icon_check)
            visibility = if (checked) View.VISIBLE else View.INVISIBLE
        }
        row.addView(mark, dp(22), dp(22))
        fun paint(focused: Boolean) {
            if (focused) preview(name, avatar)
            val ink = host.getColor(if (focused) R.color.on_selected else R.color.foreground)
            nameLabel.setTextColor(ink)
            secondary?.setTextColor(if (focused) ink else host.getColor(R.color.credit))
            mark.setColorFilter(if (focused) ink else accent)
            row.isSelected = focused
        }
        paint(false)
        row.setOnFocusChangeListener { _, focused -> paint(focused) }
        return row
    }
}

// Keep supplementary characters intact even when the name starts with an emoji.
internal fun channelInitial(name: String): String =
    name.trim().takeIf { it.isNotEmpty() }?.let { it.substring(0, it.offsetByCodePoints(0, 1)).uppercase() }.orEmpty()

// screen: docs/screens/youtube-channel-picker.screen.md#lifecycle
// A cancelled request can finish after Settings reopens the dialog in the same generation.
internal class ChannelPrompts<T : Any> {
    private val prompted = mutableSetOf<Long>()
    var pending: T? = null

    fun shouldAsk(viewer: Long) = viewer !in prompted
    fun open(viewer: Long) {
        prompted.add(viewer)
        pending = null
    }

    fun accepts(reply: T, generation: Long, current: Long) = pending === reply && generation == current
}
