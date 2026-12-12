//! Reported sponsor segments from `SponsorBlock` and the decision to skip them.
//! spec: docs/specs/youtube-source.spec.md#community-services

use super::http::{self, CommunityError};
use serde::Deserialize;

/// Segment lookups by hash prefix, so the request does not name the video.
const SEGMENTS_URL: &str = "https://sponsor.ajay.app/api/skipSegments/";
/// A hash-prefix answer covers every video in the bucket; bound it.
const SEGMENTS_LIMIT: usize = 1024 * 1024;
/// Shorter segments are not worth a seek.
const MINIMUM_SEGMENT: f64 = 1.0;
/// Do not seek when the position is already this close to the segment end.
const END_MARGIN: f64 = 0.5;
/// Segments recorded against a different cut of the video are ignored.
const DURATION_TOLERANCE: f64 = 2.0;
/// Upper bound on segments kept for one video.
const SEGMENT_LIMIT: usize = 64;

/// One sponsor span in seconds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segment {
    /// Start, finite and non-negative.
    pub start: f64,
    /// End, at least one second after the start.
    pub end: f64,
    /// Duration of the video the segment was recorded against, if reported.
    pub video_duration: Option<f64>,
}

/// One video in a hash-prefix answer.
#[derive(Deserialize)]
struct Video {
    /// Provider video ID.
    #[serde(rename = "videoID")]
    video_id: String,
    /// Reported segments.
    #[serde(default)]
    segments: Vec<Reported>,
}

/// One reported segment.
#[derive(Deserialize)]
struct Reported {
    /// `[start, end]` in seconds.
    segment: [f64; 2],
    /// Segment category.
    category: String,
    /// Requested action.
    #[serde(rename = "actionType", default)]
    action_type: Option<String>,
    /// Video duration at submission; zero when unknown.
    #[serde(rename = "videoDuration", default)]
    video_duration: Option<f64>,
}

/// Fetch the sponsor segments to skip for one validated video ID.
///
/// # Errors
/// Returns `InvalidSelection` for a noncanonical ID.
/// Returns `Cancelled` once `abort` reports true and `Unavailable` for any service failure.
/// spec: docs/specs/youtube-source.spec.md#community-services
pub fn segments(
    video_id: &str,
    abort: &(dyn Fn() -> bool + Sync),
) -> Result<Vec<Segment>, CommunityError> {
    if !super::valid_id(video_id) {
        return Err(CommunityError::InvalidSelection);
    }
    let mut url = url::Url::parse(SEGMENTS_URL)
        .and_then(|base| base.join(&super::hash_prefix(video_id)))
        .map_err(|_| CommunityError::Unavailable)?;
    let _ = url
        .query_pairs_mut()
        .append_pair("categories", r#"["sponsor"]"#)
        .append_pair("actionTypes", r#"["skip"]"#);
    let response = http::get(&url, SEGMENTS_LIMIT, abort)?;
    match response.status {
        404 => Ok(Vec::new()),
        _ if response.is_success() => parse(&response.body, video_id),
        _ => Err(CommunityError::Unavailable),
    }
}

/// Keep the selected video's valid sponsor skips, ordered by start.
fn parse(body: &[u8], video_id: &str) -> Result<Vec<Segment>, CommunityError> {
    let videos: Vec<Video> =
        serde_json::from_slice(body).map_err(|_| CommunityError::Unavailable)?;
    let mut kept: Vec<Segment> = videos
        .into_iter()
        .filter(|video| video.video_id == video_id)
        .flat_map(|video| video.segments)
        .filter(|reported| {
            reported.category == "sponsor"
                && reported
                    .action_type
                    .as_deref()
                    .is_none_or(|action| action == "skip")
        })
        .filter_map(|reported| {
            let [start, end] = reported.segment;
            let valid = start.is_finite()
                && end.is_finite()
                && start >= 0.0
                && end - start >= MINIMUM_SEGMENT;
            valid.then_some(Segment {
                start,
                end,
                video_duration: reported
                    .video_duration
                    .filter(|duration| duration.is_finite() && *duration > 0.0),
            })
        })
        .take(SEGMENT_LIMIT)
        .collect();
    kept.sort_by(|left, right| left.start.total_cmp(&right.start));
    Ok(kept)
}

/// Decide seeks for one playback session; each segment is skipped at most once.
#[derive(Debug)]
pub struct Skipper {
    /// Segments not yet skipped.
    pending: Vec<Segment>,
}

impl Skipper {
    /// Start a session with the fetched segments.
    #[must_use]
    pub fn new(segments: Vec<Segment>) -> Self {
        Self { pending: segments }
    }

    /// Return the seek target in seconds when the confirmed `position` lies inside a pending segment.
    pub fn target(&mut self, position: f64, duration: Option<f64>) -> Option<f64> {
        let index = self.pending.iter().position(|segment| {
            let same_cut = match (segment.video_duration, duration) {
                (Some(recorded), Some(playing)) => (recorded - playing).abs() <= DURATION_TOLERANCE,
                _ => true,
            };
            same_cut && segment.start <= position && position < segment.end - END_MARGIN
        })?;
        Some(self.pending.remove(index).end)
    }
}

#[cfg(test)]
mod tests {
    //! Segment parsing and skip decisions, offline.
    use super::*;

    /// Reject malformed IDs before evaluating the cancellation token or opening a connection.
    #[test]
    fn invalid_selection() {
        for id in ["", "too-short", "abcdefghij/", "abcdefghij%"] {
            assert_eq!(
                segments(id, &|| true),
                Err(CommunityError::InvalidSelection)
            );
        }
    }

    /// Two sponsor segments of the selected video, one too short, one another category.
    const ANSWER: &[u8] = br#"[
        {"videoID": "Other123456", "segments": [{"segment": [0, 50], "category": "sponsor", "actionType": "skip"}]},
        {"videoID": "Ab9_-123456", "hash": "x", "segments": [
            {"segment": [120.0, 150.0], "category": "sponsor", "actionType": "skip", "videoDuration": 600.0, "UUID": "b"},
            {"segment": [10.0, 30.0], "category": "sponsor", "actionType": "skip", "videoDuration": 0, "UUID": "a"},
            {"segment": [40.0, 40.5], "category": "sponsor", "actionType": "skip"},
            {"segment": [60.0, 90.0], "category": "intro", "actionType": "skip"},
            {"segment": [70.0, 95.0], "category": "sponsor", "actionType": "mute"}
        ]}
    ]"#;

    /// Only the selected video's sponsor skips of a useful length remain, in time order.
    #[test]
    fn keeps_selected_sponsor_skips_in_order() {
        assert_eq!(
            parse(ANSWER, "Ab9_-123456").unwrap(),
            [
                Segment {
                    start: 10.0,
                    end: 30.0,
                    video_duration: None
                },
                Segment {
                    start: 120.0,
                    end: 150.0,
                    video_duration: Some(600.0)
                },
            ]
        );
        assert_eq!(
            parse(b"{}", "Ab9_-123456").unwrap_err(),
            CommunityError::Unavailable
        );
    }

    /// Each segment is skipped once, at the confirmed position, unless recorded for another cut.
    #[test]
    fn skips_each_segment_once_inside_its_span() {
        let mut skipper = Skipper::new(parse(ANSWER, "Ab9_-123456").unwrap());
        assert_eq!(skipper.target(9.9, Some(600.0)), None);
        assert_eq!(skipper.target(29.6, Some(600.0)), None);
        assert_eq!(skipper.target(10.0, Some(600.0)), Some(30.0));
        assert_eq!(skipper.target(15.0, Some(600.0)), None);
        assert_eq!(skipper.target(130.0, Some(610.0)), None);
        assert_eq!(skipper.target(130.0, Some(601.0)), Some(150.0));
    }

    /// Cancellation stops the lookup before any request.
    #[test]
    fn honours_cancellation() {
        assert_eq!(
            segments("Ab9_-123456", &|| true).unwrap_err(),
            CommunityError::Cancelled
        );
    }
}
