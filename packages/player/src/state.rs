//! Plain state folded from native events.
//! spec: docs/specs/player.spec.md
use crate::{DisplayMode, PlayerError, ReceiverOutput, TrackId};
/// The tracks the engine reports it is actually outputting.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OutputTracks {
    /// The audio track being output, if any.
    pub audio: Option<TrackId>,
    /// The subtitle track being shown, if any.
    pub subtitle: Option<TrackId>,
}

/// An engine fact delivered to the screen as a message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaybackEvent {
    /// The playback position moved, in milliseconds from the start.
    PositionChanged(u64),
    /// The engine holds media up to this time, in milliseconds from the start.
    BufferedChanged(u64),
    /// The engine started or stopped buffering.
    BufferingChanged(bool),
    /// The engine changed which tracks it outputs.
    OutputChanged(OutputTracks),
    /// Playback reached the end.
    Ended,
    /// The display reported its current signal mode.
    DisplayChanged(Option<DisplayMode>),
    /// The receiver reported its current audio route.
    ReceiverChanged(Option<ReceiverOutput>),
    /// Native engine failure.
    Failed(PlayerError),
}

/// Plain playback state a screen model folds engine facts into.
///
/// `play_when_ready` is the household's intent; whether the picture moves is
/// derived from it and `buffering`, since a pause and a starved stream both
/// read as not playing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PlaybackState {
    /// Position in milliseconds from the start.
    pub position_ms: u64,
    /// Media time in milliseconds up to which the engine holds data (INV-PLAYBACK-002).
    pub buffered_ms: u64,
    /// Whether the engine is buffering.
    pub buffering: bool,
    /// Whether the household wants playback to run.
    pub play_when_ready: bool,
    /// What the engine reports it outputs.
    pub output: OutputTracks,
    /// Whether playback ended.
    pub ended: bool,
    /// Display-reported mode, when known.
    pub display: Option<DisplayMode>,
    /// Receiver-reported audio, when known.
    pub receiver: Option<ReceiverOutput>,
    /// Terminal engine failure, if reported.
    pub failure: Option<PlayerError>,
}

impl PlaybackState {
    /// Fold one engine fact into the state.
    pub fn apply(&mut self, event: PlaybackEvent) {
        match event {
            PlaybackEvent::PositionChanged(position_ms) => self.position_ms = position_ms,
            PlaybackEvent::BufferedChanged(buffered_ms) => self.buffered_ms = buffered_ms,
            PlaybackEvent::BufferingChanged(buffering) => self.buffering = buffering,
            PlaybackEvent::OutputChanged(output) => self.output = output,
            PlaybackEvent::Ended => self.ended = true,
            PlaybackEvent::DisplayChanged(mode) => self.display = mode,
            PlaybackEvent::ReceiverChanged(audio) => self.receiver = audio,
            PlaybackEvent::Failed(error) => self.failure = Some(error),
        }
    }

    /// Whether the picture is moving.
    #[must_use]
    pub fn is_playing(&self) -> bool {
        self.play_when_ready && !self.buffering && !self.ended && self.failure.is_none()
    }
}
