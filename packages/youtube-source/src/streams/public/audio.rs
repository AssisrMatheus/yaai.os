//! Discover safe direct audio alternatives from one matched public recording response.
//!
//! Audio discovery reuses the same single player response and the same eligibility and
//! ranking rules as default stream selection. Signed endpoints are redacted from `Debug`.
//! spec: docs/specs/tv-streams.spec.md#recording-audio-choices

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde_json::Value;
use yaai_player::NativeLocator;

use super::super::{AudioRank, Delivery, allowed, audio as select_audio, endpoint};
use super::normalize;

/// Guard against oversized audio track menus.
const MAX_AUDIO_TRACKS: usize = 256;
/// Maximum byte length of a validated provider `audioTrack.id`.
const MAX_TRACK_ID_LEN: usize = 64;
/// Maximum byte length of a BCP-47-like language tag prefix.
const MAX_LANGUAGE_LEN: usize = 35;
/// Maximum digit count in an optional numeric track variant suffix.
const MAX_VARIANT_DIGITS: usize = 8;
/// Maximum byte length of a safe provider display label.
const MAX_DISPLAY_NAME_LEN: usize = 128;

/// A validated direct audio alternative for a public recording.
///
/// The signed endpoint is redacted from [`fmt::Debug`].
/// spec: docs/specs/tv-streams.spec.md#recording-audio-choices
#[derive(Clone, PartialEq, Eq)]
pub struct RecordingAudio {
    /// Short safe provider label or validated language fallback.
    pub name: String,
    /// Original signed direct audio endpoint for the native worker only.
    pub url: String,
}

impl fmt::Debug for RecordingAudio {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RecordingAudio").finish_non_exhaustive()
    }
}

/// Best eligible candidate seen so far for one validated `audioTrack.id`.
struct Candidate {
    /// Ranking key shared with default recording audio selection.
    rank: AudioRank,
    /// Safe display label for the winning format row.
    name: String,
    /// Validated signed direct audio endpoint.
    url: String,
}

/// Discover safe recording audio choices from one matched public player response.
///
/// Returns choices only when at least two distinct validated `audioTrack.id` entries
/// remain for a direct recording and exactly one matches `default_audio`. The matching
/// default track is placed first, followed by remaining tracks in provider order.
/// spec: docs/specs/tv-streams.spec.md#recording-audio-choices
pub(super) fn discover(
    player: &Value,
    id: &str,
    default_audio: Option<&str>,
) -> Vec<RecordingAudio> {
    let Some(default_audio) = default_audio else {
        return Vec::new();
    };
    let details = &player["videoDetails"];
    let data = &player["streamingData"];
    if player
        .pointer("/playabilityStatus/status")
        .and_then(Value::as_str)
        != Some("OK")
        || details["videoId"] != id
        || details["isLive"] == true
        || details["isUpcoming"] == true
        || !allowed(player)
        || !allowed(data)
    {
        return Vec::new();
    }
    let Some(rows) = data["adaptiveFormats"].as_array() else {
        return Vec::new();
    };

    let mut owners = BTreeMap::new();
    let mut ambiguous_urls = BTreeSet::new();
    let mut order: Vec<Candidate> = Vec::new();
    let mut index_by_id: BTreeMap<&str, usize> = BTreeMap::new();

    for row in rows {
        let track = &row["audioTrack"];
        if !track.is_object() {
            continue;
        }
        let Some((track_id, language)) = track["id"].as_str().and_then(parse_track_id) else {
            continue;
        };
        let Some(normalized) = normalize(row) else {
            continue;
        };
        if normalized.get("vcodec").and_then(Value::as_str) != Some("none") {
            continue;
        }
        let Some((Delivery::Direct, url)) = endpoint(&normalized, false) else {
            continue;
        };
        let Some((rank, _codec, audio_url)) = select_audio(&normalized, url) else {
            continue;
        };
        let Some(locator) = NativeLocator::new(audio_url.into()) else {
            continue;
        };
        // Normalization only admits the unchanged direct URL. Borrow it from the response.
        let Some(address) = row["url"]
            .as_str()
            .filter(|value| *value == locator.as_str())
        else {
            continue;
        };
        if owners
            .insert(address, track_id)
            .is_some_and(|owner| owner != track_id)
        {
            let _ = ambiguous_urls.insert(address); // Repeated conflicts stay ambiguous.
        }
        let name = safe_name(track, language).to_owned();
        let url = locator.as_str().to_owned();

        if let Some(&idx) = index_by_id.get(track_id) {
            if let Some(existing) = order.get_mut(idx)
                && rank > existing.rank
            {
                existing.rank = rank;
                existing.name = name;
                existing.url = url;
            }
        } else {
            if order.len() >= MAX_AUDIO_TRACKS {
                return Vec::new();
            }
            let idx = order.len();
            let _ = index_by_id.insert(track_id, idx); // Track first-seen position per distinct id.
            order.push(Candidate { rank, name, url });
        }
    }

    let mut choices: Vec<RecordingAudio> = order
        .into_iter()
        .filter(|candidate| !ambiguous_urls.contains(candidate.url.as_str()))
        .map(|candidate| RecordingAudio {
            name: candidate.name,
            url: candidate.url,
        })
        .collect();

    if choices.len() < 2 {
        return Vec::new();
    }
    let Some(default_pos) = choices.iter().position(|item| item.url == default_audio) else {
        return Vec::new();
    };
    if default_pos != 0 {
        let default_track = choices.remove(default_pos);
        choices.insert(0, default_track);
    }
    choices
}

/// Validate a provider `audioTrack.id` (`<language>` or `<language>.<digits>`).
fn parse_track_id(raw: &str) -> Option<(&str, &str)> {
    if !(1..=MAX_TRACK_ID_LEN).contains(&raw.len()) {
        return None;
    }
    let mut parts = raw.split('.');
    let language = parts.next()?;
    if !valid_language(language) {
        return None;
    }
    if let Some(variant) = parts.next()
        && (parts.next().is_some()
            || !(1..=MAX_VARIANT_DIGITS).contains(&variant.len())
            || !variant.bytes().all(|byte| byte.is_ascii_digit()))
    {
        return None;
    }
    Some((raw, language))
}

/// Validate a BCP-47-like language tag prefix (`en`, `en-US`, `es-419`, `zh-Hant`).
fn valid_language(language: &str) -> bool {
    if language.len() > MAX_LANGUAGE_LEN {
        return false;
    }
    let mut parts = language.split('-');
    let Some(primary) = parts.next() else {
        return false;
    };
    (2..=3).contains(&primary.len())
        && primary.bytes().all(|byte| byte.is_ascii_alphabetic())
        && parts.all(|part| {
            (1..=8).contains(&part.len()) && part.bytes().all(|byte| byte.is_ascii_alphanumeric())
        })
}

/// Return a trimmed, bounded, safe `displayName` or fall back to the validated language tag.
fn safe_name<'a>(track: &'a Value, language: &'a str) -> &'a str {
    track["displayName"]
        .as_str()
        .map(str::trim)
        .filter(|name| {
            (1..=MAX_DISPLAY_NAME_LEN).contains(&name.len())
                && !name.contains(char::is_control)
                && !name.contains("://")
        })
        .unwrap_or(language)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// Sample matched video identifier.
    const VIDEO_ID: &str = "ABCDEFGHIJK";

    /// Build a minimal matched player response with the given adaptive formats.
    fn player_with_formats(formats: &Value) -> Value {
        json!({
            "playabilityStatus": {"status": "OK"},
            "videoDetails": {"videoId": VIDEO_ID},
            "streamingData": {"adaptiveFormats": formats}
        })
    }

    /// Selects best eligible audio per track, puts default first and preserves provider order.
    /// spec: docs/specs/tv-streams.spec.md#recording-audio-choices
    #[test]
    fn selects_best_per_track_matches_default_first_and_preserves_order() {
        let dub_en_low = "https://a.googlevideo.com/videoplayback?itag=249&lang=en";
        let dub_en_best = "https://a.googlevideo.com/videoplayback?sig=secret-en&itag=251";
        let orig_ru_drc = "https://a.googlevideo.com/videoplayback?itag=251&drc=1";
        let orig_ru_win = "https://a.googlevideo.com/videoplayback?sig=secret-ru&itag=251";
        let orig_ru_tie = "https://a.googlevideo.com/videoplayback?itag=251&tie=2";
        let spanish_dub = "https://a.googlevideo.com/videoplayback?sig=secret-es&itag=140";

        let player = player_with_formats(&json!([
            {"url": dub_en_low, "bitrate": 64, "mimeType": "audio/webm; codecs=\"opus\"",
             "audioTrack": {"id": "en-US.10", "displayName": "English (US)", "audioIsDefault": true, "isAutoDubbed": true}},
            {"url": dub_en_best, "bitrate": 160, "mimeType": "audio/webm; codecs=\"opus\"",
             "audioTrack": {"id": "en-US.10", "displayName": "English (US)", "audioIsDefault": true, "isAutoDubbed": true}},
            {"url": orig_ru_drc, "bitrate": 260, "isDrc": true, "mimeType": "audio/webm; codecs=\"opus\"",
             "audioTrack": {"id": "ru.4", "displayName": "Russian original", "audioIsDefault": false}},
            {"url": orig_ru_win, "bitrate": 128, "mimeType": "audio/webm; codecs=\"opus\"",
             "audioTrack": {"id": "ru.4", "displayName": "Russian original", "audioIsDefault": false}},
            {"url": orig_ru_tie, "bitrate": 128, "mimeType": "audio/webm; codecs=\"opus\"",
             "audioTrack": {"id": "ru.4", "displayName": "Russian original", "audioIsDefault": false}},
            {"url": spanish_dub, "bitrate": 128, "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"",
             "audioTrack": {"id": "es-419.10", "displayName": "  Spanish (Latin America)  ", "audioIsDefault": false}}
        ]));

        let audio = discover(&player, VIDEO_ID, Some(orig_ru_win));
        assert_eq!(
            audio,
            vec![
                RecordingAudio {
                    name: "Russian original".into(),
                    url: orig_ru_win.into(),
                },
                RecordingAudio {
                    name: "English (US)".into(),
                    url: dub_en_best.into(),
                },
                RecordingAudio {
                    name: "Spanish (Latin America)".into(),
                    url: spanish_dub.into(),
                },
            ]
        );
        let debug = format!("{audio:?}");
        assert!(!debug.contains("secret"));
        assert!(!debug.contains("googlevideo"));
    }

    /// Withholds choices when fewer than two distinct valid tracks exist or default does not match.
    /// spec: docs/specs/tv-streams.spec.md#recording-audio-choices
    #[test]
    fn withholds_single_track_non_direct_and_unmatched_default() {
        let ru_a = "https://a.googlevideo.com/videoplayback?itag=140";
        let ru_b = "https://a.googlevideo.com/videoplayback?itag=251";
        let single = player_with_formats(&json!([
            {"url": ru_a, "bitrate": 128, "mimeType": "audio/mp4; codecs=\"mp4a.40.2\"",
             "audioTrack": {"id": "ru.4", "displayName": "Russian original"}},
            {"url": ru_b, "bitrate": 160, "mimeType": "audio/webm; codecs=\"opus\"",
             "audioTrack": {"id": "ru.4", "displayName": "Russian original"}}
        ]));
        assert_eq!(discover(&single, VIDEO_ID, Some(ru_b)), Vec::new());

        let en = "https://a.googlevideo.com/videoplayback?itag=251&lang=en";
        let multi = player_with_formats(&json!([
            {"url": ru_b, "bitrate": 160, "mimeType": "audio/webm; codecs=\"opus\"",
             "audioTrack": {"id": "ru.4", "displayName": "Russian original"}},
            {"url": en, "bitrate": 160, "mimeType": "audio/webm; codecs=\"opus\"",
             "audioTrack": {"id": "en.10", "displayName": "English"}}
        ]));
        assert_eq!(discover(&multi, VIDEO_ID, None), Vec::new());
        assert_eq!(
            discover(
                &multi,
                VIDEO_ID,
                Some("https://a.googlevideo.com/videoplayback?itag=other")
            ),
            Vec::new()
        );
    }

    /// Skips unsafe, malformed, unsupported and ambiguous rows and falls back to language labels.
    /// spec: docs/specs/tv-streams.spec.md#recording-audio-choices
    #[test]
    fn skips_unsafe_malformed_ambiguous_rows_and_falls_back_to_language() {
        let orig = "https://a.googlevideo.com/videoplayback?itag=251&lang=en";
        let fallback_es = "https://a.googlevideo.com/videoplayback?itag=251&lang=es";
        let fallback_fr = "https://a.googlevideo.com/videoplayback?itag=251&lang=fr";
        let dup_url = "https://a.googlevideo.com/videoplayback?itag=251&dup=1";
        let long_name = "x".repeat(MAX_DISPLAY_NAME_LEN + 1);

        let player = player_with_formats(&json!([
            // Video row with audioTrack must be ignored.
            {"url": "https://a.googlevideo.com/videoplayback?itag=248", "width": 1920, "height": 1080,
             "mimeType": "video/webm; codecs=\"vp9\"", "audioTrack": {"id": "de.4", "displayName": "German"}},
            // Unsafe / unsupported audio rows must be skipped.
            {"url": "https://evil.invalid/videoplayback?itag=251", "bitrate": 320,
             "mimeType": "audio/webm; codecs=\"opus\"", "audioTrack": {"id": "it.10", "displayName": "Italian"}},
            {"url": "https://a.googlevideo.com/videoplayback?itag=drm", "bitrate": 320, "drmTrackType": "WIDEVINE",
             "mimeType": "audio/webm; codecs=\"opus\"", "audioTrack": {"id": "pt.10", "displayName": "Portuguese"}},
            {"url": "https://a.googlevideo.com/videoplayback?itag=cipher", "bitrate": 320, "signatureCipher": "sig",
             "mimeType": "audio/webm; codecs=\"opus\"", "audioTrack": {"id": "nl.10", "displayName": "Dutch"}},
            {"url": "https://a.googlevideo.com/videoplayback?itag=flac", "bitrate": 320,
             "mimeType": "audio/flac; codecs=\"flac\"", "audioTrack": {"id": "ja.10", "displayName": "Japanese"}},
            // Malformed audioTrack shapes and ids must be skipped.
            {"url": "https://a.googlevideo.com/videoplayback?itag=bad1", "bitrate": 320,
             "mimeType": "audio/webm; codecs=\"opus\"", "audioTrack": "en.4"},
            {"url": "https://a.googlevideo.com/videoplayback?itag=bad2", "bitrate": 320,
             "mimeType": "audio/webm; codecs=\"opus\"", "audioTrack": {"id": "../en.4"}},
            {"url": "https://a.googlevideo.com/videoplayback?itag=bad3", "bitrate": 320,
             "mimeType": "audio/webm; codecs=\"opus\"", "audioTrack": {"id": "en.4.5"}},
            {"url": "https://a.googlevideo.com/videoplayback?itag=bad4", "bitrate": 320,
             "mimeType": "audio/webm; codecs=\"opus\"", "audioTrack": {"id": "en.abc"}},
            // Ambiguous duplicate URL across two distinct track ids must be withheld.
            {"url": dup_url, "bitrate": 200, "mimeType": "audio/webm; codecs=\"opus\"",
             "audioTrack": {"id": "ko.10", "displayName": "Korean"}},
            {"url": dup_url, "bitrate": 200, "mimeType": "audio/webm; codecs=\"opus\"",
             "audioTrack": {"id": "pl.10", "displayName": "Polish"}},
            // Valid default track with unsafe control chars in displayName -> language fallback.
            {"url": orig, "bitrate": 128, "mimeType": "audio/webm; codecs=\"opus\"",
             "audioTrack": {"id": "en-US.4", "displayName": "English\nInjected"}},
            // Valid dub track with URL-like displayName -> language fallback.
            {"url": fallback_es, "bitrate": 128, "mimeType": "audio/webm; codecs=\"opus\"",
             "audioTrack": {"id": "es.10", "displayName": "https://evil.invalid"}},
            // Valid dub track with overlong displayName -> language fallback.
            {"url": fallback_fr, "bitrate": 128, "mimeType": "audio/webm; codecs=\"opus\"",
             "audioTrack": {"id": "fr", "displayName": long_name}}
        ]));

        let audio = discover(&player, VIDEO_ID, Some(orig));
        assert_eq!(
            audio,
            vec![
                RecordingAudio {
                    name: "en-US".into(),
                    url: orig.into(),
                },
                RecordingAudio {
                    name: "es".into(),
                    url: fallback_es.into(),
                },
                RecordingAudio {
                    name: "fr".into(),
                    url: fallback_fr.into(),
                },
            ]
        );
    }

    /// A losing row still disproves an endpoint's unique language.
    /// spec: docs/specs/tv-streams.spec.md#recording-audio-choices
    #[test]
    fn losing_rows_still_contradict_endpoint_identity() {
        let shared = "https://a.googlevideo.com/videoplayback?itag=1";
        let unique = "https://a.googlevideo.com/videoplayback?itag=2";
        let other = "https://a.googlevideo.com/videoplayback?itag=3";
        let row = |id: &str, url: &str, rate: u32| {
            json!({
                "url":url, "bitrate":rate, "mimeType":"audio/webm; codecs=\"opus\"",
                "audioTrack":{"id":id}
            })
        };
        let player = player_with_formats(&json!([
            row("en.4", shared, 128),
            row("fr.3", shared, 60),
            row("fr.3", unique, 160),
            row("de.3", other, 128)
        ]));
        assert_eq!(discover(&player, VIDEO_ID, Some(shared)), Vec::new());
        let choices = discover(&player, VIDEO_ID, Some(other));
        assert_eq!(
            choices
                .iter()
                .map(|track| track.name.as_str())
                .collect::<Vec<_>>(),
            ["de", "fr"]
        );
    }

    /// Withholds inventory when the default endpoint is ambiguous or track count exceeds the cap.
    /// spec: docs/specs/tv-streams.spec.md#recording-audio-choices
    #[test]
    fn withholds_ambiguous_default_and_oversized_track_menus() {
        let shared_default = "https://a.googlevideo.com/videoplayback?itag=251&shared=1";
        let other = "https://a.googlevideo.com/videoplayback?itag=251&other=1";
        let ambiguous = player_with_formats(&json!([
            {"url": shared_default, "bitrate": 128, "mimeType": "audio/webm; codecs=\"opus\"",
             "audioTrack": {"id": "en.4", "displayName": "English original"}},
            {"url": shared_default, "bitrate": 128, "mimeType": "audio/webm; codecs=\"opus\"",
             "audioTrack": {"id": "en-GB.4", "displayName": "English UK"}},
            {"url": other, "bitrate": 128, "mimeType": "audio/webm; codecs=\"opus\"",
             "audioTrack": {"id": "es.10", "displayName": "Spanish"}}
        ]));
        assert_eq!(
            discover(&ambiguous, VIDEO_ID, Some(shared_default)),
            Vec::new()
        );

        let oversized_rows: Vec<Value> = (0..=MAX_AUDIO_TRACKS)
            .map(|idx| {
                json!({
                    "url": format!("https://a.googlevideo.com/videoplayback?itag=251&track={idx}"),
                    "bitrate": 128,
                    "mimeType": "audio/webm; codecs=\"opus\"",
                    "audioTrack": {"id": format!("en.{idx}"), "displayName": format!("Track {idx}")}
                })
            })
            .collect();
        let oversized = player_with_formats(&Value::Array(oversized_rows));
        assert_eq!(
            discover(
                &oversized,
                VIDEO_ID,
                Some("https://a.googlevideo.com/videoplayback?itag=251&track=0")
            ),
            Vec::new()
        );
    }
}
