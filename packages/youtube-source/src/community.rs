//! Credential-free community services. Run each bounded call on a worker.
//! spec: docs/specs/youtube-source.spec.md#community-services

use sha2::{Digest, Sha256};

mod dearrow;
mod http;
mod sponsorblock;

pub use dearrow::{Branding, CommunityThumbnail, branding, thumbnail, tv_branding};
pub use http::CommunityError;
pub use sponsorblock::{Segment, SegmentAction, Skipper, segments, sponsored, tv_segments};

/// Length of a canonical video identifier in ASCII bytes.
const VIDEO_ID_LENGTH: usize = 11;

/// Community lookups require a complete identifier.
fn valid_id(id: &str) -> bool {
    id.len() == VIDEO_ID_LENGTH && crate::VideoId::try_from(id).is_ok()
}

/// Accept exactly one canonical watch URL without playlist or playback options.
/// spec: docs/specs/youtube-source.spec.md#community-services
#[must_use]
pub fn video_id(watch_url: &str) -> Option<&str> {
    watch_url
        .strip_prefix("https://www.youtube.com/watch?v=")
        .filter(|id| valid_id(id))
}

/// The lookup key community services accept instead of the video ID: the first four
/// hexadecimal characters of its SHA-256.
fn hash_prefix(video_id: &str) -> String {
    let [first, second, ..]: [u8; 32] = Sha256::digest(video_id.as_bytes()).into();
    format!("{first:02x}{second:02x}")
}

/// Community lookups carry only a four-character hash prefix of the video ID.
#[test]
fn hides_the_video_id_behind_a_hash_prefix() {
    assert_eq!(hash_prefix("Ab9_-123456"), "62be");
}
