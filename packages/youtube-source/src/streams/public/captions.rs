//! Keep a recording's signed caption inventory on the playback worker.
//! spec: docs/specs/tv-streams.spec.md#recording-captions

use std::{collections::BTreeSet, fmt};

use serde_json::Value;
use yaai_player::TrackId;

use super::{MAX_BYTES, ResolveError, VideoId, allowed, fetch, player_response};

/// Guard against oversized track menus.
const MAX_TRACKS: usize = 256;
/// Upper bound on a signed request address.
const MAX_ADDRESS: usize = 16 * 1024;
/// Match before URL parsing so normalisation cannot conceal a different path.
const ENDPOINT: &str = "https://www.youtube.com/api/timedtext?";

/// A worker-owned choice bound to the video that advertised it.
/// spec: docs/specs/tv-streams.spec.md#recording-captions
pub struct CaptionTrack {
    /// Exact recording identity from the accepted player response.
    video: VideoId,
    /// Provider key, distinct even for two tracks in the same language.
    id: TrackId,
    /// Original source language.
    language: String,
    /// Display label with a language fallback.
    name: String,
    /// Whether the source marks this as speech recognition.
    automatic: bool,
    /// Private and short-lived. Only the anonymous transport consumes this.
    endpoint: String,
}

impl fmt::Debug for CaptionTrack {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CaptionTrack").finish_non_exhaustive()
    }
}

impl CaptionTrack {
    /// Stable selection key within this video.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id.0
    }

    /// Language tag, preserving region and script.
    #[must_use]
    pub fn language(&self) -> &str {
        &self.language
    }

    /// Plain text label for a track picker.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// True for an automatically transcribed track.
    #[must_use]
    pub fn automatic(&self) -> bool {
        self.automatic
    }

    /// Fetch separate `WebVTT` bytes on the worker for the still-current recording.
    ///
    /// # Errors
    /// Fails before I/O on a stale selection. Network failures and non-WebVTT replies
    /// return a redacted error. Refresh the inventory after an expired address.
    /// spec: docs/specs/tv-streams.spec.md#recording-captions
    pub fn webvtt(&self, video: &str) -> Result<Vec<u8>, ResolveError> {
        if self.video.as_str() != video {
            return Err(ResolveError::Invalid);
        }
        let body = fetch(&self.endpoint, None)?;
        check_header(&body)?;
        Ok(body)
    }
}

/// Discover the recording's text tracks. Missing captions produce an empty menu.
///
/// # Errors
/// Returns a redacted failure for an invalid recording, a failed request or
/// an invalid inventory. Individual unusable tracks do not block the others.
/// spec: docs/specs/tv-streams.spec.md#recording-captions
pub fn caption_tracks(video: &str) -> Result<Vec<CaptionTrack>, ResolveError> {
    inventory(&player_response(video)?, video)
}

/// Preserve provider order while refusing mismatched or ambiguous selections.
pub(super) fn inventory(player: &Value, video: &str) -> Result<Vec<CaptionTrack>, ResolveError> {
    let details = &player["videoDetails"];
    if details["videoId"] != video
        || details["isLive"] == true
        || !allowed(&player["streamingData"])
    {
        return Err(ResolveError::Unavailable);
    }
    let video = VideoId::try_from(video).map_err(|_| ResolveError::Invalid)?;
    let Some(rows) = player.pointer("/captions/playerCaptionsTracklistRenderer/captionTracks")
    else {
        return Ok(Vec::new());
    };
    let rows = rows
        .as_array()
        .filter(|rows| rows.len() <= MAX_TRACKS)
        .ok_or(ResolveError::Invalid)?;
    let mut seen = BTreeSet::new();
    let duplicates: BTreeSet<_> = rows
        .iter()
        .filter_map(|row| row["vssId"].as_str())
        .filter(|id| !seen.insert(*id))
        .collect();
    Ok(rows
        .iter()
        .filter_map(|row| {
            let id = row["vssId"].as_str()?;
            if duplicates.contains(id)
                || !(1..=128).contains(&id.len())
                || !id
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
            {
                return None;
            }
            let automatic = match row.get("kind") {
                None => false,
                Some(kind) if kind == "asr" => true,
                _ => return None,
            };
            let language = row["languageCode"].as_str()?;
            let mut parts = language.split('-');
            let primary = parts.next()?;
            if !(2..=3).contains(&primary.len())
                || !primary.bytes().all(|c| c.is_ascii_alphabetic())
                || language.len() > 35
                || !parts.all(|part| {
                    (1..=8).contains(&part.len()) && part.bytes().all(|c| c.is_ascii_alphanumeric())
                })
            {
                return None;
            }
            let endpoint = address(
                row["baseUrl"].as_str()?,
                video.as_str(),
                language,
                automatic,
            )?;
            let name = row
                .pointer("/name/simpleText")
                .and_then(Value::as_str)
                .or_else(|| row.pointer("/name/runs/0/text").and_then(Value::as_str))
                .map(str::trim)
                .filter(|name| {
                    (1..=512).contains(&name.len())
                        && !name.contains(char::is_control)
                        && !name.contains("://")
                })
                .unwrap_or(language);
            Some(CaptionTrack {
                video: video.clone(),
                id: TrackId(id.to_owned()),
                language: language.to_owned(),
                name: name.to_owned(),
                automatic,
                endpoint,
            })
        })
        .collect())
}

/// Keep every signed field byte-for-byte except the requested output format.
/// Require literal parameter names to rule out escaped duplicates.
fn address(raw: &str, video: &str, language: &str, automatic: bool) -> Option<String> {
    if raw.len() > MAX_ADDRESS
        || !raw.bytes().all(|c| c.is_ascii_graphic())
        || raw.contains(['#', '\\', ';'])
    {
        return None;
    }
    let mut keys = BTreeSet::new();
    let mut result = ENDPOINT.to_owned();
    for field in raw.strip_prefix(ENDPOINT)?.split('&') {
        let (key, value) = field.split_once('=')?;
        if key.is_empty()
            || !key
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'_')
            || !keys.insert(key)
        {
            return None;
        }
        match key {
            "v" if value != video => return None,
            "lang" if value != language => return None,
            "kind" if !automatic || value != "asr" => return None,
            "tlang" => return None,
            "fmt" => continue,
            _ => {}
        }
        result.push_str(field);
        result.push('&');
    }
    result.push_str("fmt=vtt");
    (keys.contains("v") && keys.contains("lang") && keys.contains("kind") == automatic)
        .then_some(result)
}

/// Reject non-text responses before the native decoder handles cue syntax.
fn check_header(body: &[u8]) -> Result<(), ResolveError> {
    if body.len() > MAX_BYTES || body.contains(&0) {
        return Err(ResolveError::Invalid);
    }
    let text = std::str::from_utf8(body).map_err(|_| ResolveError::Invalid)?;
    let header = text
        .strip_prefix('\u{feff}')
        .unwrap_or(text)
        .split(['\n', '\r'])
        .next()
        .and_then(|line| line.strip_prefix("WEBVTT"))
        .ok_or(ResolveError::Invalid)?;
    if (!header.is_empty() && !header.starts_with([' ', '\t'])) || header.contains("-->") {
        return Err(ResolveError::Invalid);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A synthetic response with no credentials or provider state.
    fn fixture(rows: &Value) -> Value {
        json!({"videoDetails":{"videoId":"ABCDEFGHIJK"},
            "captions":{"playerCaptionsTracklistRenderer":{"captionTracks":rows}}})
    }

    /// English tracks may have the same language and different names and kinds.
    #[test]
    fn retains_the_selected_recording_and_track_without_exposing_the_address() {
        let player = fixture(&json!([
            {"vssId":".en-GB.one","languageCode":"en-GB","name":{"runs":[{"text":"British English"}]},
             "baseUrl":format!("{ENDPOINT}v=ABCDEFGHIJK&fmt=srv3&lang=en-GB&signature=demo%2B%2f%3D")},
            {"vssId":"a.en-GB","languageCode":"en-GB","kind":"asr","name":{"simpleText":"Auto"},
             "baseUrl":format!("{ENDPOINT}v=ABCDEFGHIJK&lang=en-GB&kind=asr")},
            {"vssId":".en-US","languageCode":"en-US","baseUrl":format!("{ENDPOINT}v=ABCDEFGHIJK&lang=en-US")}
        ]));
        let tracks = inventory(&player, "ABCDEFGHIJK").unwrap();
        let labels: Vec<_> = tracks
            .iter()
            .map(|track| {
                (
                    track.id(),
                    track.language(),
                    track.name(),
                    track.automatic(),
                )
            })
            .collect();
        assert_eq!(
            labels,
            [
                (".en-GB.one", "en-GB", "British English", false),
                ("a.en-GB", "en-GB", "Auto", true),
                (".en-US", "en-US", "en-US", false)
            ]
        );
        let track = tracks.first().unwrap();
        assert_eq!(
            track.endpoint,
            format!("{ENDPOINT}v=ABCDEFGHIJK&lang=en-GB&signature=demo%2B%2f%3D&fmt=vtt")
        );
        assert_eq!(format!("{track:?}"), "CaptionTrack { .. }");
        assert_eq!(track.webvtt("ZYXWVUTSRQP"), Err(ResolveError::Invalid));
        assert_eq!(
            inventory(&player, "ZYXWVUTSRQP").unwrap_err(),
            ResolveError::Unavailable
        );
    }

    /// Unsafe and unsupported tracks must never turn into network targets.
    #[test]
    fn rejects_untrusted_addresses_and_ambiguous_queries() {
        for origin in [
            "http://www.youtube.com",
            "https://www.youtube.com:443",
            "https://www.youtube.com.example",
            "https://user@www.youtube.com",
            "https://www.youtube.com@other.example",
            "https://www.youtube.com/prefix/..",
            "https://www.youtube.com/%2e%2e",
            "https://www.youtube.com\\other",
        ] {
            assert!(
                address(
                    &format!("{origin}/api/timedtext?v=abc&lang=en"),
                    "abc",
                    "en",
                    false
                )
                .is_none()
            );
        }
        assert!(address(&format!("{ENDPOINT}v=abc&lang=en"), "abc", "en", true).is_none());
        for query in [
            "v=abc&lang=en&V=other",
            "v=abc&lang=en&Lang=fr",
            "lang=en",
            "v=abc",
            "v=abc&lang=fr",
            "v=other&lang=en",
            "v=abc&lang=en&kind=asr",
            "v=abc&lang=en&tlang=fr",
            "v=abc&lang=en&v=abc",
            "v=abc&lang=en&%76=other",
            "v=abc&lang=en&lang=fr",
            "v=abc&lang=en#fragment",
            "v=abc&lang=en&fmt=vtt&fmt=srv3",
            "v=abc&lang=en&key=a b",
            "v=abc&lang=en&key=a\nb",
            "v=abc&lang=en&name=abc;v=other",
        ] {
            assert!(address(&format!("{ENDPOINT}{query}"), "abc", "en", false).is_none());
        }
    }

    /// A bad inventory and an ordinary missing language require different UI states.
    #[test]
    fn drops_ambiguous_ids_and_bad_rows_only() {
        let base = format!("{ENDPOINT}v=ABCDEFGHIJK&lang=en");
        let player = fixture(&json!([
            {"vssId":".en","languageCode":"en","baseUrl":base},
            {"vssId":".en","languageCode":"en","baseUrl":base},
            {"vssId":".en.two","languageCode":"en","baseUrl":base,"name":{"simpleText":base}},
            {"vssId":".en.three","languageCode":"en","kind":"unknown","baseUrl":base},
            {"vssId":".bad","languageCode":"en--","baseUrl":format!("{base}--")},
            {"vssId":".unsafe","languageCode":"en","baseUrl":"https://www.youtube.com/other?v=ABCDEFGHIJK&lang=en"},
            null
        ]));
        let tracks = inventory(&player, "ABCDEFGHIJK").unwrap();
        assert_eq!(tracks.len(), 1);
        assert_eq!(tracks.first().unwrap().id(), ".en.two");
        assert_eq!(tracks.first().unwrap().name(), "en");
        assert!(
            inventory(
                &json!({"videoDetails":{"videoId":"ABCDEFGHIJK"}}),
                "ABCDEFGHIJK"
            )
            .unwrap()
            .is_empty()
        );
        for bad in [Value::Null, Value::Array(vec![Value::Null; 257])] {
            assert_eq!(
                inventory(&fixture(&bad), "ABCDEFGHIJK").unwrap_err(),
                ResolveError::Invalid
            );
        }
    }

    /// INV-PLAYBACK-001. Preserve styles, multiline text, overlaps and cue settings.
    #[test]
    fn accepts_text_only_and_rejects_non_vtt_replies() {
        let sample = "\u{feff}WEBVTT subtitles\r\n\r\nSTYLE\n::cue(.red) { color: red }\n\n00:01.000 --> 00:04.000 line:80%\n<c.red>First</c>\nSecond\n\n00:02.500 --> 00:03.000\nThird\n";
        assert_eq!(check_header(sample.as_bytes()), Ok(()));
        for bad in [
            b"".as_slice(),
            b"<html>",
            b"WEBVTT2\n",
            "\u{feff}\u{feff}WEBVTT\n".as_bytes(),
            b"WEBVTT -->\n",
            b"WEBVTT\n\x00",
            b"WEBVTT\n\xff",
        ] {
            assert_eq!(check_header(bad), Err(ResolveError::Invalid));
        }
        let mut body = b"WEBVTT\n".to_vec();
        body.resize(MAX_BYTES, b' ');
        assert_eq!(check_header(&body), Ok(()));
        body.push(b' ');
        assert_eq!(check_header(&body), Err(ResolveError::Invalid));
    }
}
