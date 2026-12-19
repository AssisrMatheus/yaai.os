package os.yaai.tv

import android.app.Activity
import android.app.Dialog
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Color
import android.graphics.drawable.BitmapDrawable
import android.net.Uri
import android.view.KeyEvent
import android.view.View
import android.view.WindowManager
import android.widget.Button
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.TextView
import java.util.concurrent.Executor

// screen: docs/screens/service-pairing.screen.md
internal data class PairingOffer(
    val name: Int,
    val code: String,
    val address: String,
    val link: String,
    val approval: Int = R.string.pair_approve
) {
    companion object {
        fun updates(address: String, key: String) = PairingOffer(
            R.string.update_phone, key.take(6).uppercase(), address, "http://$address/#$key", R.string.update_paste)

        fun youtubeOAuth(address: String, key: String) = PairingOffer(
            R.string.yt_oauth_title, key.take(6).uppercase(), address, "http://$address/#$key", R.string.yt_oauth_paste)

        fun youtube(code: String, fallback: String): PairingOffer {
            val slug = code.replace(' ', '-')
            return if (slug.matches(Regex("[a-zA-Z0-9-]{1,64}")))
                PairingOffer(R.string.youtube, code, "yt.be/activate", "https://youtube.com/qr/activate/$slug")
            else PairingOffer(R.string.youtube, code, fallback, fallback)
        }

        fun library(plex: Boolean, code: String, server: String): PairingOffer {
            if (plex) return PairingOffer(R.string.plex, code, "plex.tv/link", "https://plex.tv/link")
            val base = server.trimEnd('/')
            return PairingOffer(R.string.jellyfin, code, base, "$base/web/#/quickconnect?code=$code", R.string.pair_quick)
        }
    }
}

// screen: docs/screens/service-pairing.screen.md
internal class ServicePairing(
    private val host: Activity,
    private val offer: PairingOffer,
    worker: Executor,
    cancelPairing: () -> Unit
) : Dialog(host, R.style.vision) {
    private external fun modules(link: String): ByteArray
    private var guide = false
    private fun <T : View> part(id: Int): T = requireNotNull(findViewById(id))

    init {
        window?.addFlags(WindowManager.LayoutParams.FLAG_SECURE)
        setContentView(R.layout.service_pairing)
        setOnCancelListener { cancelPairing() }
        part<TextView>(R.id.pair_title).text = host.getString(R.string.pair_title, host.getString(offer.name))
        part<TextView>(R.id.pair_code).text = offer.code
        part<TextView>(R.id.pair_url).text = offer.address
        part<TextView>(R.id.pair_approve).setText(offer.approval)
        part<Button>(R.id.pair_cancel).setOnClickListener { cancel() }
        part<Button>(R.id.pair_browser).setOnClickListener {
            host.openSystem(Intent(Intent.ACTION_VIEW, Uri.parse(offer.link)))
        }
        part<Button>(R.id.pair_steps).apply {
            setOnClickListener { showGuide(!guide) }
            requestFocus()
        }
        setOnKeyListener { _, key, event ->
            if (key != KeyEvent.KEYCODE_BACK || !guide) false else {
                if (event.action == KeyEvent.ACTION_UP) showGuide(false)
                true
            }
        }
        val list = part<LinearLayout>(R.id.pair_guide)
        listOf(R.string.pair_scan, R.string.pair_account, offer.approval, R.string.pair_finish)
            .forEachIndexed { index, text ->
                val row = layoutInflater.inflate(R.layout.pair_instruction, list, false)
                row.findViewById<TextView>(R.id.pair_number).text = android.icu.text.NumberFormat
                    .getIntegerInstance(context.resources.configuration.locales[0]).format(index + 1L)
                row.findViewById<TextView>(R.id.pair_instruction).setText(text)
                list.addView(row)
            }
        worker.execute {
            val bits = modules(offer.link)
            val side = kotlin.math.sqrt(bits.size.toDouble()).toInt()
            val colors = IntArray(bits.size) { if (bits[it].toInt() == 1) Color.BLACK else Color.WHITE }
            val bitmap = if (side == 0) null else Bitmap.createBitmap(colors, side, side, Bitmap.Config.ARGB_8888)
            host.runOnUiThread {
                if (!isShowing || host.isDestroyed) return@runOnUiThread
                val image = part<ImageView>(R.id.pair_qr)
                if (bitmap == null) image.visibility = View.GONE
                else image.setImageDrawable(BitmapDrawable(context.resources, bitmap).apply { isFilterBitmap = false })
            }
        }
    }

    // screen: docs/screens/service-pairing.screen.md#data
    fun setupUpdates(denied: Boolean) {
        part<TextView>(R.id.pair_title).setText(R.string.update_phone)
        part<TextView>(R.id.pair_scan).setText(R.string.update_scan)
        part<TextView>(R.id.pair_device).setText(R.string.update_link)
        part<View>(R.id.pair_browser).visibility = View.GONE
        part<View>(R.id.pair_steps).visibility = View.GONE
        if (denied) part<TextView>(R.id.pair_wait).setText(R.string.update_denied)
        part<Button>(R.id.pair_cancel).requestFocus()
    }

    // screen: docs/screens/service-pairing.screen.md#data
    // spec: docs/specs/youtube-source.spec.md#device-authorization
    fun setupYouTubeOAuth(denied: Boolean) {
        part<TextView>(R.id.pair_title).setText(R.string.yt_oauth_title)
        part<TextView>(R.id.pair_scan).setText(R.string.yt_oauth_scan)
        part<TextView>(R.id.pair_device).setText(R.string.update_link)
        part<View>(R.id.pair_browser).visibility = View.GONE
        part<View>(R.id.pair_steps).visibility = View.GONE
        if (denied) part<TextView>(R.id.pair_wait).setText(R.string.yt_oauth_denied)
        part<Button>(R.id.pair_cancel).requestFocus()
    }

    private fun showGuide(show: Boolean) {
        guide = show
        val left = part<LinearLayout>(R.id.pair_left)
        val right = part<LinearLayout>(R.id.pair_right)
        val link = part<LinearLayout>(R.id.pair_link)
        (link.parent as LinearLayout).removeView(link)
        if (show) right.addView(link, 0) else left.addView(link)
        for (id in listOf(R.id.pair_scan, R.id.pair_first, R.id.pair_second, R.id.pair_device, R.id.pair_approve)) {
            part<View>(id).visibility = if (show) View.GONE else View.VISIBLE
        }
        part<View>(R.id.pair_guide).visibility = if (show) View.VISIBLE else View.GONE
        part<Button>(R.id.pair_steps).setText(if (show) R.string.pair_overview else R.string.pair_steps)
    }
}
