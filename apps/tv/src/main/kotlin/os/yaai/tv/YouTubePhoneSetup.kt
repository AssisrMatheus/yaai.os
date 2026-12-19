package os.yaai.tv

import android.app.Activity
import android.app.AlertDialog
import android.app.Dialog
import android.net.LinkAddress
import java.security.SecureRandom
import java.util.concurrent.Executors

// screen: docs/screens/service-pairing.screen.md#data
// spec: docs/specs/youtube-source.spec.md#device-authorization
// Fallback QR phone handoff when YouTube TV's built-in OAuth credentials cannot be retrieved.
internal class YouTubePhoneSetup(private val host: Activity) {
    @Volatile private var generation = 0L
    private var route: LinkAddress? = null
    @Volatile private var onReady: (() -> Unit)? = null
    private var dialog: Dialog? = null
    private val worker = Executors.newSingleThreadExecutor()
    private val listener = Executors.newSingleThreadExecutor()
    private external fun phone(
        address: String,
        prefix: Int,
        key: ByteArray,
        html: String,
        script: String,
        ticket: Long
    ): String

    fun dismiss() {
        generation++
        onReady = null
        dialog?.dismiss()
        dialog = null
    }

    private fun show(next: Dialog) {
        dialog = next
        next.setOnDismissListener { if (dialog === next) dialog = null }
        next.show()
    }

    // JNI calls this only on the listener thread after binding the private address.
    private fun active(ticket: Long): Boolean {
        if (ticket != generation || route != host.privateNetwork()) return false
        if (onReady != null) host.runOnUiThread {
            if (ticket == generation) {
                onReady?.invoke()
                onReady = null
            }
        }
        return ticket == generation
    }

    private fun page(): String {
        val labels = mapOf(
            "title" to R.string.yt_oauth_title,
            "source" to R.string.yt_oauth_source,
            "clientId" to R.string.yt_oauth_client_id,
            "clientSecret" to R.string.yt_oauth_client_secret,
            "send" to R.string.yt_oauth_save,
            "sent" to R.string.update_sent,
            "expired" to R.string.yt_oauth_expired,
            "instructions" to R.string.yt_oauth_instructions
        )
        val template = host.assets.open("youtube-oauth.html").bufferedReader().use { it.readText() }
        return labels.entries.fold(
            template.replace("{{lang}}", host.resources.configuration.locales[0].toLanguageTag())
        ) { html, (key, label) ->
            html.replace("{{$key}}", android.text.TextUtils.htmlEncode(host.getString(label)))
        }
    }

    fun start(denied: Boolean, onSubmitted: (String) -> Unit, onCancelled: () -> Unit) {
        dismiss()
        val ticket = generation
        val link = host.privateNetwork()
        val address = link?.address?.hostAddress
        if (address == null) {
            unavailable(denied, onSubmitted, onCancelled)
            return
        }
        route = link
        val opening = AlertDialog.Builder(host)
            .setMessage(R.string.yt_check)
            .setNegativeButton(R.string.cancel) { _, _ -> dismiss(); onCancelled() }
            .setOnCancelListener { dismiss(); onCancelled() }
            .create()
        show(opening)
        val key = ByteArray(32).also { SecureRandom().nextBytes(it) }
        val offer = PairingOffer.youtubeOAuth("$address:8766", key.joinToString("") { "%02x".format(it) })
        onReady = {
            opening.dismiss()
            val pairing = ServicePairing(host, offer, worker) { dismiss(); onCancelled() }
            pairing.setupYouTubeOAuth(denied)
            show(pairing)
        }
        listener.execute {
            val payload = runCatching {
                val script = host.assets.open("phone.js").bufferedReader().use { it.readText() }
                phone(address, link.prefixLength, key, page(), script, ticket)
            }.getOrNull()
            key.fill(0)
            host.runOnUiThread {
                if (ticket != generation || host.isDestroyed) return@runOnUiThread
                dismiss()
                if (payload.isNullOrBlank()) unavailable(denied, onSubmitted, onCancelled)
                else onSubmitted(payload)
            }
        }
    }

    private fun unavailable(denied: Boolean, onSubmitted: (String) -> Unit, onCancelled: () -> Unit) {
        show(
            AlertDialog.Builder(host)
                .setTitle(R.string.yt_oauth_title)
                .setMessage(R.string.update_lan)
                .setNegativeButton(R.string.cancel) { _, _ -> onCancelled() }
                .setOnCancelListener { onCancelled() }
                .setPositiveButton(R.string.retry) { _, _ -> start(denied, onSubmitted, onCancelled) }
                .create()
        )
    }

    fun close() {
        dismiss()
        listener.shutdownNow()
        worker.shutdownNow()
    }
}
