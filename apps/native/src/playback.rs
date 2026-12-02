//! Own libmpv and render native frames into the app's existing GPUI window.
//! spec: docs/specs/gpui-adapter.spec.md#youtube-native-playback-poc

mod native;

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use yaai_ui_gpui::{YouTubePlaybackControl, YouTubePlayer};

/// Maximum lifetime including extraction.
const SESSION_LIMIT: Duration = Duration::from_hours(24);
/// Worker cadence, bounding cancellation and transport latency.
const POLL_INTERVAL: Duration = Duration::from_millis(8);
/// Fixed SDR render size for the embedded POC.
const WIDTH: u32 = 1280;
/// Fixed SDR render height for the embedded POC.
const HEIGHT: u32 = 720;

/// Redacted failures at the native playback boundary.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum PlaybackError {
    /// Selection was not exactly one canonical video.
    InvalidSelection,
    /// Bundled native player failed or is unavailable.
    Unavailable,
    /// The viewer dismissed playback or closed the app.
    Cancelled,
    /// The bounded session expired.
    TimedOut,
}

/// Admit exactly one explicitly selected video, with no playlist or option injection.
fn validate(watch_url: &str) -> Result<(), PlaybackError> {
    if watch_url
        .strip_prefix("https://www.youtube.com/watch?v=")
        .is_some_and(|id| {
            id.len() == 11
                && id
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        })
    {
        Ok(())
    } else {
        Err(PlaybackError::InvalidSelection)
    }
}

/// Translate the app's transport vocabulary to native player commands.
fn command<T>(control: YouTubePlaybackControl, send: impl FnOnce(&[&str]) -> T) -> T {
    match control {
        YouTubePlaybackControl::Pause => send(&["cycle", "pause"]),
        YouTubePlaybackControl::SeekBackward => send(&["seek", "-5"]),
        YouTubePlaybackControl::SeekForward => send(&["seek", "5"]),
        YouTubePlaybackControl::SeekFraction(position) => send(&[
            "seek",
            &(position.clamp(0., 1.) * 100.).to_string(),
            "absolute-percent+exact",
        ]),
        YouTubePlaybackControl::Louder => send(&["add", "volume", "5"]),
        YouTubePlaybackControl::Quieter => send(&["add", "volume", "-5"]),
    }
}

/// Stream one selected video, forwarding bounded immutable pictures to the renderer.
///
/// # Errors
/// Returns redacted input, native player, cancellation or deadline errors.
/// spec: docs/specs/gpui-adapter.spec.md#youtube-native-playback-poc
#[expect(
    clippy::disallowed_methods,
    reason = "The native playback interpreter supplies its monotonic clock."
)]
pub(super) fn play(
    watch_url: &str,
    cancelled: &AtomicBool,
    output: &YouTubePlayer,
) -> Result<(), PlaybackError> {
    validate(watch_url)?;
    if cancelled.load(Ordering::Acquire) {
        return Err(PlaybackError::Cancelled);
    }
    let generation = output.generation();
    let start = Instant::now();
    let mut player = native::Player::open(watch_url)?;
    let mut pixels = vec![0; (WIDTH as usize).saturating_mul(HEIGHT as usize)];
    let mut next_sample = Duration::ZERO;
    loop {
        if cancelled.load(Ordering::Acquire) {
            return Err(PlaybackError::Cancelled);
        }
        if start.elapsed() >= SESSION_LIMIT {
            return Err(PlaybackError::TimedOut);
        }
        while let Some(control) = output.control(generation) {
            command(control, |args| player.command(args))?;
        }
        if player.finished()? {
            return Ok(());
        }
        if start.elapsed() >= next_sample {
            next_sample = start.elapsed().saturating_add(Duration::from_millis(200));
            output.sample(
                generation,
                yaai_ui_gpui::YouTubeTransportState {
                    elapsed: player.number(c"time-pos").unwrap_or_default(),
                    duration: player.number(c"duration").unwrap_or_default(),
                    paused: player.paused(),
                    volume: player.number(c"volume").unwrap_or(100.0),
                },
            );
        }
        if player.render(WIDTH, HEIGHT, &mut pixels)? {
            output.present(generation, WIDTH, HEIGHT, &pixels);
        }
        std::thread::sleep(POLL_INTERVAL);
    }
}

#[cfg(test)]
mod tests {
    //! Input and transport checks do not require a network or native library.
    use super::*;

    /// Reject all extra syntax before opening any native resources.
    #[test]
    fn confines_playback_to_one_video() {
        assert_eq!(
            validate("https://www.youtube.com/watch?v=Ab9_-123456"),
            Ok(())
        );
        for invalid in [
            "http://www.youtube.com/watch?v=Ab9_-123456",
            "https://youtube.com/watch?v=Ab9_-123456",
            "https://www.youtube.com/watch?v=Ab9_-12345",
            "https://www.youtube.com/watch?v=Ab9_-1234567",
            "https://www.youtube.com/watch?v=Ab9_-1234é",
            "https://www.youtube.com/watch?v=Ab9_-123456&list=1",
        ] {
            assert_eq!(validate(invalid), Err(PlaybackError::InvalidSelection));
        }
        for (control, expected) in [
            (YouTubePlaybackControl::Pause, &["cycle", "pause"][..]),
            (YouTubePlaybackControl::SeekBackward, &["seek", "-5"]),
            (YouTubePlaybackControl::SeekForward, &["seek", "5"]),
            (YouTubePlaybackControl::Louder, &["add", "volume", "5"]),
            (YouTubePlaybackControl::Quieter, &["add", "volume", "-5"]),
            (
                YouTubePlaybackControl::SeekFraction(0.25),
                &["seek", "25", "absolute-percent+exact"],
            ),
        ] {
            command(control, |args| assert_eq!(args, expected));
        }
    }
}
