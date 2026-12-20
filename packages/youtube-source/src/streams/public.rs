//! Separate account and public player requests share only validation and selection.
//! spec: docs/specs/tv-streams.spec.md#public-recording-request

mod audio;
mod captions;
mod storyboard;
mod tv_address;
pub use audio::RecordingAudio;
pub use captions::{CaptionTrack, caption_tracks};
pub use storyboard::Storyboard;

use super::{MAX_BYTES, ResolveError, Resolved, allowed, select, select_choices};
use crate::{Body, Request, VideoId, perform};
use serde_json::{Value, json};
use std::fmt;
use std::time::Duration;

/// Identity paired with the provider's public player protocol.
pub const AGENT: &str = "Mozilla/5.0 (Macintosh; Intel Mac OS X 15_7_3) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/26.0 Safari/605.1.15";
/// Bound each stage even if the viewer has already left.
const TIMEOUT: Duration = Duration::from_secs(5);

/// Resolve a public recording from the playback worker, without scripts or cookies.
///
/// # Errors
/// Returns a redacted failure on invalid input, denial or unavailable media.
/// spec: docs/specs/tv-streams.spec.md#public-recording-request
pub fn recording(id: &str) -> Result<Resolved, ResolveError> {
    presentation(&player_response(id)?, id)
}

/// Resolve playable streams and optional text metadata in a single request sequence.
///
/// # Errors
/// Returns a redacted failure when the recording cannot be played.
/// spec: docs/specs/tv-streams.spec.md#recording-captions
pub fn recording_with_captions(id: &str) -> Result<(Resolved, Vec<CaptionTrack>), ResolveError> {
    let player = player_response(id)?;
    let media = presentation(&player, id)?;
    let tracks = if media.live {
        Vec::new()
    } else {
        captions::inventory(&player, id).unwrap_or_default()
    };
    Ok((media, tracks))
}

/// Default stream, optional recording captions and descending height choices.
type PublicChoices = (Resolved, Vec<CaptionTrack>, Vec<(u32, Resolved)>);

/// Default stream, optional captions, descending height choices and optional seek storyboard.
type PublicPreviews = (
    Resolved,
    Vec<CaptionTrack>,
    Vec<(u32, Resolved)>,
    Option<Storyboard>,
);

/// Resolve the default presentation, optional captions and descending distinct recording
/// height choices from a single matched public player response.
///
/// Recordings include the default presentation's height with each height ranked by the
/// normal stream selector; live broadcasts return empty captions and empty choices.
///
/// # Errors
/// Returns a redacted failure when the recording cannot be played.
/// spec: docs/specs/tv-streams.spec.md#recording-quality-choices
#[expect(
    clippy::type_complexity,
    reason = "public tuple signature is fixed by the recording_choices contract"
)]
pub fn recording_choices(
    id: &str,
) -> Result<(Resolved, Vec<CaptionTrack>, Vec<(u32, Resolved)>), ResolveError> {
    resolve_public_choices(&player_response(id)?, id)
}

/// Resolve the default presentation, optional captions, descending recording height
/// choices and an optional seek storyboard from a single matched public player response.
///
/// Missing or malformed storyboard metadata yields `None` without affecting playback.
/// Live broadcasts return empty captions, empty choices and `None` for previews.
///
/// # Errors
/// Returns a redacted failure when the recording cannot be played.
/// spec: docs/specs/tv-streams.spec.md#recording-seek-previews
#[expect(
    clippy::type_complexity,
    reason = "public tuple signature is fixed by the recording_with_previews contract"
)]
pub fn recording_with_previews(
    id: &str,
) -> Result<
    (
        Resolved,
        Vec<CaptionTrack>,
        Vec<(u32, Resolved)>,
        Option<Storyboard>,
    ),
    ResolveError,
> {
    resolve_public_previews(&player_response(id)?, id)
}

/// Single-response public playback inventory for a recording or live broadcast.
///
/// Signed endpoints inside fields are redacted from [`fmt::Debug`].
/// spec: docs/specs/tv-streams.spec.md#recording-audio-choices
pub struct RecordingInventory {
    /// Match the user agent that requested these signed media addresses.
    pub agent: &'static str,
    /// Default compatible stream presentation.
    pub presentation: Resolved,
    /// Optional separate recording caption tracks.
    pub captions: Vec<CaptionTrack>,
    /// Descending distinct recording quality choices, empty for live broadcasts.
    pub choices: Vec<(u32, Resolved)>,
    /// Optional seek preview storyboard for recordings, `None` for live broadcasts.
    pub storyboard: Option<Storyboard>,
    /// Safe direct recording audio alternatives with the default track first, empty when
    /// fewer than two distinct validated tracks exist or for live broadcasts.
    pub audio: Vec<RecordingAudio>,
}

impl fmt::Debug for RecordingInventory {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RecordingInventory").finish_non_exhaustive()
    }
}

/// Resolve the default presentation, captions, quality choices, optional seek storyboard
/// and safe direct recording audio choices from a single matched public player response.
///
/// Missing or malformed optional metadata degrades to empty or `None` without affecting
/// playback. Live broadcasts return empty captions, quality choices, audio choices and
/// `None` for previews.
///
/// # Errors
/// Returns a redacted failure when the recording cannot be played.
/// spec: docs/specs/tv-streams.spec.md#recording-audio-choices
pub fn recording_inventory(id: &str) -> Result<RecordingInventory, ResolveError> {
    resolve_public_inventory(&player_response(id)?, id)
}

/// Fetch a matched public player response without using an account credential.
pub(crate) fn player_response(id: &str) -> Result<Value, ResolveError> {
    if id.len() != 11 || VideoId::try_from(id).is_err() {
        return Err(ResolveError::Invalid);
    }
    let context =
        br#"{"context":{"client":{"clientName":"VISIONOS","clientVersion":"1.02","hl":"en"}}}"#;
    let body = fetch(
        "https://www.youtube.com/youtubei/v1/visitor_id",
        Some(Body::Json(context)),
    )?;
    let response: Value = serde_json::from_slice(&body).map_err(|_| ResolveError::Invalid)?;
    visitor_player(id, visitor(&response)?)
}

/// Request direct formats for the current visitor without a bearer.
fn visitor_player(id: &str, visitor: &str) -> Result<Value, ResolveError> {
    let request = json!({
        "videoId":id,
        "context":{"client":{
            "clientName":"VISIONOS","clientVersion":"1.02","deviceMake":"Apple",
            "deviceModel":"RealityDevice17,1","userAgent":AGENT,"osName":"visionOS",
            "osVersion":"26.5.23O471","visitorData":visitor,"hl":"en",
            "timeZone":"UTC","utcOffsetMinutes":0
        }},
        "playbackContext":{"contentPlaybackContext":{"html5Preference":"HTML5_PREF_WANTS"}}
    });
    let request = request.to_string();
    let body = fetch(
        "https://www.youtube.com/youtubei/v1/player",
        Some(Body::Json(request.as_bytes())),
    )?;
    let player: Value = serde_json::from_slice(&body).map_err(|_| ResolveError::Invalid)?;
    if player
        .pointer("/videoDetails/videoId")
        .and_then(Value::as_str)
        != Some(id)
        || player
            .pointer("/playabilityStatus/status")
            .and_then(Value::as_str)
            != Some("OK")
        || !allowed(&player)
    {
        return Err(ResolveError::Unavailable);
    }
    Ok(player)
}

/// Independently validated outputs of a single signed TV player request.
/// spec: docs/specs/youtube-source.spec.md#playback-history
#[derive(Debug)]
pub struct RecordingStart {
    /// No invalid tracking metadata can prevent playback.
    pub inventory: Result<RecordingInventory, ResolveError>,
    /// A read alone never reports a view.
    pub history: Option<(crate::PlaybackSession, Duration)>,
}

/// Resolve for the connected viewer using the TV client, independently of watch reporting.
/// spec: docs/specs/tv-streams.spec.md#public-recording-request
///
/// # Errors
/// Rejects access denial, mismatched titles and incompatible presentations.
pub fn account_inventory(
    id: &VideoId,
    token: &crate::AccessToken,
    nonce: crate::PlaybackNonce,
) -> Result<RecordingStart, ResolveError> {
    if id.as_str().len() != 11 {
        return Err(ResolveError::Invalid);
    }
    let request = crate::tv::history_context(id, tv_address::TIMESTAMP).to_string();
    let body = read_response(perform(&Request {
        endpoint: "https://www.youtube.com/youtubei/v1/player?prettyPrint=false",
        body: Some(Body::Json(request.as_bytes())),
        bearer: Some(&token.bearer),
        page: token.page.as_deref(),
        user_agent: Some(crate::tv::HISTORY_AGENT),
        timeout: TIMEOUT,
        limit: MAX_BYTES,
    }))?;
    let player: Value = serde_json::from_slice(&body).map_err(|_| ResolveError::Invalid)?;
    Ok(signed_start(player, id, nonce))
}

/// A missing tracking field must not invalidate an otherwise playable recording.
fn signed_start(mut player: Value, id: &VideoId, nonce: crate::PlaybackNonce) -> RecordingStart {
    let history = crate::tv::recording_session(id, nonce, &player)
        .ok()
        .map(|session| {
            (
                session,
                crate::tv::recording_start(&player).unwrap_or_default(),
            )
        });
    if player.pointer("/videoDetails/isLive") != Some(&Value::Bool(true))
        && let Some(rows) = player
            .pointer_mut("/streamingData/adaptiveFormats")
            .and_then(Value::as_array_mut)
    {
        for row in rows {
            if let Some(Value::String(url)) = row.get_mut("url")
                && !tv_address::complete(url)
            {
                *row = Value::Null;
            }
        }
    }
    let inventory = resolve_public_inventory(&player, id.as_str()).map(|mut plan| {
        plan.agent = crate::tv::HISTORY_AGENT;
        plan
    });
    RecordingStart { inventory, history }
}

/// No bearer or user-supplied origin can reach this transport.
fn fetch(endpoint: &str, body: Option<Body<'_>>) -> Result<Vec<u8>, ResolveError> {
    read_response(perform(&Request {
        endpoint,
        body,
        bearer: None,
        page: None,
        user_agent: Some(AGENT),
        timeout: TIMEOUT,
        limit: MAX_BYTES,
    }))
}

/// Classify only temporary network and service failures for the host retry budget.
fn read_response(
    result: Result<crate::Response, crate::SourceError>,
) -> Result<Vec<u8>, ResolveError> {
    match result {
        Ok(response) if response.status == 200 => Ok(response.body),
        Err(crate::SourceError::Transport)
        | Ok(crate::Response {
            status: 408 | 500 | 502..=504,
            ..
        }) => Err(ResolveError::Temporary),
        _ => Err(ResolveError::Unavailable),
    }
}

/// Read only the visitor context returned by the dedicated endpoint.
fn visitor(response: &Value) -> Result<&str, ResolveError> {
    response
        .pointer("/responseContext/visitorData")
        .and_then(Value::as_str)
        .filter(|value| {
            (1..=1024).contains(&value.len())
                && value
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_%=-.".contains(&b))
        })
        .ok_or(ResolveError::Invalid)
}

/// Validated public player media before stream selection.
enum PublicMedia {
    /// Verified live HLS master presentation.
    Live(Resolved),
    /// Normalized adaptive formats for a recording.
    Recording(Value),
}

/// Match the actual player response and normalize recording formats.
fn prepare(player: &Value, id: &str) -> Result<PublicMedia, ResolveError> {
    let details = &player["videoDetails"];
    let data = &player["streamingData"];
    if player
        .pointer("/playabilityStatus/status")
        .and_then(Value::as_str)
        != Some("OK")
        || details["videoId"] != id
        || details["isUpcoming"] == true
        || (player.pointer("/microformat/playerMicroformatRenderer/liveBroadcastDetails/isLiveNow")
            == Some(&Value::Bool(false))
            && details["isLive"] == true)
        || !allowed(player)
        || !allowed(data)
    {
        return Err(ResolveError::Unavailable);
    }
    if details["isLive"] == true {
        return live_master(data).map(PublicMedia::Live);
    }
    let rows = data["adaptiveFormats"]
        .as_array()
        .ok_or(ResolveError::Unavailable)?;
    let formats: Vec<_> = rows.iter().filter_map(normalize).collect();
    Ok(PublicMedia::Recording(json!({"formats":formats})))
}

/// Match the actual player response before interpreting formats.
fn presentation(player: &Value, id: &str) -> Result<Resolved, ResolveError> {
    match prepare(player, id)? {
        PublicMedia::Live(media) => Ok(media),
        PublicMedia::Recording(formats) => select(&formats),
    }
}

/// Match the actual player response and return the default plus recording height choices.
/// spec: docs/specs/tv-streams.spec.md#recording-quality-choices
fn presentation_choices(
    player: &Value,
    id: &str,
) -> Result<(Resolved, Vec<(u32, Resolved)>), ResolveError> {
    match prepare(player, id)? {
        PublicMedia::Live(media) => Ok((media, Vec::new())),
        PublicMedia::Recording(formats) => select_choices(&formats),
    }
}

/// Resolve the default presentation, optional captions and recording choices from one response.
/// spec: docs/specs/tv-streams.spec.md#recording-quality-choices
fn resolve_public_choices(player: &Value, id: &str) -> Result<PublicChoices, ResolveError> {
    let (media, choices) = presentation_choices(player, id)?;
    let tracks = if media.live {
        Vec::new()
    } else {
        captions::inventory(player, id).unwrap_or_default()
    };
    Ok((media, tracks, choices))
}

/// Resolve default playback, captions, choices and optional storyboard from one response.
/// spec: docs/specs/tv-streams.spec.md#recording-seek-previews
fn resolve_public_previews(player: &Value, id: &str) -> Result<PublicPreviews, ResolveError> {
    let (media, tracks, choices) = resolve_public_choices(player, id)?;
    let previews = if media.live {
        None
    } else {
        storyboard::discover(player, id)
    };
    Ok((media, tracks, choices, previews))
}

/// Resolve default playback, captions, choices, storyboard and audio alternatives from one response.
/// spec: docs/specs/tv-streams.spec.md#recording-audio-choices
fn resolve_public_inventory(player: &Value, id: &str) -> Result<RecordingInventory, ResolveError> {
    let (presentation, captions, choices, storyboard) = resolve_public_previews(player, id)?;
    let audio = if presentation.live {
        Vec::new()
    } else {
        audio::discover(player, id, presentation.audio.as_deref())
    };
    Ok(RecordingInventory {
        agent: AGENT,
        presentation,
        captions,
        choices,
        storyboard,
        audio,
    })
}

/// Keep separate audio groups together with their video variants in the native HLS parser.
/// spec: docs/specs/tv-streams.spec.md#live-broadcasts
fn live_master(data: &Value) -> Result<Resolved, ResolveError> {
    let row = json!({"url":data["hlsManifestUrl"], "protocol":"m3u8"});
    let Some((super::Delivery::Hls, url)) = super::endpoint(&row, true) else {
        return Err(ResolveError::Unavailable);
    };
    Ok(Resolved {
        video: url.to_owned(),
        audio: None,
        live: true,
    })
}

/// Only direct adaptive audio and video are eligible. Leave signed queries untouched.
fn normalize(row: &Value) -> Option<Value> {
    if !allowed(row)
        || !row["drmTrackType"].is_null()
        || !row["signatureCipher"].is_null()
        || !row["cipher"].is_null()
    {
        return None;
    }
    let (kind, codec) = row["mimeType"].as_str()?.split_once("; codecs=\"")?;
    let codec = codec.strip_suffix('"')?;
    let (media, ext) = kind.split_once('/')?;
    let (video, audio) = match media {
        "video" => (codec, "none"),
        "audio" => ("none", codec),
        _ => return None,
    };
    let track = &row["audioTrack"];
    let preference = if track["id"].as_str().is_some_and(|id| id.ends_with(".4")) {
        10
    } else if track["audioIsDefault"] == true {
        5
    } else {
        0
    };
    let transfer = row
        .pointer("/colorInfo/transferCharacteristics")
        .and_then(Value::as_str);
    if !matches!(
        transfer,
        None | Some("COLOR_TRANSFER_CHARACTERISTICS_BT709")
    ) {
        return None;
    }
    Some(
        json!({"url":row["url"].as_str()?,"protocol":"https","ext":ext,
        "vcodec":video,"acodec":audio,"height":row["height"],"width":row["width"],
        "fps":row["fps"],"tbr":row["bitrate"],"language_preference":preference,
        "format_note":if row["isDrc"] == true {"DRC"} else {""}}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Tracking and approved streams are independent even though they share one read.
    #[test]
    fn signed_playback_survives_missing_history_and_checks_identity() {
        let video = VideoId::try_from("ABCDEFGHIJK").unwrap();
        let mut player = json!({"playabilityStatus":{"status":"OK"},"videoDetails":{"videoId":video.as_str()},
        "streamingData":{"adaptiveFormats":[
            {"url":"https://a.googlevideo.com/videoplayback?n=abcdefghijklmnop","width":1920,"height":1080,"mimeType":"video/webm; codecs=\"vp9\""},
            {"url":"https://b.googlevideo.com/videoplayback?n=abcdefghijklmnop","mimeType":"audio/webm; codecs=\"opus\""}
        ]}});
        let start = signed_start(
            player.clone(),
            &video,
            crate::PlaybackNonce::from_seed([1; 12]),
        );
        assert!(start.history.is_none());
        let plan = start.inventory.unwrap();
        assert_eq!(plan.agent, crate::tv::HISTORY_AGENT);
        assert!(plan.presentation.video.ends_with("?n=ho_PyIK6XTMxu5"));
        assert!(
            plan.presentation
                .audio
                .is_some_and(|url| url.ends_with("?n=ho_PyIK6XTMxu5"))
        );
        player["videoDetails"]["videoId"] = json!("KJIHGFEDCBA");
        let mismatch = signed_start(player, &video, crate::PlaybackNonce::from_seed([1; 12]));
        assert!(mismatch.history.is_none());
        assert!(mismatch.inventory.is_err());
    }

    /// No cross-title, credentialed, ad or ciphertext fallback.
    #[test]
    fn requires_matched_public_tracks() {
        let mut player = json!({"playabilityStatus":{"status":"OK"},"videoDetails":{"videoId":"example"},
        "streamingData":{"adaptiveFormats":[
            {"url":"https://a.googlevideo.com/videoplayback?v","width":1920,"height":1080,"mimeType":"video/webm; codecs=\"vp9\""},
            {"url":"https://b.googlevideo.com/videoplayback?a","mimeType":"audio/webm; codecs=\"opus\""}
        ]}});
        assert!(presentation(&player, "example").is_ok_and(|p| p.audio.is_some()));
        assert!(presentation(&player, "other").is_err());
        player["adPlacements"] = json!([{}]);
        assert!(presentation(&player, "example").is_err());
        player["adPlacements"] = Value::Null;
        player["streamingData"]["adaptiveFormats"][0]["signatureCipher"] = json!("cipher");
        assert!(presentation(&player, "example").is_err());
    }

    /// A live response must never fall back to a progressive or foreign URL.
    #[test]
    fn live_requires_verified_manifest() {
        let path = "https://manifest.googlevideo.com/api/manifest/hls_variant/a/index.m3u8";
        let mut player = json!({"videoDetails":{"videoId":"abc","isLive":true},
            "playabilityStatus":{"status":"OK"},"streamingData":{"hlsManifestUrl":path}});
        assert!(
            presentation(&player, "abc")
                .is_ok_and(|p| p.live && p.video == path && p.audio.is_none())
        );
        assert!(presentation(&player, "wrong").is_err());
        for url in [
            json!("https://a.googlevideo.com/videoplayback"),
            json!("https://example.org/api/manifest/hls_variant/a/index.m3u8"),
            Value::Null,
        ] {
            player["streamingData"]["hlsManifestUrl"] = url;
            assert!(presentation(&player, "abc").is_err());
        }
        player["streamingData"]["hlsManifestUrl"] = json!(path);
        player["videoDetails"]["isUpcoming"] = json!(true);
        assert!(presentation(&player, "abc").is_err());
        player["videoDetails"]["isUpcoming"] = json!(false);
        player["adSlots"] = json!([{}]);
        assert!(presentation(&player, "abc").is_err());
    }

    /// Only transient reads consume the host's limited retry budget.
    #[test]
    fn distinguishes_temporary_service_failures_from_denials() {
        let status = |status| {
            read_response(Ok(crate::Response {
                status,
                content_type: None,
                body: vec![],
            }))
        };
        for code in [408, 500, 502, 503, 504] {
            assert_eq!(status(code), Err(ResolveError::Temporary));
        }
        for code in [301, 400, 401, 403, 404, 429, 501] {
            assert_eq!(status(code), Err(ResolveError::Unavailable));
        }
        assert_eq!(
            read_response(Err(crate::SourceError::Transport)),
            Err(ResolveError::Temporary)
        );
        assert_eq!(
            read_response(Err(crate::SourceError::InvalidResponse)),
            Err(ResolveError::Unavailable)
        );
    }

    /// Visitor metadata cannot inject syntax or exceed the field limit.
    #[test]
    fn bounds_context() {
        let good = json!({"responseContext":{"visitorData":"abc%3D"}});
        assert_eq!(visitor(&good), Ok("abc%3D"));
        for value in [json!("a b"), json!("a".repeat(1025)), Value::Null] {
            assert!(visitor(&json!({"responseContext":{"visitorData":value}})).is_err());
        }
        assert!(visitor(&json!({"visitorData":"abc"})).is_err());
    }

    /// Invalid video identifiers fail locally before any network request.
    /// spec: docs/specs/tv-streams.spec.md#recording-quality-choices
    #[test]
    fn recording_choices_rejects_invalid_video_id_offline() {
        assert_eq!(
            recording_choices("short").unwrap_err(),
            ResolveError::Invalid
        );
        assert_eq!(
            recording_choices("bad/videoId").unwrap_err(),
            ResolveError::Invalid
        );
    }

    /// Public recordings return descending distinct height choices with paired audio,
    /// captions and full security/codec filtering from the single player response.
    /// spec: docs/specs/tv-streams.spec.md#recording-quality-choices
    #[test]
    fn public_recording_choices_rank_heights_pair_audio_and_filter_unsafe_rows() {
        let id = "ABCDEFGHIJK";
        let uhd = "https://a.googlevideo.com/videoplayback?sig=secret-uhd&itag=315";
        let fhd_win = "https://a.googlevideo.com/videoplayback?sig=secret-1080&itag=248";
        let fhd_tie = "https://a.googlevideo.com/videoplayback?itag=248-tie";
        let hd_win = "https://a.googlevideo.com/videoplayback?itag=247";
        let audio_orig = "https://b.googlevideo.com/videoplayback?sig=secret-audio&itag=251";
        let audio_drc = "https://b.googlevideo.com/videoplayback?itag=251-drc";
        let audio_default = "https://b.googlevideo.com/videoplayback?itag=140";
        let caption_url = "https://www.youtube.com/api/timedtext?v=ABCDEFGHIJK&lang=en";
        let player = json!({
            "playabilityStatus": {"status": "OK"},
            "videoDetails": {"videoId": id},
            "captions": {
                "playerCaptionsTracklistRenderer": {
                    "captionTracks": [
                        {"vssId": ".en", "languageCode": "en", "name": {"simpleText": "English"}, "baseUrl": caption_url}
                    ]
                }
            },
            "streamingData": {
                "adaptiveFormats": [
                    {"url": "https://a.googlevideo.com/videoplayback?itag=cipher", "width": 3840, "height": 2160, "fps": 60, "bitrate": 9000, "mimeType": "video/webm; codecs=\"vp9\"", "signatureCipher": "cipher"},
                    {"url": "https://a.googlevideo.com/videoplayback?itag=drm", "width": 3840, "height": 2160, "fps": 60, "bitrate": 9000, "mimeType": "video/webm; codecs=\"vp9\"", "drmTrackType": "WIDEVINE"},
                    {"url": "https://a.googlevideo.com/videoplayback?itag=hdr", "width": 3840, "height": 2160, "fps": 60, "bitrate": 9000, "mimeType": "video/webm; codecs=\"vp9\"", "colorInfo": {"transferCharacteristics": "COLOR_TRANSFER_CHARACTERISTICS_SMPTEST2084"}},
                    {"url": uhd, "width": 3840, "height": 2160, "fps": 30, "bitrate": 4500, "mimeType": "video/webm; codecs=\"vp9\"", "colorInfo": {"transferCharacteristics": "COLOR_TRANSFER_CHARACTERISTICS_BT709"}},
                    {"url": "https://a.googlevideo.com/videoplayback?itag=av1", "width": 2560, "height": 1440, "fps": 60, "bitrate": 7000, "mimeType": "video/mp4; codecs=\"av01.0.08M.08\""},
                    {"url": "https://a.googlevideo.com/videoplayback?itag=1080-low", "width": 1920, "height": 1080, "fps": 30, "bitrate": 2000, "mimeType": "video/mp4; codecs=\"avc1.640028\""},
                    {"url": fhd_win, "width": 1920, "height": 1080, "fps": 60, "bitrate": 2500, "mimeType": "video/webm; codecs=\"vp9\""},
                    {"url": fhd_tie, "width": 1920, "height": 1080, "fps": 60, "bitrate": 2500, "mimeType": "video/webm; codecs=\"vp9\""},
                    {"url": "https://evil.invalid/videoplayback?itag=720-evil", "width": 1280, "height": 720, "fps": 60, "bitrate": 9000, "mimeType": "video/webm; codecs=\"vp9\""},
                    {"url": hd_win, "width": 1280, "height": 720, "fps": 30, "bitrate": 1200, "mimeType": "video/mp4; codecs=\"avc1.4d401f\""},
                    {"url": audio_drc, "bitrate": 260, "isDrc": true, "audioTrack": {"id": "en.4"}, "mimeType": "audio/webm; codecs=\"opus\""},
                    {"url": audio_default, "bitrate": 320, "audioTrack": {"audioIsDefault": true}, "mimeType": "audio/mp4; codecs=\"mp4a.40.2\""},
                    {"url": audio_orig, "bitrate": 128, "audioTrack": {"id": "en.4"}, "mimeType": "audio/webm; codecs=\"opus\""}
                ]
            }
        });
        let (default, captions, choices) =
            resolve_public_choices(&player, id).expect("public recording choices");
        assert_eq!(default, presentation(&player, id).expect("default match"));
        assert_eq!(default.video, uhd);
        assert_eq!(default.audio.as_deref(), Some(audio_orig));
        assert!(!default.live);
        assert_eq!(captions.len(), 1);
        assert_eq!(captions.first().map(CaptionTrack::id), Some(".en"));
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
                (2160, uhd, Some(audio_orig), false),
                (1080, fhd_win, Some(audio_orig), false),
                (720, hd_win, Some(audio_orig), false),
            ]
        );
        assert_eq!(choices.first().map(|(_, item)| item), Some(&default));
        let debug = format!("{default:?} {captions:?} {choices:?}");
        assert!(!debug.contains("secret"));
        assert!(!debug.contains("googlevideo"));
        assert!(!debug.contains("timedtext"));
    }

    /// Invalid captions do not block recording quality choices, and excluded responses fail.
    /// spec: docs/specs/tv-streams.spec.md#recording-quality-choices
    #[test]
    fn public_recording_choices_survive_bad_captions_and_enforce_exclusions() {
        let id = "ABCDEFGHIJK";
        let mut player = json!({
            "playabilityStatus": {"status": "OK"},
            "videoDetails": {"videoId": id},
            "captions": {"playerCaptionsTracklistRenderer": {"captionTracks": "bad"}},
            "streamingData": {
                "adaptiveFormats": [
                    {"url": "https://a.googlevideo.com/videoplayback?v720", "width": 1280, "height": 720, "mimeType": "video/webm; codecs=\"vp9\""},
                    {"url": "https://b.googlevideo.com/videoplayback?a", "mimeType": "audio/webm; codecs=\"opus\""}
                ]
            }
        });
        let (default, captions, choices) =
            resolve_public_choices(&player, id).expect("recording without valid captions");
        assert!(captions.is_empty());
        assert_eq!(choices, vec![(720, default)]);
        assert_eq!(
            resolve_public_choices(&player, "ZYXWVUTSRQP").unwrap_err(),
            ResolveError::Unavailable
        );
        player["adPlacements"] = json!([{}]);
        assert_eq!(
            resolve_public_choices(&player, id).unwrap_err(),
            ResolveError::Unavailable
        );
        player["adPlacements"] = Value::Null;
        player["streamingData"]["adaptiveFormats"] = json!([
            {"url": "https://a.googlevideo.com/videoplayback?v720", "width": 1280, "height": 720, "mimeType": "video/webm; codecs=\"vp9\""}
        ]);
        assert_eq!(
            resolve_public_choices(&player, id).unwrap_err(),
            ResolveError::Unavailable
        );
    }

    /// Live responses keep both captions and quality choices empty without altering live selection.
    /// spec: docs/specs/tv-streams.spec.md#recording-quality-choices
    #[test]
    fn public_live_keeps_choices_and_captions_empty() {
        let id = "ABCDEFGHIJK";
        let path = "https://manifest.googlevideo.com/api/manifest/hls_variant/a/index.m3u8";
        let player = json!({
            "videoDetails": {"videoId": id, "isLive": true},
            "playabilityStatus": {"status": "OK"},
            "captions": {
                "playerCaptionsTracklistRenderer": {
                    "captionTracks": [
                        {"vssId": ".en", "languageCode": "en", "baseUrl": "https://www.youtube.com/api/timedtext?v=ABCDEFGHIJK&lang=en"}
                    ]
                }
            },
            "streamingData": {
                "hlsManifestUrl": path,
                "adaptiveFormats": [
                    {"url": "https://a.googlevideo.com/videoplayback?v", "width": 1920, "height": 1080, "mimeType": "video/webm; codecs=\"vp9\""},
                    {"url": "https://b.googlevideo.com/videoplayback?a", "mimeType": "audio/webm; codecs=\"opus\""}
                ]
            }
        });
        let (default, captions, choices) =
            resolve_public_choices(&player, id).expect("live broadcast");
        assert!(default.live);
        assert_eq!(default.video, path);
        assert_eq!(default.audio, None);
        assert!(captions.is_empty());
        assert_eq!(choices, Vec::new());
    }

    /// Invalid video identifiers fail locally before any network request.
    /// spec: docs/specs/tv-streams.spec.md#recording-seek-previews
    #[test]
    fn recording_with_previews_rejects_invalid_video_id_offline() {
        assert_eq!(
            recording_with_previews("short").unwrap_err(),
            ResolveError::Invalid
        );
        assert_eq!(
            recording_with_previews("bad/videoId").unwrap_err(),
            ResolveError::Invalid
        );
    }

    /// Single-response resolution returns streams, captions, quality choices and seek previews,
    /// while missing or malformed storyboard specs and live broadcasts never break playback.
    /// spec: docs/specs/tv-streams.spec.md#recording-seek-previews
    #[test]
    fn public_recording_with_previews_returns_storyboard_and_degrades_safely() {
        let id = "ABCDEFGHIJK";
        let spec = format!(
            "https://i.ytimg.com/sb/{id}/storyboard3_L$L/$N.jpg?sqp=secret-sqp\
             |48#27#100#10#10#0#default#rs$secret0\
             |160#90#50#5#5#2000#M$M#rs$secret2"
        );
        let mut player = json!({
            "playabilityStatus": {"status": "OK"},
            "videoDetails": {"videoId": id, "lengthSeconds": "100"},
            "storyboards": {"playerStoryboardSpecRenderer": {"spec": spec}},
            "captions": {
                "playerCaptionsTracklistRenderer": {
                    "captionTracks": [
                        {"vssId": ".en", "languageCode": "en", "baseUrl": "https://www.youtube.com/api/timedtext?v=ABCDEFGHIJK&lang=en"}
                    ]
                }
            },
            "streamingData": {
                "adaptiveFormats": [
                    {"url": "https://a.googlevideo.com/videoplayback?v1080", "width": 1920, "height": 1080, "mimeType": "video/webm; codecs=\"vp9\""},
                    {"url": "https://b.googlevideo.com/videoplayback?a", "mimeType": "audio/webm; codecs=\"opus\""}
                ]
            }
        });

        let (default, captions, choices, previews) =
            resolve_public_previews(&player, id).expect("recording with previews");
        assert!(!default.live);
        assert_eq!(captions.len(), 1);
        assert_eq!(choices.len(), 1);
        let sb = previews.expect("parsed storyboard");
        assert_eq!(sb.frame(0), Some((0, 0, 5, 5)));
        assert_eq!(sb.frame(50_000), Some((1, 0, 5, 5)));
        assert_eq!(sb.frame(100_000), None);
        assert_eq!(sb.sheet(2), Err(ResolveError::Invalid));
        let debug = format!("{sb:?}");
        assert!(!debug.contains("secret"));
        assert!(!debug.contains("ytimg"));

        // Malformed storyboard must not break playback.
        player["storyboards"]["playerStoryboardSpecRenderer"]["spec"] = json!(
            "https://evil.invalid/sb/ABCDEFGHIJK/storyboard3_L$L/$N.jpg|160#90#50#5#5#2000#M$M#sig"
        );
        let (media_bad, _, _, previews_bad) =
            resolve_public_previews(&player, id).expect("playback survives malformed storyboard");
        assert_eq!(media_bad, default);
        assert!(previews_bad.is_none());

        // Missing storyboard must not break playback.
        player["storyboards"] = Value::Null;
        let (media_missing, _, _, previews_missing) =
            resolve_public_previews(&player, id).expect("playback survives missing storyboard");
        assert_eq!(media_missing, default);
        assert!(previews_missing.is_none());

        // Live broadcasts omit storyboards without breaking live playback.
        let live_path = "https://manifest.googlevideo.com/api/manifest/hls_variant/a/index.m3u8";
        let live = json!({
            "playabilityStatus": {"status": "OK"},
            "videoDetails": {"videoId": id, "isLive": true},
            "storyboards": {
                "playerStoryboardSpecRenderer": {"spec": spec},
                "playerLiveStoryboardSpecRenderer": {
                    "spec": format!("https://i.ytimg.com/sb/{id}/storyboard_live_90_3x3_b1/M$M.jpg?rs=sig#159#90#3#3")
                }
            },
            "streamingData": {"hlsManifestUrl": live_path}
        });
        let (live_media, live_captions, live_choices, live_previews) =
            resolve_public_previews(&live, id).expect("live playback succeeds without storyboard");
        assert!(live_media.live);
        assert_eq!(live_media.video, live_path);
        assert!(live_captions.is_empty());
        assert_eq!(live_choices, Vec::new());
        assert!(live_previews.is_none());
    }

    /// Invalid video identifiers fail locally before any network request.
    /// spec: docs/specs/tv-streams.spec.md#recording-audio-choices
    #[test]
    fn recording_inventory_rejects_invalid_video_id_offline() {
        assert_eq!(
            recording_inventory("short").unwrap_err(),
            ResolveError::Invalid
        );
        assert_eq!(
            recording_inventory("bad/videoId").unwrap_err(),
            ResolveError::Invalid
        );
    }

    /// Single-response inventory exposes safe direct audio choices with the default track first,
    /// preserves existing stream/caption/preview selection and keeps live broadcasts empty.
    /// spec: docs/specs/tv-streams.spec.md#recording-audio-choices
    #[test]
    fn public_recording_inventory_exposes_audio_choices_and_keeps_live_empty() {
        let id = "ABCDEFGHIJK";
        let video = "https://a.googlevideo.com/videoplayback?sig=secret-v&itag=248";
        let english_dub = "https://b.googlevideo.com/videoplayback?sig=secret-en&itag=251";
        let orig_ru = "https://b.googlevideo.com/videoplayback?sig=secret-ru&itag=251";
        let orig_ru_drc = "https://b.googlevideo.com/videoplayback?itag=251-drc";
        let spanish_dub = "https://b.googlevideo.com/videoplayback?sig=secret-es&itag=140";
        let spec = format!(
            "https://i.ytimg.com/sb/{id}/storyboard3_L$L/$N.jpg?sqp=secret-sqp\
             |160#90#50#5#5#2000#M$M#rs$secret2"
        );
        let player = json!({
            "playabilityStatus": {"status": "OK"},
            "videoDetails": {"videoId": id, "lengthSeconds": "100"},
            "storyboards": {"playerStoryboardSpecRenderer": {"spec": spec}},
            "captions": {
                "playerCaptionsTracklistRenderer": {
                    "captionTracks": [
                        {"vssId": ".en", "languageCode": "en", "baseUrl": "https://www.youtube.com/api/timedtext?v=ABCDEFGHIJK&lang=en"}
                    ]
                }
            },
            "streamingData": {
                "adaptiveFormats": [
                    {"url": video, "width": 1920, "height": 1080, "fps": 60, "bitrate": 2500, "mimeType": "video/webm; codecs=\"vp9\""},
                    {"url": english_dub, "bitrate": 160, "mimeType": "audio/webm; codecs=\"opus\"",
                     "audioTrack": {"id": "en-US.10", "displayName": "English (US)", "audioIsDefault": true, "isAutoDubbed": true}},
                    {"url": orig_ru_drc, "bitrate": 260, "isDrc": true, "mimeType": "audio/webm; codecs=\"opus\"",
                     "audioTrack": {"id": "ru.4", "displayName": "Russian original", "audioIsDefault": false}},
                    {"url": orig_ru, "bitrate": 128, "mimeType": "audio/webm; codecs=\"opus\"",
                     "audioTrack": {"id": "ru.4", "displayName": "Russian original", "audioIsDefault": false}},
                    {"url": spanish_dub, "bitrate": 128, "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"",
                     "audioTrack": {"id": "es.10", "audioIsDefault": false}}
                ]
            }
        });

        let inv = resolve_public_inventory(&player, id).expect("recording inventory");
        let (prev_media, prev_captions, prev_choices, prev_sb) =
            resolve_public_previews(&player, id).expect("existing preview contract unchanged");
        assert_eq!(inv.presentation, prev_media);
        assert_eq!(inv.captions.len(), prev_captions.len());
        assert_eq!(inv.choices, prev_choices);
        assert_eq!(inv.storyboard.is_some(), prev_sb.is_some());
        assert_eq!(inv.presentation.audio.as_deref(), Some(orig_ru));
        assert_eq!(
            inv.audio,
            vec![
                RecordingAudio {
                    name: "Russian original".into(),
                    url: orig_ru.into(),
                },
                RecordingAudio {
                    name: "English (US)".into(),
                    url: english_dub.into(),
                },
                RecordingAudio {
                    name: "es".into(),
                    url: spanish_dub.into(),
                },
            ]
        );
        assert_eq!(
            inv.audio.first().map(|track| track.url.as_str()),
            inv.presentation.audio.as_deref()
        );
        let debug = format!("{inv:?}");
        assert!(!debug.contains("secret"));
        assert!(!debug.contains("googlevideo"));
        assert!(!debug.contains("timedtext"));
        assert!(!debug.contains("ytimg"));

        // Live broadcasts keep audio choices empty without altering live playback.
        let live_path = "https://manifest.googlevideo.com/api/manifest/hls_variant/a/index.m3u8";
        let live = json!({
            "playabilityStatus": {"status": "OK"},
            "videoDetails": {"videoId": id, "isLive": true},
            "streamingData": {
                "hlsManifestUrl": live_path,
                "adaptiveFormats": [
                    {"url": orig_ru, "bitrate": 128, "mimeType": "audio/webm; codecs=\"opus\"",
                     "audioTrack": {"id": "ru.4", "displayName": "Russian original"}},
                    {"url": english_dub, "bitrate": 160, "mimeType": "audio/webm; codecs=\"opus\"",
                     "audioTrack": {"id": "en-US.10", "displayName": "English (US)"}}
                ]
            }
        });
        let live_inv = resolve_public_inventory(&live, id).expect("live inventory");
        assert!(live_inv.presentation.live);
        assert_eq!(live_inv.presentation.video, live_path);
        assert!(live_inv.captions.is_empty());
        assert_eq!(live_inv.choices, Vec::new());
        assert!(live_inv.storyboard.is_none());
        assert_eq!(live_inv.audio, Vec::new());
    }

    /// Withholds audio choices when the winning default audio has no validated `audioTrack.id`.
    /// spec: docs/specs/tv-streams.spec.md#recording-audio-choices
    #[test]
    fn public_recording_inventory_withholds_audio_when_default_is_unlabeled() {
        let id = "ABCDEFGHIJK";
        let video = "https://a.googlevideo.com/videoplayback?itag=248";
        let unlabeled_win = "https://b.googlevideo.com/videoplayback?itag=251&unlabeled=1";
        let english_dub = "https://b.googlevideo.com/videoplayback?itag=251&lang=en";
        let spanish_dub = "https://b.googlevideo.com/videoplayback?itag=140&lang=es";
        let player = json!({
            "playabilityStatus": {"status": "OK"},
            "videoDetails": {"videoId": id},
            "streamingData": {
                "adaptiveFormats": [
                    {"url": video, "width": 1920, "height": 1080, "fps": 60, "bitrate": 2500, "mimeType": "video/webm; codecs=\"vp9\""},
                    {"url": unlabeled_win, "bitrate": 320, "mimeType": "audio/webm; codecs=\"opus\""},
                    {"url": english_dub, "bitrate": 160, "mimeType": "audio/webm; codecs=\"opus\"",
                     "audioTrack": {"id": "en-US.10", "displayName": "English (US)"}},
                    {"url": spanish_dub, "bitrate": 128, "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"",
                     "audioTrack": {"id": "es.10", "displayName": "Spanish"}}
                ]
            }
        });
        let inv = resolve_public_inventory(&player, id).expect("unlabeled default plays");
        assert_eq!(inv.presentation.audio.as_deref(), Some(unlabeled_win));
        assert_eq!(inv.audio, Vec::new());
    }
}
