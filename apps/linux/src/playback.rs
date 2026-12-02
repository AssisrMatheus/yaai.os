//! Play a selected `YouTube` video in an owned native player.
//! spec: docs/specs/gpui-adapter.spec.md#youtube-native-playback-poc

use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Upper bound on a single playback session, including format resolution.
const SESSION_LIMIT: Duration = Duration::from_hours(24);
/// Bound the delay between closing the library and stopping its player.
const POLL_INTERVAL: Duration = Duration::from_millis(50);
/// Length of the provider's video identifier in ASCII bytes.
const VIDEO_ID_LENGTH: usize = 11;

/// Recoverable failures with no subprocess output, credentials or URLs attached.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum PlaybackError {
    /// The selected URL does not identify exactly one `YouTube` video.
    InvalidSelection,
    /// The player could not be launched, monitored, or play the selection.
    Unavailable,
    /// The library closed before playback finished.
    Cancelled,
    /// The player exceeded its bounded session lifetime.
    TimedOut,
}

/// Build one native player invocation for a canonical watch URL.
fn player_command(watch_url: &str) -> Result<Command, PlaybackError> {
    let valid = watch_url
        .strip_prefix("https://www.youtube.com/watch?v=")
        .is_some_and(|id| {
            id.len() == VIDEO_ID_LENGTH
                && id
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        });
    if !valid {
        return Err(PlaybackError::InvalidSelection);
    }

    let mut command = Command::new("mpv");
    let _ = command
        .args([
            "--no-config",
            "--no-load-scripts",
            "--hwdec=auto",
            "--ytdl=yes",
            "--script-opts=ytdl_hook-ytdl_path=yt-dlp",
            "--ytdl-raw-options=ignore-config=,no-playlist=,js-runtimes=node,socket-timeout=15,retries=1,extractor-retries=1",
            "--sid=no",
            "--sub-auto=no",
            "--osd-level=0",
            "--no-osc",
            "--no-load-console",
            "--no-load-stats-overlay",
            "--no-load-context-menu",
            "--no-input-default-bindings",
            "--no-input-builtin-bindings",
            concat!(
                "--input-commands=keybind ENTER 'cycle pause',keybind KP_ENTER 'cycle pause',",
                "keybind ESC quit,keybind GO_BACK quit,keybind CLOSE_WIN quit,",
                "keybind LEFT 'seek -5',keybind RIGHT 'seek 5',",
                "keybind UP 'add volume 5',keybind DOWN 'add volume -5'",
            ),
            "--",
            watch_url,
        ])
        .env_remove("YAAI_YOUTUBE_CLIENT_ID")
        .env_remove("YAAI_YOUTUBE_CLIENT_SECRET")
        .env_remove("MPV_LOG_FILE")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    Ok(command)
}

/// Own the child until it exits, even when waiting fails or the library closes.
struct Player<'child>(&'child mut Child);

impl Drop for Player<'_> {
    fn drop(&mut self) {
        // A reaped child is already stopped; kill and wait are idempotent for that handle.
        let _ = self.0.kill();
        // Drop has no error channel. Always attempt to reap even if termination raced exit.
        let _ = self.0.wait();
    }
}

impl Player<'_> {
    /// Observe process completion, cancellation and the session deadline off the UI thread.
    fn wait(
        &mut self,
        cancelled: &AtomicBool,
        remaining: impl Fn() -> Duration,
    ) -> Result<(), PlaybackError> {
        loop {
            if cancelled.load(Ordering::Relaxed) {
                return Err(PlaybackError::Cancelled);
            }
            if let Some(status) = self.0.try_wait().map_err(|_| PlaybackError::Unavailable)? {
                return if status.success() {
                    Ok(())
                } else {
                    Err(PlaybackError::Unavailable)
                };
            }
            let budget = remaining();
            if budget.is_zero() {
                return Err(PlaybackError::TimedOut);
            }
            std::thread::sleep(POLL_INTERVAL.min(budget));
        }
    }
}

/// Stream one selected video and reap its player before returning to the library.
///
/// # Errors
/// Returns a redacted error for invalid input, player failure, cancellation or deadline expiry.
/// spec: docs/specs/gpui-adapter.spec.md#youtube-native-playback-poc
#[expect(
    clippy::disallowed_methods,
    reason = "The external player boundary supplies the monotonic session clock."
)]
pub(super) fn play(watch_url: &str, cancelled: &AtomicBool) -> Result<(), PlaybackError> {
    let mut command = player_command(watch_url)?;
    if cancelled.load(Ordering::Relaxed) {
        return Err(PlaybackError::Cancelled);
    }
    let start = Instant::now();
    let mut child = command.spawn().map_err(|_| PlaybackError::Unavailable)?;
    Player(&mut child).wait(cancelled, || SESSION_LIMIT.saturating_sub(start.elapsed()))
}

#[cfg(test)]
mod tests {
    //! Validate the command boundary and the subprocess lifetime without a network connection.
    use super::*;

    /// One canonical selection covering both punctuation characters.
    const VIDEO: &str = "https://www.youtube.com/watch?v=Ab9_-123456";

    /// Only one video can reach mpv and the OAuth configuration is removed from its environment.
    #[test]
    fn confines_player_to_selected_video() {
        let command = player_command(VIDEO).unwrap();
        let args: Vec<_> = command.get_args().collect();
        assert_eq!(args.last(), Some(&std::ffi::OsStr::new(VIDEO)));
        for flag in [
            "--no-config",
            "--hwdec=auto",
            "--ytdl=yes",
            "--ytdl-raw-options=ignore-config=,no-playlist=,js-runtimes=node,socket-timeout=15,retries=1,extractor-retries=1",
        ] {
            assert!(args.contains(&std::ffi::OsStr::new(flag)), "{flag}");
        }
        for key in ["YAAI_YOUTUBE_CLIENT_ID", "YAAI_YOUTUBE_CLIENT_SECRET"] {
            assert!(
                command
                    .get_envs()
                    .any(|(name, value)| name == key && value.is_none())
            );
        }
        for invalid in [
            "http://www.youtube.com/watch?v=Ab9_-123456",
            "https://youtube.com/watch?v=Ab9_-123456",
            "https://www.youtube.com/watch?v=Ab9_-12345",
            "https://www.youtube.com/watch?v=Ab9_-1234567",
            "https://www.youtube.com/watch?v=Ab9_-1234é",
            "https://www.youtube.com/watch?v=Ab9_-12345/",
            "https://www.youtube.com/watch?v=Ab9_-123456&list=1",
        ] {
            assert_eq!(
                play(invalid, &AtomicBool::new(false)),
                Err(PlaybackError::InvalidSelection)
            );
        }
        assert_eq!(
            play(VIDEO, &AtomicBool::new(true)),
            Err(PlaybackError::Cancelled)
        );
    }

    /// Stop a still-running subprocess both on cancellation and when the injected budget expires.
    #[test]
    fn interrupts_running_player() {
        for (cancelled, expected) in [
            (true, PlaybackError::Cancelled),
            (false, PlaybackError::TimedOut),
        ] {
            let mut child = Command::new("sleep").arg("60").spawn().unwrap();
            assert_eq!(
                Player(&mut child).wait(&AtomicBool::new(cancelled), || Duration::ZERO),
                Err(expected)
            );
            assert!(
                child
                    .try_wait()
                    .unwrap()
                    .is_some_and(|exit| !exit.success())
            );
        }
    }
}
