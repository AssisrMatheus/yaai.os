//! Select native presentations from an authorised, ad-free extraction.
//! The worker checks request identity before opening. Two scans of a bounded
//! formats array retain the best audio per delivery, the default video and each
//! recording height's winning presentation. No I/O. Errors and debug output
//! never expose signed locators.
//! spec: docs/specs/tv-streams.spec.md

mod public;
pub use public::{
    AGENT as RECORDING_AGENT, CaptionTrack, RecordingAudio, RecordingInventory, RecordingStart,
    Storyboard, account_inventory, caption_tracks, recording, recording_choices,
    recording_inventory, recording_with_captions, recording_with_previews,
};

use core::fmt;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use yaai_player::{
    AudioCodec, AudioFormat, AudioTrack, Container, NativeLocator, StreamCandidate,
    SubtitleSelection, TrackId, VideoCodec, VideoFormat, VideoSubtitles,
};

/// Maximum size of one video extraction.
const MAX_BYTES: usize = 8 * 1024 * 1024;
/// Ceiling for the target display path.
const MAX_FPS: f64 = 60.0;
/// Original audio in the `YouTube` extractor.
const ORIGINAL: i64 = 10;
/// Provider default when no original track is available.
const DEFAULT: i64 = 5;
/// Descriptive audio in the extractor.
const DESCRIPTIVE: i64 = -10;

/// Signed endpoints for the native worker only.
/// spec: docs/specs/tv-streams.spec.md#selection
#[derive(PartialEq, Eq)]
pub struct Resolved {
    /// Video, combined stream or manifest.
    pub video: String,
    /// Synchronous external audio for adaptive direct video.
    pub audio: Option<String>,
    /// A moving broadcast window starts at the native live edge.
    pub live: bool,
}

impl fmt::Debug for Resolved {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Resolved").finish_non_exhaustive()
    }
}

/// Why the native worker cannot open this extraction.
/// spec: docs/specs/tv-streams.spec.md#input
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ResolveError {
    /// The input is oversized, malformed or for a collection.
    #[error("invalid stream response, refresh the video")]
    Invalid,
    /// A temporary failure of an idempotent player lookup.
    #[error("temporary stream lookup failure")]
    Temporary,
    /// No acceptable complete presentation.
    #[error("no compatible stream, choose another video")]
    Unavailable,
}

/// A DASH audio track may be paired only within its own manifest.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Delivery<'a> {
    /// Independently addressable file.
    Direct,
    /// Complete HLS variant.
    Hls,
    /// Native player selects both tracks in this manifest.
    Dash(&'a str),
}

/// Reject explicit and uncertain exclusions without treating strings as booleans.
/// spec: docs/specs/tv-streams.spec.md#input
pub(crate) fn allowed(row: &Value) -> bool {
    [
        "has_drm",
        "is_drm",
        "is_ad",
        "has_ads",
        "is_ssai",
        "has_ssai",
        "is_advertisement",
        "has_embedded_ads",
        "burn_in",
        "has_burned_in_subtitles",
    ]
    .iter()
    .all(|key| matches!(row[*key], Value::Null | Value::Bool(false)))
        && row["live_status"] != "is_upcoming"
        && [
            "adPlacements",
            "playerAds",
            "adSlots",
            "ad_slots",
            "ads",
            "drmFamilies",
        ]
        .iter()
        .all(|key| row[*key].is_null() || row[*key].as_array().is_some_and(Vec::is_empty))
}

/// Inspect separators hidden in signed values without normalising the playback URL.
/// spec: docs/specs/tv-streams.spec.md#input
fn safe_path(path: &str) -> bool {
    /// Reject deeper encodings instead of repeatedly decoding unbounded input.
    const MAX_LAYERS: usize = 2;
    let mut current = std::borrow::Cow::Borrowed(path.as_bytes());
    for layer in 0..=MAX_LAYERS {
        if current.iter().any(|b| b.is_ascii_control() || *b == b'\\')
            || current
                .split(|b| *b == b'/')
                .any(|part| matches!(part, b"." | b".."))
        {
            return false;
        }
        if !current.contains(&b'%') {
            return true;
        }
        if layer == MAX_LAYERS {
            return false;
        }
        let mut decoded = Vec::with_capacity(current.len());
        let mut bytes = current.iter().copied();
        while let Some(byte) = bytes.next() {
            if byte == b'%' {
                let (Some(high), Some(low)) = (bytes.next(), bytes.next()) else {
                    return false;
                };
                let Some(value) = core::str::from_utf8(&[high, low])
                    .ok()
                    .filter(|s| s.bytes().all(|b| b.is_ascii_hexdigit()))
                    .and_then(|s| u8::from_str_radix(s, 16).ok())
                else {
                    return false;
                };
                decoded.push(value);
            } else {
                decoded.push(byte);
            }
        }
        current = std::borrow::Cow::Owned(decoded);
    }
    false
}

/// Accept a strict subset of provider URLs without rewriting signatures.
/// spec: docs/specs/tv-streams.spec.md#input
fn trusted_path(url: &str) -> Option<&str> {
    /// Maximum octets per DNS label.
    const LABEL_MAX: usize = 63;
    if !url
        .bytes()
        .all(|b| b.is_ascii_graphic() && !matches!(b, b'\\' | b'#'))
    {
        return None;
    }
    let (host, rest) = url.strip_prefix("https://")?.split_once('/')?;
    let prefix = host.strip_suffix(".googlevideo.com")?;
    if !prefix.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= LABEL_MAX
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    }) {
        return None;
    }
    let path = rest.split_once('?').map_or(rest, |(path, _)| path);
    safe_path(path).then_some(path)
}

/// Match protocol and endpoint together. Never pass a DASH fragment to the player.
/// spec: docs/specs/tv-streams.spec.md#input
fn endpoint(row: &Value, live: bool) -> Option<(Delivery<'_>, &str)> {
    if !allowed(row) {
        return None;
    }
    let note = row["format_note"].as_str().unwrap_or_default();
    if note.contains("DAMAGED") || note.contains("MISSING POT") || note.contains("AI-upscaled") {
        return None;
    }
    let url = row["url"].as_str()?;
    let path = trusted_path(url)?;
    match row["protocol"].as_str()? {
        "https" if !live && path == "videoplayback" => Some((Delivery::Direct, url)),
        "m3u8" | "m3u8_native"
            if path.starts_with("api/manifest/hls_")
                && path
                    .rsplit_once('.')
                    .is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("m3u8")) =>
        {
            Some((Delivery::Hls, url))
        }
        "http_dash_segments" | "dash" => {
            let manifest = row["manifest_url"].as_str()?;
            trusted_path(manifest)?
                .starts_with("api/manifest/dash/")
                .then_some((Delivery::Dash(manifest), manifest))
        }
        _ => None,
    }
}

/// Profile 0, 8-bit SDR, with either default or explicit colour metadata.
/// spec: docs/specs/tv-streams.spec.md#selection
fn supported_vp9(code: &str) -> bool {
    let mut fields = code.split('.');
    if !matches!(
        (fields.next(), fields.next(), fields.next(), fields.next()),
        (
            Some("vp09"),
            Some("00"),
            Some("10" | "11" | "20" | "21" | "30" | "31" | "40" | "41" | "50" | "51"),
            Some("08")
        )
    ) {
        return false;
    }
    let Some(chroma) = fields.next() else {
        return true;
    };
    matches!(chroma, "00" | "01")
        && matches!(fields.next(), Some("01" | "02" | "05" | "06" | "09"))
        && matches!(fields.next(), Some("01" | "02" | "06" | "13" | "14" | "15"))
        && matches!(fields.next(), Some("01" | "02" | "05" | "06" | "09"))
        && matches!(fields.next(), Some("00" | "01"))
        && fields.next().is_none()
}

/// Video preference after delivery and audio-language checks.
/// spec: docs/specs/tv-streams.spec.md#selection
fn video(row: &Value) -> Option<(VideoCodec, u32, f64)> {
    let (codec, max_width, max_height) = match row["vcodec"].as_str()? {
        "vp9" | "vp9.0" => (VideoCodec::Vp9, 3840, 2160),
        code if supported_vp9(code) => (VideoCodec::Vp9, 3840, 2160),
        code if code.strip_prefix("avc1.").is_some_and(|profile| {
            profile.len() == 6
                && profile.bytes().all(|b| b.is_ascii_hexdigit())
                && ["42", "4d", "4D", "64"]
                    .into_iter()
                    .any(|prefix| profile.starts_with(prefix))
        }) =>
        {
            (VideoCodec::Avc, 1920, 1080)
        }
        _ => return None,
    };
    let height = u32::try_from(row["height"].as_u64()?).ok()?;
    let width = row["width"].as_u64()?;
    let fps = if row["fps"].is_null() {
        0.0
    } else {
        row["fps"].as_f64()?
    };
    let sdr = row["dynamic_range"].is_null() || row["dynamic_range"] == "SDR";
    (sdr && (1..=max_height).contains(&height)
        && (1..=max_width).contains(&width)
        && (0.0..=MAX_FPS).contains(&fps))
    .then_some((codec, height, fps))
}

/// Original language, uncompressed dynamics, then bitrate.
type AudioRank = (i64, bool, f64);

/// An audio track with a native endpoint and preferences.
type Audio<'a> = (AudioRank, AudioCodec, &'a str);

/// Direct delivery, audio preference, height, frame rate, video bitrate and audio bitrate.
type Rank = (bool, i64, bool, u32, f64, f64, f64);

/// One ranked presentation candidate before native-plan validation.
#[derive(Clone, Copy)]
struct Pick<'a> {
    /// Comparable preference key for the selector.
    rank: Rank,
    /// Video, combined stream or manifest endpoint.
    url: &'a str,
    /// Separate audio endpoint for adaptive direct video.
    audio: Option<&'a str>,
    /// Selected video codec.
    codec: VideoCodec,
    /// Selected audio codec.
    sound: AudioCodec,
    /// Selected container.
    container: Container,
}

/// Ranked outcome from one shared scan of a bounded, normalized response.
struct Ranked<'a> {
    /// Whether the response describes a live broadcast.
    live: bool,
    /// Overall default presentation.
    default: Pick<'a>,
    /// Best presentation per distinct height for recordings only.
    by_height: BTreeMap<u32, Pick<'a>>,
}

/// Recognise only supported audio and prefer the original mix.
/// spec: docs/specs/tv-streams.spec.md#selection
fn audio<'a>(row: &Value, url: &'a str) -> Option<Audio<'a>> {
    let codec = match row["acodec"].as_str()? {
        "mp4a.40.2" | "mp4a.40.5" | "aac" => AudioCodec::Aac,
        "opus" => AudioCodec::Other,
        _ => return None,
    };
    let note = row["format_note"]
        .as_str()
        .unwrap_or_default()
        .to_ascii_lowercase();
    let preference = match row["language_preference"].as_i64() {
        Some(DESCRIPTIVE) => DESCRIPTIVE,
        _ if note.contains("descriptive") || note.contains("audio description") => DESCRIPTIVE,
        _ if note.contains("dubbed") => -1,
        _ if note
            .split_ascii_whitespace()
            .any(|word| word.trim_matches(|c: char| !c.is_ascii_alphanumeric()) == "original") =>
        {
            ORIGINAL
        }
        Some(ORIGINAL) => ORIGINAL,
        Some(DEFAULT) => DEFAULT,
        _ => 0,
    };
    let rate = row["abr"]
        .as_f64()
        .or_else(|| row["tbr"].as_f64())
        .unwrap_or_default();
    Some(((preference, !note.contains("drc"), rate), codec, url))
}

/// Select original media for one authorised request. Preserve the first tie.
///
/// # Errors
/// Returns [`ResolveError::Invalid`] for malformed extraction data or
/// [`ResolveError::Unavailable`] if no complete permitted stream exists.
/// spec: docs/specs/tv-streams.spec.md#selection
pub fn resolve(input: &str) -> Result<Resolved, ResolveError> {
    if input.len() > MAX_BYTES {
        return Err(ResolveError::Invalid);
    }
    let data = &serde_json::from_str::<Value>(input).map_err(|_| ResolveError::Invalid)?;
    select(data)
}

/// Rank eligible presentations in one shared pass, retaining the overall winner
/// and each recording height's winner.
/// spec: docs/specs/tv-streams.spec.md#recording-quality-choices
fn rank(data: &Value) -> Result<Ranked<'_>, ResolveError> {
    let formats = data["formats"].as_array().ok_or(ResolveError::Invalid)?;
    if (!data["_type"].is_null() && data["_type"] != "video") || !data["entries"].is_null() {
        return Err(ResolveError::Invalid);
    }
    if !allowed(data) {
        return Err(ResolveError::Unavailable);
    }
    let live = data["is_live"] == true || data["live_status"] == "is_live";
    let mut tracks: BTreeMap<Delivery<'_>, Audio<'_>> = BTreeMap::new();
    let mut blocked = BTreeSet::new();
    for row in formats {
        if let Some(manifest) = row["manifest_url"].as_str()
            && !allowed(row)
        {
            let _ = blocked.insert(manifest); // A single excluded representation suffices.
        }
        if row["vcodec"] == "none"
            && let Some((delivery, url)) = endpoint(row, live)
            && delivery != Delivery::Hls
            && let Some(track) = audio(row, url)
            && tracks.get(&delivery).is_none_or(|prior| track.0 > prior.0)
        {
            let _ = tracks.insert(delivery, track); // Discard the lower-ranked track.
        }
    }
    let mut best: Option<Pick<'_>> = None;
    let mut by_height: BTreeMap<u32, Pick<'_>> = BTreeMap::new();
    for row in formats {
        let (Some((delivery, url)), Some((codec, height, fps))) = (endpoint(row, live), video(row))
        else {
            continue;
        };
        if matches!(delivery, Delivery::Dash(manifest) if blocked.contains(manifest)) {
            continue;
        }
        let separate = row["acodec"] == "none";
        let track = if separate {
            tracks.get(&delivery).copied()
        } else {
            audio(row, url)
        };
        let Some(((language, natural, rate), sound, audio_url)) = track else {
            continue;
        };
        let direct = delivery == Delivery::Direct;
        let bitrate = row["vbr"]
            .as_f64()
            .or_else(|| row["tbr"].as_f64())
            .unwrap_or_default();
        let rank = (direct, language, natural, height, fps, bitrate, rate);
        let pick = Pick {
            rank,
            url,
            audio: (direct && separate).then_some(audio_url),
            codec,
            sound,
            container: match row["ext"].as_str() {
                Some("webm") => Container::WebM,
                Some("mp4") => Container::Mp4,
                _ => Container::Other,
            },
        };
        if best.is_none_or(|prior| rank > prior.rank) {
            best = Some(pick);
        }
        if !live && by_height.get(&height).is_none_or(|prior| rank > prior.rank) {
            let _ = by_height.insert(height, pick); // Replace with higher-ranked presentation at this height.
        }
    }
    let default = best.ok_or(ResolveError::Unavailable)?;
    Ok(Ranked {
        live,
        default,
        by_height,
    })
}

/// Validate one ranked candidate against the native player contract.
/// spec: docs/specs/tv-streams.spec.md#selection
fn materialize(pick: Pick<'_>, live: bool) -> Result<Resolved, ResolveError> {
    let candidate = StreamCandidate {
        locator: NativeLocator::new(pick.url.into()).ok_or(ResolveError::Unavailable)?,
        container: pick.container,
        codec: pick.codec,
        video: VideoFormat::Sdr,
        video_subtitles: VideoSubtitles::Separate,
        audio: vec![AudioTrack {
            id: TrackId("primary".into()),
            format: AudioFormat {
                codec: pick.sound,
                channels: None,
                atmos: None,
            },
        }],
        subtitles: Vec::new(),
    };
    let plan = candidate
        .validate(&SubtitleSelection::Off)
        .map_err(|_| ResolveError::Unavailable)?;
    let audio = pick
        .audio
        .map(|value| NativeLocator::new(value.into()).ok_or(ResolveError::Unavailable))
        .transpose()?;
    Ok(Resolved {
        live,
        video: plan.stream().locator.as_str().into(),
        audio: audio.map(|locator| locator.as_str().into()),
    })
}

/// Rank a bounded, normalized response and return the default presentation.
fn select(data: &Value) -> Result<Resolved, ResolveError> {
    let ranked = rank(data)?;
    materialize(ranked.default, ranked.live)
}

/// Rank a bounded, normalized response and return the default plus descending height choices.
/// spec: docs/specs/tv-streams.spec.md#recording-quality-choices
fn select_choices(data: &Value) -> Result<(Resolved, Vec<(u32, Resolved)>), ResolveError> {
    let ranked = rank(data)?;
    let default = materialize(ranked.default, ranked.live)?;
    let choices = ranked
        .by_height
        .into_iter()
        .rev()
        .map(|(height, pick)| Ok((height, materialize(pick, ranked.live)?)))
        .collect::<Result<Vec<_>, ResolveError>>()?;
    Ok((default, choices))
}

#[cfg(test)]
mod tests {
    //! Offline extraction fixtures exercise only the native worker interface.
    use super::{ResolveError, resolve, select_choices};
    use serde_json::{Value, json};

    /// Distinct CDN labels exercise normal hyphens and signed query strings.
    const VIDEO: &str =
        "https://rr1---sn-test.googlevideo.com/videoplayback?sig=secret%2F1&itag=248";
    /// Original adaptive audio.
    const AUDIO: &str = "https://rr2.googlevideo.com/videoplayback?itag=251";
    /// Combined fallback.
    const LOW: &str = "https://rr3.googlevideo.com/videoplayback?itag=18";
    /// A variant playlist rather than a content page.
    const HLS: &str =
        "https://manifest.googlevideo.com/api/manifest/hls_playlist/id/123/playlist/index.m3u8";
    /// Shared manifest for two representations.
    const DASH: &str = "https://manifest.googlevideo.com/api/manifest/dash/id/123";

    /// Combined direct file in the extractor's field shape.
    fn combined(url: &str) -> Value {
        json!({"url":url, "protocol":"https", "width":640,"height":360,"fps":30,
            "ext":"mp4","vcodec":"avc1.42001E","acodec":"mp4a.40.2","has_drm":false})
    }

    /// Reject a single item with no usable presentation.
    fn unavailable(data: &Value) {
        assert_eq!(resolve(&data.to_string()), Err(ResolveError::Unavailable));
    }

    /// spec: docs/specs/tv-streams.spec.md#input
    #[test]
    fn checks_encoded_manifest_segments_without_rewriting_signed_values() {
        let signed = HLS.replace("123", "123/mime/video%2Fmp2t/sig/a%2Eb%3D");
        let mut variant = combined(&signed);
        variant["protocol"] = json!("m3u8_native");
        let input = json!({"is_live":true, "formats":[variant]});
        assert_eq!(
            resolve(&input.to_string()).expect("signed HLS").video,
            signed
        );
    }

    /// spec: docs/specs/tv-streams.spec.md#input
    #[test]
    fn rejects_encoded_traversal_in_both_manifest_routes() {
        let mut variant = combined(HLS);
        variant["protocol"] = json!("m3u8_native");
        let mut dash = combined(VIDEO);
        dash["protocol"] = json!("dash");
        for path in [
            "..%2fother",
            "a%2F..%2Fb",
            "a%5c..%5Cb",
            "%252e%252e%252F",
            "%00",
            "%gg",
            "%",
            "%25252f",
        ] {
            variant["url"] = json!(HLS.replace("123", path));
            unavailable(&json!({"formats":[variant]}));
            dash["manifest_url"] = json!(DASH.replace("123", path));
            unavailable(&json!({"formats":[dash]}));
        }
    }

    /// spec: docs/specs/tv-streams.spec.md#selection
    #[test]
    fn accepts_complete_sdr_vp9_labels_and_rejects_hdr_or_partial_fields() {
        let mut row = combined(VIDEO);
        for codec in ["vp09.00.51.08", "vp09.00.51.08.01.01.01.01.00"] {
            row["vcodec"] = json!(codec);
            let input = json!({"formats":[row]});
            assert_eq!(resolve(&input.to_string()).expect("SDR VP9").video, VIDEO);
        }
        for codec in [
            "vp09.00.51.08.01.01.16.01.00",
            "vp09.00.51.08.01",
            "vp09.00.51.08.01.01.01.01.00.01",
            "vp09.00.51.08.03.01.01.01.00",
        ] {
            row["vcodec"] = json!(codec);
            unavailable(&json!({"formats":[row]}));
        }
    }

    /// spec: docs/specs/tv-streams.spec.md#selection
    #[test]
    fn ordinary_audio_beats_mislabeled_or_descriptive_audio() {
        for (note, preference) in [
            ("", -10),
            ("original (descriptive)", 10),
            ("dubbed from original", 5),
        ] {
            let mut alternate = combined(LOW);
            alternate["language_preference"] = json!(preference);
            alternate["format_note"] = json!(note);
            let input = json!({"formats":[alternate, combined(VIDEO)]});
            assert_eq!(
                resolve(&input.to_string()).expect("ordinary audio").video,
                VIDEO
            );
            let fallback = json!({"formats":[alternate]});
            assert_eq!(
                resolve(&fallback.to_string())
                    .expect("alternate audio")
                    .video,
                LOW
            );
        }
    }

    /// spec: docs/specs/tv-streams.spec.md#selection
    #[test]
    fn chooses_direct_original_audio_and_best_compatible_recording() {
        let mut live = combined(HLS);
        live["protocol"] = json!("m3u8_native");
        live["language_preference"] = json!(10);
        let formats = json!({"_type":"video","url":"https://evil.invalid", "formats":[
            live, combined(LOW),
            {"url":AUDIO,"protocol":"https","vcodec":"none","acodec":"opus","language_preference":10,"abr":120.5},
            {"url":VIDEO,"protocol":"https","vcodec":"vp9","acodec":"none","height":2160,"width":3840,"fps":60,"dynamic_range":"SDR","ext":"webm"},
            {"url":LOW,"protocol":"https","vcodec":"none","acodec":"mp4a.40.2","language_preference":5,"abr":300},
            {"url":LOW,"protocol":"https","vcodec":"none","acodec":"opus","format_note":"English (original), DRC","abr":260}
        ]});
        let chosen = resolve(&formats.to_string()).expect("supported direct pair");
        assert_eq!(chosen.video, VIDEO);
        assert_eq!(chosen.audio.as_deref(), Some(AUDIO));
        assert!(!format!("{chosen:?}").contains("secret"));
        assert!(!format!("{chosen:?}").contains("googlevideo"));
    }

    /// spec: docs/specs/tv-streams.spec.md#selection
    #[test]
    fn uses_combined_fallback_without_eligible_audio_and_preserves_first_tie() {
        let mut high = combined(VIDEO);
        high["acodec"] = json!("none");
        high["height"] = json!(1080);
        unavailable(&json!({"formats":[high]}));
        let input = json!({"formats":[high, combined(LOW), combined(VIDEO),
            {"url":"https://bad.invalid/videoplayback","protocol":"https","vcodec":"none","acodec":"opus"}
        ]});
        let result = resolve(&input.to_string()).expect("combined fallback");
        assert_eq!(result.video, LOW);
        assert_eq!(result.audio, None);
    }

    /// spec: docs/specs/tv-streams.spec.md#selection
    #[test]
    fn ranks_height_then_frame_rate_then_bitrate() {
        let mut best = combined(VIDEO);
        best["height"] = json!(1080);
        best["width"] = json!(1920);
        best["fps"] = json!(59.94);
        best["vbr"] = json!(1800.5);
        for (key, lower) in [("height", 720), ("fps", 30), ("vbr", 1800)] {
            let mut other = best.clone();
            other["url"] = json!(LOW);
            other[key] = json!(lower);
            let input = json!({"formats":[other,best]});
            assert_eq!(
                resolve(&input.to_string()).expect("compatible").video,
                VIDEO
            );
        }
    }

    /// spec: docs/specs/tv-streams.spec.md#selection
    #[test]
    fn live_uses_hls_or_one_common_dash_manifest() {
        let mut variant = combined(HLS);
        variant["protocol"] = json!("m3u8_native");
        let input = json!({"live_status":"is_live","formats":[combined(LOW), variant]});
        assert_eq!(resolve(&input.to_string()).expect("live HLS").video, HLS);
        let mut video = combined(VIDEO);
        video["protocol"] = json!("http_dash_segments");
        video["manifest_url"] = json!(DASH);
        video["acodec"] = json!("none");
        let mut audio = json!({"protocol":"http_dash_segments","url":AUDIO,
            "vcodec":"none","acodec":"mp4a.40.2","manifest_url":DASH});
        let input = json!({"is_live":true,"formats":[video, audio]});
        let result = resolve(&input.to_string()).expect("live DASH");
        assert_eq!(result.video, DASH);
        assert_eq!(result.audio, None);
        let protected = json!({"manifest_url": DASH, "has_drm": true});
        unavailable(&json!({"is_live":true,"formats":[video, audio, protected]}));
        audio["manifest_url"] = json!(format!("{DASH}4"));
        unavailable(&json!({"is_live":true,"formats":[video, audio, combined(LOW)]}));
        video["manifest_url"] = json!("https://bad.invalid/api/manifest/dash/id/123");
        video["acodec"] = json!("mp4a.40.2");
        unavailable(&json!({"formats":[video]}));
    }

    /// spec: docs/specs/tv-streams.spec.md#input
    #[test]
    fn rejects_impostors_credentials_ports_and_nonmedia_paths() {
        for url in [
            "http://rr1.googlevideo.com/videoplayback",
            "https://rr1.googlevideo.com.evil.invalid/videoplayback",
            "https://evil.invalid?rr1.googlevideo.com/videoplayback",
            "https://evil.invalid\\@rr1.googlevideo.com/videoplayback",
            "https://user@rr1.googlevideo.com/videoplayback",
            "https://rr1.googlevideo.com:443/videoplayback",
            "https://rr1.googlevideo.com/videoplayback#secret",
            "https://rr1.googlevideo.com/videoplayback?x=\n",
            "https://rr1.googlevideo.com/redirect",
            "https://rr1.googlevideo.com/../videoplayback",
            "https://.googlevideo.com/videoplayback",
        ] {
            unavailable(&json!({"formats":[combined(url)]}));
        }
    }

    /// INV-PRODUCT-001
    /// INV-PLAYBACK-001
    /// spec: docs/specs/tv-streams.spec.md#input
    #[test]
    fn declines_ads_burn_in_or_uncertain_drm_on_video_or_format() {
        for (key, flag) in [
            ("has_drm", json!("maybe")),
            ("has_drm", json!(true)),
            ("burn_in", json!(true)),
            ("is_ad", json!(true)),
            ("has_ads", json!(true)),
            ("adPlacements", json!([{}])),
            ("is_ssai", json!(true)),
        ] {
            let mut input = json!({"formats":[combined(LOW)]});
            input[key] = flag.clone();
            unavailable(&input);
            let mut row = combined(LOW);
            row[key] = flag;
            unavailable(&json!({"formats":[row]}));
        }
    }

    /// spec: docs/specs/tv-streams.spec.md#selection
    #[test]
    fn rejects_incompatible_codecs_and_picture_modes() {
        for (key, value) in [
            ("vcodec", json!("av01.0.08M.08")),
            ("vcodec", json!("vp09.02.51.10")),
            ("vcodec", json!("avc1.malformed")),
            ("acodec", json!("flac")),
            ("height", json!(1081)),
            ("width", json!(1921)),
            ("height", json!(0)),
            ("fps", json!(61)),
            ("dynamic_range", json!("HDR10")),
            ("format_note", json!("DAMAGED")),
        ] {
            let mut row = combined(LOW);
            row[key] = value;
            unavailable(&json!({"formats":[row]}));
        }
    }

    /// spec: docs/specs/tv-streams.spec.md#input
    #[test]
    fn distinguishes_invalid_extraction_from_unavailable_media() {
        for invalid in [
            "{bad",
            "{}",
            r#"{"formats":{} }"#,
            r#"{"formats":[],"_type":"playlist"}"#,
        ] {
            assert_eq!(resolve(invalid), Err(ResolveError::Invalid));
        }
        let oversized = format!(
            "{}{}",
            " ".repeat(8 * 1024 * 1024),
            json!({"formats":[combined(LOW)]})
        );
        assert_eq!(resolve(&oversized), Err(ResolveError::Invalid));
        unavailable(&json!({"formats":[],"url":LOW}));
        unavailable(&json!({"formats":[combined(LOW)],"live_status":"is_upcoming"}));
    }

    /// spec: docs/specs/tv-streams.spec.md#recording-quality-choices
    #[test]
    fn recording_choices_rank_each_height_with_audio_and_drop_unsafe_rows() {
        let uhd = "https://rr1.googlevideo.com/videoplayback?sig=secret-uhd&itag=315";
        let uhd_low_fps = "https://rr1.googlevideo.com/videoplayback?itag=313";
        let fhd_win = "https://rr2.googlevideo.com/videoplayback?sig=secret-1080&itag=248";
        let fhd_tie = "https://rr2.googlevideo.com/videoplayback?itag=248-second";
        let fhd_low_vbr = "https://rr2.googlevideo.com/videoplayback?itag=137";
        let hd_win = "https://rr3.googlevideo.com/videoplayback?itag=247";
        let input = json!({"formats":[
            {"url":"https://rr9.googlevideo.com/videoplayback?itag=bad-drm","protocol":"https","vcodec":"vp9","acodec":"none","height":2160,"width":3840,"fps":60,"vbr":9000,"has_drm":true},
            {"url":uhd_low_fps,"protocol":"https","vcodec":"vp9","acodec":"none","height":2160,"width":3840,"fps":30,"vbr":5000,"ext":"webm"},
            {"url":uhd,"protocol":"https","vcodec":"vp9","acodec":"none","height":2160,"width":3840,"fps":60,"vbr":4000,"ext":"webm"},
            {"url":"https://rr9.googlevideo.com/videoplayback?itag=av1","protocol":"https","vcodec":"av01.0.08M.08","acodec":"none","height":1440,"width":2560,"fps":60,"vbr":8000},
            {"url":"https://rr9.googlevideo.com/videoplayback?itag=hdr","protocol":"https","vcodec":"vp09.02.51.10","acodec":"none","height":1440,"width":2560,"fps":60,"vbr":8000},
            {"url":"https://rr9.googlevideo.com/videoplayback?itag=avc-4k","protocol":"https","vcodec":"avc1.640028","acodec":"none","height":1440,"width":2560,"fps":30,"vbr":8000},
            {"url":"https://rr9.googlevideo.com/videoplayback?itag=ai","protocol":"https","vcodec":"vp9","acodec":"none","height":1080,"width":1920,"fps":60,"vbr":9999,"format_note":"AI-upscaled"},
            {"url":fhd_low_vbr,"protocol":"https","vcodec":"avc1.640028","acodec":"none","height":1080,"width":1920,"fps":60,"vbr":1800,"ext":"mp4"},
            {"url":fhd_win,"protocol":"https","vcodec":"vp9","acodec":"none","height":1080,"width":1920,"fps":60,"vbr":2400,"ext":"webm"},
            {"url":fhd_tie,"protocol":"https","vcodec":"vp9","acodec":"none","height":1080,"width":1920,"fps":60,"vbr":2400,"ext":"webm"},
            {"url":"https://evil.invalid/videoplayback?itag=720","protocol":"https","vcodec":"vp9","acodec":"none","height":720,"width":1280,"fps":60,"vbr":9000},
            {"url":hd_win,"protocol":"https","vcodec":"vp9","acodec":"none","height":720,"width":1280,"fps":30,"vbr":1200,"ext":"webm"},
            combined(LOW),
            {"url":LOW,"protocol":"https","vcodec":"none","acodec":"opus","format_note":"English (original), DRC","abr":260},
            {"url":AUDIO,"protocol":"https","vcodec":"none","acodec":"opus","language_preference":10,"abr":128}
        ]});
        let (default, choices) = select_choices(&input).expect("ranked recording choices");
        assert_eq!(default.video, uhd);
        assert_eq!(default.audio.as_deref(), Some(AUDIO));
        assert!(!default.live);
        let summary: Vec<_> = choices
            .iter()
            .map(|(height, item)| {
                (
                    *height,
                    item.video.as_str(),
                    item.audio.as_deref(),
                    item.live,
                )
            })
            .collect();
        assert_eq!(
            summary,
            vec![
                (2160, uhd, Some(AUDIO), false),
                (1080, fhd_win, Some(AUDIO), false),
                (720, hd_win, Some(AUDIO), false),
                (360, LOW, None, false),
            ]
        );
        assert_eq!(choices.first().map(|(_, item)| item), Some(&default));
        let debug = format!("{default:?} {choices:?}");
        assert!(!debug.contains("secret"));
        assert!(!debug.contains("googlevideo"));
    }

    /// spec: docs/specs/tv-streams.spec.md#recording-quality-choices
    #[test]
    fn recording_choices_include_non_top_default_height_and_skip_lone_video() {
        let mut hls_high = combined(HLS);
        hls_high["protocol"] = json!("m3u8_native");
        hls_high["height"] = json!(1080);
        hls_high["width"] = json!(1920);
        hls_high["language_preference"] = json!(10);
        let mut direct_mid = combined(VIDEO);
        direct_mid["height"] = json!(720);
        direct_mid["width"] = json!(1280);
        direct_mid["language_preference"] = json!(10);
        let mut lone_uhd = combined(LOW);
        lone_uhd["vcodec"] = json!("vp9");
        lone_uhd["acodec"] = json!("none");
        lone_uhd["height"] = json!(2160);
        lone_uhd["width"] = json!(3840);
        let mut dash_blocked = combined(VIDEO);
        dash_blocked["protocol"] = json!("dash");
        dash_blocked["manifest_url"] = json!(DASH);
        dash_blocked["height"] = json!(480);
        dash_blocked["width"] = json!(854);
        let input = json!({"formats":[
            hls_high,
            direct_mid,
            lone_uhd,
            dash_blocked,
            {"manifest_url": DASH, "is_ad": true}
        ]});
        let (default, choices) = select_choices(&input).expect("mixed delivery choices");
        assert_eq!(default.video, VIDEO);
        assert_eq!(default.audio, None);
        let heights: Vec<_> = choices.iter().map(|(height, _)| *height).collect();
        assert_eq!(heights, vec![1080, 720]);
        assert_eq!(
            choices.first().map(|(_, item)| item.video.as_str()),
            Some(HLS)
        );
        assert_eq!(choices.get(1).map(|(_, item)| item), Some(&default));
    }

    /// spec: docs/specs/tv-streams.spec.md#recording-quality-choices
    #[test]
    fn live_selection_leaves_choices_empty() {
        let mut variant = combined(HLS);
        variant["protocol"] = json!("m3u8_native");
        variant["height"] = json!(1080);
        variant["width"] = json!(1920);
        let input = json!({"live_status":"is_live","formats":[combined(LOW), variant]});
        let (default, choices) = select_choices(&input).expect("live choice");
        assert!(default.live);
        assert_eq!(default.video, HLS);
        assert_eq!(choices, Vec::new());
    }

    /// Pin the public `streams` storyboard re-export and its offline validation boundary.
    /// spec: docs/specs/tv-streams.spec.md#recording-seek-previews
    #[test]
    fn streams_exports_recording_with_previews_and_storyboard_methods() {
        /// Tuple returned by `Storyboard::frame`.
        type FrameCoords = Option<(u32, u32, u32, u32)>;
        /// Tuple returned by `streams::recording_with_previews`.
        type PreviewResult = Result<
            (
                super::Resolved,
                Vec<super::CaptionTrack>,
                Vec<(u32, super::Resolved)>,
                Option<super::Storyboard>,
            ),
            ResolveError,
        >;

        let resolve_fn: fn(&str) -> PreviewResult = super::recording_with_previews;
        let _: fn(&super::Storyboard, u64) -> FrameCoords = super::Storyboard::frame;
        let _: fn(&super::Storyboard, u32) -> Result<Vec<u8>, ResolveError> =
            super::Storyboard::sheet;
        assert_eq!(resolve_fn("short").unwrap_err(), ResolveError::Invalid);
    }

    /// Pin the public `streams` recording inventory API, field names and offline ID validation.
    /// spec: docs/specs/tv-streams.spec.md#recording-audio-choices
    #[test]
    fn streams_exports_recording_inventory_and_recording_audio() {
        let inventory_fn: fn(&str) -> Result<super::RecordingInventory, ResolveError> =
            super::recording_inventory;
        assert_eq!(inventory_fn("short").unwrap_err(), ResolveError::Invalid);

        let track = super::RecordingAudio {
            name: "English".into(),
            url: "https://a.googlevideo.com/videoplayback?sig=secret".into(),
        };
        assert_eq!(track.name, "English");
        assert_eq!(
            track.url,
            "https://a.googlevideo.com/videoplayback?sig=secret"
        );
        let debug = format!("{track:?}");
        assert!(!debug.contains("secret"));
        assert!(!debug.contains("googlevideo"));
    }
}
