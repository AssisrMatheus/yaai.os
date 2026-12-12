//! Public playback has no access to the account worker or its credentials.
//! spec: docs/specs/tv-streams.spec.md#public-recording-request

mod captions;
pub use captions::{CaptionTrack, caption_tracks};

use super::{MAX_BYTES, ResolveError, Resolved, allowed, select, select_choices};
use crate::{Body, Request, VideoId, perform};
use serde_json::{Value, json};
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

/// Fetch a matched public player response without using an account credential.
pub(crate) fn player_response(id: &str) -> Result<Value, ResolveError> {
    if id.len() != 11 || VideoId::try_from(id).is_err() {
        return Err(ResolveError::Invalid);
    }
    let page = fetch(&format!("https://www.youtube.com/watch?v={id}"), None)?;
    let visitor = visitor(&page)?;
    let request = json!({
        "videoId":id,
        "context":{"client":{
            "clientName":"VISIONOS","clientVersion":"1.02","deviceMake":"Apple",
            "deviceModel":"RealityDevice17,1","userAgent":AGENT,"osName":"visionOS",
            "osVersion":"26.5.23O471","visitorData":visitor,"hl":"en",
            "timeZone":"UTC","utcOffsetMinutes":0
        }},
        "playbackContext":{"contentPlaybackContext":{"html5Preference":"HTML5_PREF_WANTS"}}
    })
    .to_string();
    drop(page);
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

/// No bearer or user-supplied origin can reach this transport.
fn fetch(endpoint: &str, body: Option<Body<'_>>) -> Result<Vec<u8>, ResolveError> {
    let response = perform(&Request {
        endpoint,
        body,
        bearer: None,
        user_agent: Some(AGENT),
        timeout: TIMEOUT,
        limit: MAX_BYTES,
    })
    .map_err(|_| ResolveError::Unavailable)?;
    if response.status != 200 {
        return Err(ResolveError::Unavailable);
    }
    Ok(response.body)
}

/// Read a single bounded value from the page, never execute markup.
fn visitor(page: &[u8]) -> Result<&str, ResolveError> {
    std::str::from_utf8(page)
        .ok()
        .and_then(|text| text.split_once("\"visitorData\":\""))
        .and_then(|(_, tail)| tail.split_once('"'))
        .map(|(value, _)| value)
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

    /// Visitor metadata cannot inject syntax or exceed the field limit.
    #[test]
    fn bounds_context() {
        assert_eq!(visitor(br#""visitorData":"abc%3D""#), Ok("abc%3D"));
        assert!(visitor(br#""visitorData":"a b""#).is_err());
        assert!(visitor(b"").is_err());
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
}
