//! Headless contract for native playback negotiation, control and engine facts.
//! spec: docs/specs/player.spec.md

/// Portable ASS/SSA dialogue styling for native text renderers.
/// spec: docs/specs/player.spec.md#styled-dialogue
/// INV-PLAYBACK-001
pub mod ass;
mod format;
/// Synchronized music text and karaoke progress.
/// spec: docs/specs/player.spec.md#timed-lyrics
pub mod lyrics;
mod plan;
/// Portable single-frame Matroska clip assembly for seek previews.
/// spec: docs/specs/player.spec.md#matroska-sync-sample
pub mod preview;
mod state;
/// Remote commands shared by native hosts.
pub mod transport;

pub use format::{
    AudioCodec, AudioFormat, Container, DisplayMode, NativeLocator, ReceiverOutput, VideoCodec,
    VideoFormat,
};
pub use plan::{
    AudioTrack, NativeText, PlaybackPlan, Rejection, StreamCandidate, SubtitleDelivery,
    SubtitleSelection, SubtitleTrack, TextFormat, TextOrigin, TrackId, VideoSubtitles,
};
pub use state::{OutputTracks, PlaybackEvent, PlaybackState};

/// A command emitted by a headless playback behaviour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlayerCommand {
    /// Change play/pause intent.
    PlayWhenReady(bool),
    /// Seek to an absolute position in milliseconds.
    Seek(u64),
    /// Select an audio track from the open stream.
    Audio(TrackId),
    /// Select native text or disable subtitles.
    Subtitles(SubtitleSelection),
}

/// A command resolved against the active stream for the adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NativeCommand<'a> {
    /// Change play/pause intent.
    PlayWhenReady(bool),
    /// Seek to an absolute position in milliseconds.
    Seek(u64),
    /// Select this audio track.
    Audio(&'a AudioTrack),
    /// Disable subtitles or render the selected text on the native surface.
    Subtitles(Option<(&'a TrackId, &'a NativeText)>),
}

/// Backend-neutral engine or selection failure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerError {
    /// Validation refused the candidate or command.
    Rejected(Rejection),
    /// The native engine cannot play the stream.
    Unsupported,
    /// The native engine failed.
    Failed,
}

impl core::fmt::Display for PlayerError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Rejected(reason) => reason.fmt(f),
            Self::Unsupported => f.write_str("stream not supported by the player"),
            Self::Failed => f.write_str("player failed"),
        }
    }
}
impl std::error::Error for PlayerError {}

/// Native adapter operated by the effect runner.
pub trait PlayerControl {
    /// Open a validated stream with its initial subtitle selection.
    ///
    /// # Errors
    /// Reports an engine failure or unsupported format.
    fn open(&mut self, plan: &PlaybackPlan) -> Result<(), PlayerError>;

    /// Apply a resolved command to the active stream.
    ///
    /// # Errors
    /// Reports an engine failure or unsupported operation.
    fn command(&mut self, command: NativeCommand<'_>) -> Result<(), PlayerError>;
}

/// Exclusive control of the adapter and its active source plan.
#[derive(Debug)]
pub struct PlayerSession<'a, P> {
    /// Active engine.
    player: &'a mut P,
    /// Plan that the engine successfully opened.
    plan: PlaybackPlan,
}

impl<'a, P: PlayerControl> PlayerSession<'a, P> {
    /// Validate the source plan before calling the native adapter.
    ///
    /// # Errors
    /// Returns a rejection before dispatch or the native open error.
    pub fn open(
        player: &'a mut P,
        candidate: StreamCandidate,
        selection: &SubtitleSelection,
    ) -> Result<Self, PlayerError> {
        let plan = candidate
            .validate(selection)
            .map_err(PlayerError::Rejected)?;
        player.open(&plan)?;
        Ok(Self { player, plan })
    }

    /// Resolve track commands against this session and dispatch.
    ///
    /// # Errors
    /// Reports an invalid selection or an adapter failure.
    pub fn command(&mut self, command: &PlayerCommand) -> Result<(), PlayerError> {
        let stream = self.plan.stream();
        let native = match command {
            PlayerCommand::PlayWhenReady(play) => NativeCommand::PlayWhenReady(*play),
            PlayerCommand::Seek(ms) => NativeCommand::Seek(*ms),
            PlayerCommand::Audio(id) => NativeCommand::Audio(
                stream
                    .audio
                    .iter()
                    .find(|t| &t.id == id)
                    .ok_or(PlayerError::Rejected(Rejection::UnknownTrack))?,
            ),
            PlayerCommand::Subtitles(selection) => {
                NativeCommand::Subtitles(stream.resolve(selection).map_err(PlayerError::Rejected)?)
            }
        };
        self.player.command(native)
    }
}
