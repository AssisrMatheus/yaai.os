//! Validate source proposals before opening the native player.
//! spec: docs/specs/player.spec.md

use crate::{AudioFormat, Container, NativeLocator, VideoCodec, VideoFormat};
use core::fmt;

/// Track identifier scoped to its stream and media kind.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub String);

/// Audio track offered by the source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioTrack {
    /// Source identifier.
    pub id: TrackId,
    /// Delivered audio encoding.
    pub format: AudioFormat,
}

/// Accepted format of a separate native subtitle resource.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextFormat {
    /// `SubRip` text.
    Srt,
    /// Web Video Text Tracks.
    WebVtt,
}

/// How a separate text resource was prepared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextOrigin {
    /// Separate in the original media.
    External,
    /// Extracted from embedded text by the local media server.
    Extracted,
    /// Converted from embedded text by the local media server.
    Converted,
}

/// A text track the native player can render on its own surface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NativeText {
    /// Select the embedded track by its source identifier.
    Embedded,
    /// Attach a text resource by its source-resolved endpoint.
    Resource {
        /// Format accepted by the native adapter.
        format: TextFormat,
        /// Producer of this text resource.
        origin: TextOrigin,
        /// Endpoint of the prepared resource.
        locator: NativeLocator,
    },
}

/// Delivery of an offered subtitle track.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SubtitleDelivery {
    /// Native text delivery.
    Text(NativeText),
    /// Bitmap subtitles are ineligible for selection.
    Bitmap,
}

/// Track descriptor without cue data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubtitleTrack {
    /// Source identifier.
    pub id: TrackId,
    /// Source language tag, when supplied.
    pub language: Option<String>,
    /// How the source supplies this track.
    pub delivery: SubtitleDelivery,
}

/// The source's proposed treatment of subtitles in the video path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoSubtitles {
    /// Source keeps subtitles separate from the picture.
    Separate,
    /// Upstream plan includes a subtitle burn-in step.
    BurnIn,
}

/// Source proposal awaiting validation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamCandidate {
    /// Resolved native media endpoint.
    pub locator: NativeLocator,
    /// Container of the delivered stream.
    pub container: Container,
    /// Codec of the delivered video track.
    pub codec: VideoCodec,
    /// Delivered dynamic range and profile.
    pub video: VideoFormat,
    /// Upstream handling of subtitles.
    pub video_subtitles: VideoSubtitles,
    /// Available audio tracks.
    pub audio: Vec<AudioTrack>,
    /// Subtitle descriptors in source order.
    pub subtitles: Vec<SubtitleTrack>,
}

/// The household's requested subtitle track.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SubtitleSelection {
    /// Disable subtitles.
    Off,
    /// Select this source track.
    Track(TrackId),
}

/// Why a source plan or track selection was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rejection {
    /// Upstream video processing burns in subtitles.
    BurnIn,
    /// Bitmap track requested.
    Bitmap,
    /// The requested ID does not exist.
    UnknownTrack,
    /// Two tracks of the same kind share an identifier.
    DuplicateTrack,
}

impl fmt::Display for Rejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::BurnIn => "upstream plan includes subtitle burn-in",
            Self::Bitmap => "bitmap subtitles are unsupported",
            Self::UnknownTrack => "unknown track",
            Self::DuplicateTrack => "duplicate track identifier",
        })
    }
}

impl std::error::Error for Rejection {}

/// A source plan and initial selection validated together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaybackPlan {
    /// Validated candidate, immutable to consumers.
    stream: StreamCandidate,
    /// Initial selection validated against this candidate.
    selection: Option<(TrackId, NativeText)>,
}

impl StreamCandidate {
    /// Offer only text tracks, preserving source order.
    pub fn selectable_subtitles(&self) -> impl Iterator<Item = &SubtitleTrack> {
        self.subtitles
            .iter()
            .filter(|t| matches!(t.delivery, SubtitleDelivery::Text(_)))
    }

    /// Resolve a subtitle selection for the native surface.
    pub(crate) fn resolve(
        &self,
        selection: &SubtitleSelection,
    ) -> Result<Option<(&TrackId, &NativeText)>, Rejection> {
        let SubtitleSelection::Track(id) = selection else {
            return Ok(None);
        };
        let track = self
            .subtitles
            .iter()
            .find(|t| &t.id == id)
            .ok_or(Rejection::UnknownTrack)?;
        match &track.delivery {
            SubtitleDelivery::Text(text) => Ok(Some((&track.id, text))),
            SubtitleDelivery::Bitmap => Err(Rejection::Bitmap),
        }
    }

    /// Validate upstream processing and the initial track selection.
    ///
    /// # Errors
    /// Rejects burn-in, duplicate track identifiers and unavailable selections.
    pub fn validate(self, selection: &SubtitleSelection) -> Result<PlaybackPlan, Rejection> {
        if self.video_subtitles == VideoSubtitles::BurnIn {
            return Err(Rejection::BurnIn);
        }
        let mut ids = std::collections::HashSet::new();
        if !self.audio.iter().all(|track| ids.insert(&track.id)) {
            return Err(Rejection::DuplicateTrack);
        }
        ids.clear();
        if !self.subtitles.iter().all(|track| ids.insert(&track.id)) {
            return Err(Rejection::DuplicateTrack);
        }
        let selection = self
            .resolve(selection)?
            .map(|(id, text)| (id.clone(), text.clone()));
        Ok(PlaybackPlan {
            stream: self,
            selection,
        })
    }
}

impl PlaybackPlan {
    /// Source descriptions and native endpoint.
    #[must_use]
    pub fn stream(&self) -> &StreamCandidate {
        &self.stream
    }

    /// Initial native subtitle choice.
    #[must_use]
    pub fn selection(&self) -> Option<&(TrackId, NativeText)> {
        self.selection.as_ref()
    }
}
