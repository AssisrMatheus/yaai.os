package os.yaai.tv

import androidx.media3.common.StreamKey
import androidx.media3.exoplayer.hls.playlist.DefaultHlsPlaylistParserFactory
import androidx.media3.exoplayer.hls.playlist.HlsMediaPlaylist
import androidx.media3.exoplayer.hls.playlist.HlsMultivariantPlaylist
import androidx.media3.exoplayer.hls.playlist.HlsPlaylist
import androidx.media3.exoplayer.hls.playlist.HlsPlaylistParserFactory
import androidx.media3.exoplayer.upstream.ParsingLoadable
import android.net.Uri
import androidx.media3.datasource.DataSource
import androidx.media3.datasource.DataSourceInputStream
import androidx.media3.datasource.DataSpec
import java.io.IOException

// spec: docs/specs/android-video.spec.md#transport
private val broadcastCodecs = Regex("""avc1\.[0-9a-fA-F]{6},\s*mp4a\.40\.[25]""")

internal fun broadcastVariant(codecs: String?, width: Int, height: Int, fps: Float): Boolean =
    codecs != null && broadcastCodecs.matches(codecs) && width in 1..1920 && height in 1..1080 &&
        (fps == -1f || (fps > 0f && fps <= 60f))

/** Check the exact playlists consumed by Media3, including every refresh. */
@androidx.media3.common.util.UnstableApi
internal class LivePlaylists(private val twitch: Boolean = false) : HlsPlaylistParserFactory {
    private val native = DefaultHlsPlaylistParserFactory()

    private fun check(parser: ParsingLoadable.Parser<HlsPlaylist>, master: Boolean) =
        ParsingLoadable.Parser<HlsPlaylist> { uri, stream ->
            val parsed = parser.parse(uri, stream)
            // Twitch masters can contain audio-only or unsupported source renditions.
            val list = if (twitch && parsed is HlsMultivariantPlaylist) {
                val keys = parsed.variants.mapIndexedNotNull { index, variant ->
                    val format = variant.format
                    if (broadcastVariant(format.codecs, format.width, format.height, format.frameRate))
                        StreamKey(0, 0, index) else null
                }
                parsed.copy(keys)
            } else parsed
            val supported = when (list) {
                is HlsMultivariantPlaylist -> master && list.sessionKeyDrmInitData.isEmpty() &&
                    list.variants.isNotEmpty() && list.variants.all { variant ->
                        val format = variant.format
                        broadcastVariant(format.codecs, format.width, format.height, format.frameRate)
                    } && list.tags.filter { it.startsWith("#EXT-X-STREAM-INF:") }.all {
                        it.split(',').contains("VIDEO-RANGE=SDR") || (twitch && !it.contains("VIDEO-RANGE="))
                    }
                is HlsMediaPlaylist -> !master && list.protectionSchemes == null && list.interstitials.isEmpty()
                else -> false
            }
            if (!supported || list.tags.any { it.startsWith("#EXT-X-KEY:") ||
                    it.startsWith("#EXT-X-SESSION-KEY:") || (!twitch && it.startsWith("#EXT-X-CUE-OUT")) }) {
                throw IOException("Unsupported live playlist")
            }
            list
        }

    override fun createPlaylistParser() = check(native.createPlaylistParser(), true)

    override fun createPlaylistParser(master: HlsMultivariantPlaylist, previous: HlsMediaPlaylist?) =
        check(native.createPlaylistParser(master, previous), false)
}

// spec: docs/specs/twitch.spec.md#playback
@androidx.media3.common.util.UnstableApi
internal fun HlsMediaPlaylist.hasTwitchAd() = segments.any { it.title.contains("stitched-ad", true) } ||
    tags.any { it.startsWith("#EXT-X-CUE-OUT") ||
        (it.startsWith("#EXT-X-DATERANGE:") && it.contains("twitch-stitched-ad", true)) }

// spec: docs/specs/twitch.spec.md#playback
@androidx.media3.common.util.UnstableApi
internal fun cleanBroadcast(uri: Uri, data: DataSource.Factory): Boolean {
    val factory = LivePlaylists(true)
    fun read(address: Uri, parser: ParsingLoadable.Parser<HlsPlaylist>): HlsPlaylist {
        DataSourceInputStream(data.createDataSource(), DataSpec(address)).use { input ->
            val bytes = ByteArray(1_048_577)
            var size = 0
            while (size < bytes.size) {
                val count = input.read(bytes, size, bytes.size - size)
                if (count < 0) return parser.parse(address, bytes.inputStream(0, size))
                size += count
            }
            throw IOException("Oversized playlist")
        }
    }
    return try {
        val master = read(uri, factory.createPlaylistParser()) as? HlsMultivariantPlaylist ?: return false
        val media = read(master.variants.first().url, factory.createPlaylistParser(master, null))
            as? HlsMediaPlaylist ?: return false
        media.cleanTwitchVideo()
    } catch (_: IOException) {
        false
    } catch (_: IllegalArgumentException) {
        false
    }
}

// spec: docs/specs/twitch.spec.md#playback
@androidx.media3.common.util.UnstableApi
internal fun HlsMediaPlaylist.cleanTwitchVideo() =
    !hasEndTag && !hasTwitchAd() && segments.any { it.title == "live" && !it.hasGapTag }
