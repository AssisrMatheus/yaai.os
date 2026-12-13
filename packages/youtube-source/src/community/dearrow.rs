//! Community titles and thumbnails from `DeArrow`; the provider's originals stay the fallback.
//! spec: docs/specs/youtube-source.spec.md#community-services

use super::http::{self, CommunityError};
use serde::Deserialize;
use std::collections::HashMap;

/// Branding lookups by hash prefix, so the request does not name the video.
const BRANDING_URL: &str = "https://sponsor.ajay.app/api/branding/";
/// Rendered community thumbnails for one video and timestamp.
const THUMBNAIL_URL: &str = "https://dearrow-thumb.ajay.app/api/v1/getThumbnail";
/// A hash-prefix answer covers every video in the bucket; bound it.
const BRANDING_LIMIT: usize = 1024 * 1024;
/// Upper bound on one community thumbnail.
const THUMBNAIL_LIMIT: usize = 2 * 1024 * 1024;

/// The community replacements found for one video; an absent part keeps the original.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Branding {
    /// Community title, cleaned for display.
    pub title: Option<String>,
    /// Community thumbnail to fetch with [`thumbnail`].
    pub thumbnail: Option<CommunityThumbnail>,
}

/// A thumbnail selected by branding; only [`branding`] can construct one.
#[derive(Clone, Debug, PartialEq)]
pub struct CommunityThumbnail {
    /// Validated provider video ID.
    video_id: String,
    /// Frame time in seconds; finite and non-negative.
    timestamp: f64,
}

impl CommunityThumbnail {
    /// Canonical address of the selected community frame.
    #[must_use]
    pub fn address(&self) -> Option<String> {
        url::Url::parse_with_params(
            THUMBNAIL_URL,
            [
                ("videoID", self.video_id.as_str()),
                ("time", &self.timestamp.to_string()),
            ],
        )
        .ok()
        .map(Into::into)
    }
}

/// One video's branding submissions, best first.
#[derive(Deserialize)]
struct Entry {
    /// Title submissions.
    #[serde(default)]
    titles: Vec<Title>,
    /// Thumbnail submissions.
    #[serde(default)]
    thumbnails: Vec<Thumbnail>,
}

/// One title submission.
#[derive(Deserialize)]
struct Title {
    /// Submitted text, with `>` formatting markers.
    #[serde(rename = "title")]
    text: String,
    /// Whether this is the provider's own title.
    #[serde(default)]
    original: bool,
    /// Net votes.
    #[serde(default)]
    votes: i64,
    /// Whether a moderator locked the submission.
    #[serde(default)]
    locked: bool,
}

/// One thumbnail submission.
#[derive(Deserialize)]
struct Thumbnail {
    /// Frame time; absent for the provider's own thumbnail.
    timestamp: Option<f64>,
    /// Whether this is the provider's own thumbnail.
    #[serde(default)]
    original: bool,
    /// Net votes.
    #[serde(default)]
    votes: i64,
    /// Whether a moderator locked the submission.
    #[serde(default)]
    locked: bool,
}

/// Look up the community title and thumbnail of one selected video.
///
/// Blocks for at most one bounded request; call it from the worker, not the UI thread.
///
/// # Errors
/// Returns `InvalidSelection` for a non-canonical watch URL, `Cancelled` when `cancelled` is set,
/// and `Unavailable` for any service failure; the caller then keeps the original branding.
/// spec: docs/specs/youtube-source.spec.md#community-services
pub fn branding(
    watch_url: &str,
    cancelled: &std::sync::atomic::AtomicBool,
) -> Result<Branding, CommunityError> {
    let mut brand = tv_branding(watch_url, cancelled)?;
    brand.title = brand.title.and_then(|text| clean_title(&text));
    Ok(brand)
}

/// Retain capitalization markers until the TV sentence formatter runs.
///
/// # Errors
/// Returns the same errors as [`branding`].
/// spec: docs/specs/youtube-source.spec.md#community-services
pub fn tv_branding(
    watch_url: &str,
    cancelled: &std::sync::atomic::AtomicBool,
) -> Result<Branding, CommunityError> {
    let video_id = super::video_id(watch_url).ok_or(CommunityError::InvalidSelection)?;
    let url = url::Url::parse(BRANDING_URL)
        .and_then(|base| base.join(&super::hash_prefix(video_id)))
        .map_err(|_| CommunityError::Unavailable)?;
    let response = http::get(&url, BRANDING_LIMIT, &|| {
        cancelled.load(std::sync::atomic::Ordering::Relaxed)
    })?;
    match response.status {
        404 => Ok(Branding::default()),
        _ if response.is_success() => select(&response.body, video_id),
        _ => Err(CommunityError::Unavailable),
    }
}

/// Only accept the exact address emitted for a community frame, including its two query fields.
fn frame_url(address: &str) -> Option<url::Url> {
    let (id, time) = address
        .strip_prefix(THUMBNAIL_URL)?
        .strip_prefix("?videoID=")?
        .split_once("&time=")?;
    let timestamp = time.parse::<f64>().ok()?;
    if !super::valid_id(id)
        || !timestamp.is_finite()
        || timestamp < 0.0
        || time != timestamp.to_string()
    {
        return None;
    }
    url::Url::parse(address).ok()
}

/// Fetch the image bytes of a community thumbnail selected by [`branding`].
///
/// # Errors
/// Returns `InvalidSelection` for a noncanonical address,
/// `Cancelled` when `cancelled` is set and `Unavailable` for a failed, empty or non-image
/// response; the caller then keeps the original thumbnail.
/// spec: docs/specs/youtube-source.spec.md#community-services
pub fn thumbnail(
    address: &str,
    cancelled: &std::sync::atomic::AtomicBool,
) -> Result<Vec<u8>, CommunityError> {
    let url = frame_url(address).ok_or(CommunityError::InvalidSelection)?;
    let response = http::get(&url, THUMBNAIL_LIMIT, &|| {
        cancelled.load(std::sync::atomic::Ordering::Relaxed)
    })?;
    let image = response
        .content_type
        .as_deref()
        .is_some_and(|kind| kind.trim_start().to_ascii_lowercase().starts_with("image/"));
    if response.status == 200 && image && !response.body.is_empty() {
        Ok(response.body)
    } else {
        Err(CommunityError::Unavailable)
    }
}

/// Pick the selected video's entry from a hash-prefix answer and choose its replacements.
fn select(body: &[u8], video_id: &str) -> Result<Branding, CommunityError> {
    let mut entries: HashMap<String, Entry> =
        serde_json::from_slice(body).map_err(|_| CommunityError::Unavailable)?;
    let Some(entry) = entries.remove(video_id) else {
        return Ok(Branding::default());
    };
    let title = entry
        .titles
        .into_iter()
        .find(|title| !title.original && (title.locked || title.votes >= 0))
        .and_then(|title| clean_title(&title.text).map(|_| title.text));
    let thumbnail = entry
        .thumbnails
        .into_iter()
        .find(|thumbnail| !thumbnail.original && (thumbnail.locked || thumbnail.votes >= 0))
        .and_then(|thumbnail| thumbnail.timestamp)
        .filter(|timestamp| timestamp.is_finite() && *timestamp >= 0.0)
        .map(|timestamp| CommunityThumbnail {
            video_id: video_id.to_owned(),
            timestamp,
        });
    Ok(Branding { title, thumbnail })
}

/// Remove formatting markers and collapse whitespace; drop titles that cannot render.
fn clean_title(raw: &str) -> Option<String> {
    if raw
        .chars()
        .any(|character| character.is_control() && !character.is_whitespace())
    {
        return None;
    }
    let cleaned = raw
        .replace('>', "")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    (!cleaned.is_empty()).then_some(cleaned)
}

#[cfg(test)]
mod tests {
    //! Branding selection from recorded answer shapes, offline.
    use super::*;
    use std::sync::atomic::AtomicBool;

    /// Reject normalized origins and additional query parameters before any connection.
    #[test]
    fn refuses_noncanonical_frames() {
        for address in [
            "https://dearrow-thumb.ajay.app:443/api/v1/getThumbnail?videoID=Ab9_-123456&time=1",
            "https://user@dearrow-thumb.ajay.app/api/v1/getThumbnail?videoID=Ab9_-123456&time=1",
            "https://dearrow-thumb.ajay.app/api/v1/getThumbnail?videoID=Ab9_-123456&time=1&extra=2",
            "https://dearrow-thumb.ajay.app/api/v1/getThumbnail?videoID=Ab9_-123456&time=NaN",
        ] {
            assert_eq!(
                thumbnail(address, &AtomicBool::new(true)),
                Err(CommunityError::InvalidSelection)
            );
        }
    }

    /// The selected video's entry yields the best community title and thumbnail.
    #[test]
    fn selects_best_community_branding_for_the_selected_video() {
        let body = br#"{
            "Ab9_-123456": {
                "titles": [
                    {"title": "Original", "original": true, "votes": 9, "locked": false},
                    {"title": "  Rejected  ", "original": false, "votes": -2, "locked": false},
                    {"title": "  How >iOS   ships\n updates ", "original": false, "votes": 0, "locked": false}
                ],
                "thumbnails": [
                    {"original": true, "votes": 3, "locked": false},
                    {"timestamp": 42.5, "original": false, "votes": -1, "locked": true}
                ],
                "randomTime": 0.3,
                "videoDuration": 600.0
            },
            "Other123456": {"titles": [{"title": "Not this", "original": false, "votes": 5}], "thumbnails": []}
        }"#;
        assert_eq!(
            select(body, "Ab9_-123456").unwrap(),
            Branding {
                title: Some("  How >iOS   ships\n updates ".to_owned()),
                thumbnail: Some(CommunityThumbnail {
                    video_id: "Ab9_-123456".to_owned(),
                    timestamp: 42.5,
                }),
            }
        );
    }

    /// Absent, original-only or unrenderable submissions leave both originals in place.
    #[test]
    fn keeps_originals_when_nothing_qualifies() {
        for body in [
            &br"{}"[..],
            br#"{"Other123456": {"titles": [{"title": "x", "votes": 1}]}}"#,
            br#"{"Ab9_-123456": {"titles": [{"title": "Same", "original": true}], "thumbnails": [{"original": true}]}}"#,
            br#"{"Ab9_-123456": {"titles": [{"title": ">  "}, {"title": "Fine"}], "thumbnails": [{"timestamp": -1.0}]}}"#,
            br#"{"Ab9_-123456": {"titles": [{"title": "Bell\u0007"}]}}"#,
        ] {
            assert_eq!(
                select(body, "Ab9_-123456").unwrap(),
                Branding::default(),
                "{}",
                String::from_utf8_lossy(body)
            );
        }
        assert_eq!(
            select(b"<html>", "Ab9_-123456").unwrap_err(),
            CommunityError::Unavailable
        );
    }

    /// Only canonical watch URLs are looked up, and cancellation stops before any request.
    #[test]
    fn refuses_invalid_selection_and_honours_cancellation() {
        assert_eq!(
            branding(
                "https://youtube.com/watch?v=Ab9_-123456",
                &AtomicBool::new(false)
            )
            .unwrap_err(),
            CommunityError::InvalidSelection
        );
        assert_eq!(
            branding(
                "https://www.youtube.com/watch?v=Ab9_-123456",
                &AtomicBool::new(true)
            )
            .unwrap_err(),
            CommunityError::Cancelled
        );
        let selected = CommunityThumbnail {
            video_id: "Ab9_-123456".to_owned(),
            timestamp: 1.0,
        };
        assert_eq!(
            thumbnail(&selected.address().unwrap(), &AtomicBool::new(true)).unwrap_err(),
            CommunityError::Cancelled
        );
    }
}
