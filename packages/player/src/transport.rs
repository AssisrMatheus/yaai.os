//! Replayable TV playback input. The engine supplies position, duration and readiness.
//! screen: docs/screens/youtube-playback-controls.screen.md
//! spec: docs/specs/player.spec.md#remote-transport

/// Recording speeds as percentages, in display order. Live inputs have a fixed clock.
#[must_use]
pub fn rates(live: bool) -> &'static [u8] {
    if live { &[] } else { &[75, 100, 125, 150, 175] }
}

/// Seek distance per press.
const STEP_MS: i64 = 5000;

/// A single request for the active platform surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    /// Cancel opening or return to the selected video.
    Exit,
    /// Hide the topmost visible overlay and keep playing.
    Hide,
    /// Try the same title after a failure.
    Retry,
    /// Toggle current playback intent.
    Toggle,
    /// Reveal the position without changing playback.
    Reveal,
    /// Seek to a bounded position.
    Seek(i64),
    /// Inspect rates and media tracks.
    Options,
    /// Adjust output by one step.
    Volume(bool),
}

/// Remote intent after mapping the native input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Input {
    /// Leave the player.
    Back,
    /// Activate the selected transport control.
    Activate,
    /// Toggle from a dedicated media key.
    PlayPause,
    /// Inspect playback options.
    Options,
    /// Lower output.
    Quieter,
    /// Raise output.
    Louder,
    /// Seek toward the start.
    Rewind,
    /// Seek toward the end.
    Forward,
    /// Show controls only.
    Reveal,
}

/// Resolve remote input without performing transport effects. `overlay` reports a
/// dismissable overlay over started playback; hosts pass `false` during startup.
#[must_use]
pub fn press(key: Input, position: i64, duration: i64, failed: bool, overlay: bool) -> Action {
    match key {
        Input::Back if overlay && !failed => Action::Hide,
        Input::Back => Action::Exit,
        Input::Activate if failed => Action::Retry,
        _ if failed => Action::Reveal,
        Input::Activate | Input::PlayPause => Action::Toggle,
        Input::Options => Action::Options,
        Input::Louder | Input::Quieter => Action::Volume(key == Input::Louder),
        Input::Rewind | Input::Forward if duration > 0 => {
            let delta = if key == Input::Rewind {
                -STEP_MS
            } else {
                STEP_MS
            };
            Action::Seek(position.saturating_add(delta).clamp(0, duration))
        }
        Input::Rewind | Input::Forward | Input::Reveal => Action::Reveal,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No seek escapes the recording and unknown timelines cannot seek.
    #[test]
    fn seek_bounds() {
        assert_eq!(press(Input::Rewind, 47, 90, false, false), Action::Seek(0));
        assert_eq!(
            press(Input::Forward, i64::MAX, 90, false, true),
            Action::Seek(90)
        );
        assert_eq!(press(Input::Forward, 0, 0, false, false), Action::Reveal);
    }

    /// Option input never toggles the current stream.
    #[test]
    fn recording_options() {
        assert_eq!(press(Input::Options, 0, 100, false, false), Action::Options);
        assert_eq!(press(Input::Options, 0, 100, true, false), Action::Reveal);
        assert_eq!(rates(false), [75, 100, 125, 150, 175]);
        assert_eq!(rates(true), []);
    }

    /// Retry is explicit and cannot take priority over cancellation.
    #[test]
    fn cancel_and_retry() {
        assert_eq!(press(Input::Back, 0, 0, true, false), Action::Exit);
        assert_eq!(press(Input::Back, 0, 0, true, true), Action::Exit);
        assert_eq!(press(Input::Activate, 0, 0, true, true), Action::Retry);
        assert_eq!(press(Input::Activate, 0, 0, false, false), Action::Toggle);
    }

    /// Back hides a visible overlay first, for recordings and live alike, and exits
    /// only once nothing is shown.
    #[test]
    fn back_hides_before_exit() {
        assert_eq!(press(Input::Back, 4000, 90_000, false, true), Action::Hide);
        assert_eq!(press(Input::Back, 4000, 0, false, true), Action::Hide);
        assert_eq!(press(Input::Back, 4000, 90_000, false, false), Action::Exit);
        assert_eq!(press(Input::Back, 0, 0, false, false), Action::Exit);
    }
}
