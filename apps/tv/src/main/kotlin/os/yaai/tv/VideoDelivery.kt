package os.yaai.tv

import androidx.media3.common.PlaybackException

// spec: docs/specs/android-video.spec.md#transport
// spec: docs/specs/tv-library.spec.md#jellyfin-video-compatibility
internal enum class VideoDelivery(val wire: String, val label: Int) {
    ORIGINAL("direct", R.string.original_stream),
    REPACK("remux", R.string.remux_stream),
    AUDIO("audio", R.string.convert_audio),
    VIDEO("video", R.string.convert_video);

    /** Escalate a startup format failure only. A failed manual choice returns to the last working mode once. */
    fun recovery(unsupported: Boolean, manual: Boolean, ready: Boolean, previous: VideoDelivery = ORIGINAL): VideoDelivery? = when {
        ready -> null
        manual -> previous.takeUnless { it == this }
        !unsupported -> null
        else -> entries.getOrNull(ordinal + 1)
    }
}

internal fun incompatibleStream(code: Int): Boolean = when (code) {
    PlaybackException.ERROR_CODE_PARSING_CONTAINER_UNSUPPORTED,
    PlaybackException.ERROR_CODE_DECODER_INIT_FAILED,
    PlaybackException.ERROR_CODE_DECODING_FORMAT_EXCEEDS_CAPABILITIES,
    PlaybackException.ERROR_CODE_DECODING_FORMAT_UNSUPPORTED,
    PlaybackException.ERROR_CODE_DECODING_FAILED,
    PlaybackException.ERROR_CODE_AUDIO_TRACK_INIT_FAILED -> true
    else -> false
}

/** Only codecs the MPEG-TS extractor can identify without container-private stream types. */
internal fun transportStreamCompatible(video: String?, audio: String?) =
    video in listOf("video/avc", "video/hevc", "video/mpeg2") &&
        audio in listOf(null, "audio/mp4a-latm", "audio/ac3", "audio/eac3", "audio/mpeg")

/** A failed remux stays unavailable after returning to a compatible original. */
// spec: docs/specs/tv-library.spec.md#jellyfin-video-compatibility
internal class RemuxAvailability {
    private var rejected = false
    private var compatible = true

    fun observe(supported: Boolean) { compatible = supported }
    fun recover(mode: VideoDelivery, incompatible: Boolean, ready: Boolean, previous: VideoDelivery?): VideoDelivery? {
        if (incompatible && mode == VideoDelivery.REPACK) rejected = true
        return mode.recovery(incompatible, previous != null, ready, previous ?: VideoDelivery.ORIGINAL)
    }
    fun available(current: Boolean?) = !rejected && (current ?: compatible)
}

// spec: docs/specs/android-video.spec.md#transport
/** Only readiness can commit a pending recording. A terminal event must roll it back. */
internal fun recordingDecision(state: String) = state == "failed" || state == "ended" || state == "ready"

// spec: docs/specs/android-video.spec.md#transport
internal data class RecordingSelection(val height: Int, val audio: Int = 0) {
    fun valid(heights: List<Int>, trackCount: Int) = height in heights && audio in 0 until maxOf(1, trackCount)
}

// spec: docs/specs/android-video.spec.md#transport
/** Commit only on decoder readiness. A rejected replacement can open its predecessor once. */
internal class DirectVersions(val labels: List<String>) {
    var selected = 0
        private set
    var pending: Int? = null
        private set

    fun begin(index: Int): Boolean {
        if (pending != null || index !in labels.indices || index == selected) return false
        pending = index
        return true
    }

    fun canChoose(mode: VideoDelivery) = mode == VideoDelivery.ORIGINAL ||
        (selected != 0 && mode == VideoDelivery.AUDIO)

    fun needsAudio(mode: VideoDelivery, hasVideo: Boolean, missingAudio: Boolean): Boolean =
        (pending ?: 0) > 0 && mode == VideoDelivery.ORIGINAL && hasVideo && missingAudio

    fun startupFailed(event: String): Boolean = pending != null &&
        (event == "ended" || event == "failed" || event == "unsupported")

    fun rollback(): Boolean {
        if (pending == null || pending == selected) return false
        pending = selected
        return true
    }

    fun commit() {
        selected = pending ?: return
        pending = null
    }
}
