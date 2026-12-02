//! Play a selected `YouTube` video in an owned native player.
//! spec: docs/specs/gpui-adapter.spec.md#youtube-native-playback-poc

mod dearrow;
mod http;
mod ipc;
mod sponsorblock;

pub(super) use dearrow::{branding, thumbnail};

use sha2::{Digest, Sha256};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Upper bound on a single playback session, including format resolution.
const SESSION_LIMIT: Duration = Duration::from_hours(24);
/// Bound the delay between closing the library and stopping its player.
const POLL_INTERVAL: Duration = Duration::from_millis(50);
/// Length of the provider's video identifier in ASCII bytes.
const VIDEO_ID_LENGTH: usize = 11;
/// Give up on the IPC socket after this many polls (10 seconds).
const CONNECT_POLLS: u32 = 200;
/// Report progress again once the confirmed position moves this far.
const PROGRESS_STEP: f64 = 10.0;

/// Extract the video ID of a canonical HTTPS watch URL.
fn video_id(watch_url: &str) -> Option<&str> {
    watch_url
        .strip_prefix("https://www.youtube.com/watch?v=")
        .filter(|id| {
            id.len() == VIDEO_ID_LENGTH
                && id
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        })
}

/// The lookup key community services accept instead of the video ID: the first four
/// hexadecimal characters of its SHA-256.
fn hash_prefix(video_id: &str) -> String {
    let [first, second, ..]: [u8; 32] = Sha256::digest(video_id.as_bytes()).into();
    format!("{first:02x}{second:02x}")
}

/// Per-session choices made by the screen.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct PlaybackOptions {
    /// Skip reported sponsor segments during this session.
    pub(super) skip_sponsors: bool,
}

/// Playback progress confirmed by the player, for the account history.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Progress {
    /// Position the player last reported.
    pub(super) position: Duration,
    /// Media duration, once the player knows it.
    pub(super) duration: Option<Duration>,
}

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
fn player_command(watch_url: &str, ipc: Option<&ipc::Endpoint>) -> Result<Command, PlaybackError> {
    if video_id(watch_url).is_none() {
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
        ])
        .args(ipc.map(ipc::Endpoint::argument))
        .args(["--", watch_url])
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
    ///
    /// `idle` runs between checks and returns within the budget it is given.
    fn wait(
        &mut self,
        cancelled: &AtomicBool,
        remaining: impl Fn() -> Duration,
        mut idle: impl FnMut(Duration),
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
            idle(POLL_INTERVAL.min(budget));
        }
    }
}

/// The worker's view of a running session: IPC, sponsor skips and confirmed progress.
struct Monitor<'session> {
    /// Socket to connect to; cleared once the connection is abandoned.
    endpoint: Option<&'session ipc::Endpoint>,
    /// Live IPC connection, if any.
    connection: Option<ipc::Connection>,
    /// Connection attempts left before playing without IPC.
    connect_polls: u32,
    /// Sponsor segments still to skip, once fetched.
    skipper: Option<sponsorblock::Skipper>,
    /// Media duration in seconds, once reported.
    duration: Option<f64>,
    /// Last confirmed position in seconds.
    position: Option<f64>,
    /// Last position passed to `on_progress`.
    reported: Option<f64>,
    /// Receives confirmed progress on the worker thread.
    on_progress: &'session mut dyn FnMut(Progress),
}

impl<'session> Monitor<'session> {
    /// Start monitoring a session that serves IPC on `endpoint`, if any.
    fn new(
        endpoint: Option<&'session ipc::Endpoint>,
        on_progress: &'session mut dyn FnMut(Progress),
    ) -> Self {
        Self {
            endpoint,
            connection: None,
            connect_polls: CONNECT_POLLS,
            skipper: None,
            duration: None,
            position: None,
            reported: None,
            on_progress,
        }
    }

    /// Skip these segments for the rest of the session.
    fn skip(&mut self, segments: Vec<sponsorblock::Segment>) {
        self.skipper = Some(sponsorblock::Skipper::new(segments));
    }

    /// Spend up to `wait` connecting or reading player events.
    fn idle(&mut self, wait: Duration) {
        if self.connection.is_none()
            && let Some(endpoint) = self.endpoint
            && self.connect_polls > 0
        {
            self.connect_polls = self.connect_polls.saturating_sub(1);
            self.connection = endpoint.connect();
        }
        let Some(connection) = self.connection.as_mut() else {
            std::thread::sleep(wait);
            return;
        };
        let mut events = Vec::new();
        let outcome = connection.poll(wait, &mut events);
        for event in events {
            self.observe(event);
        }
        if outcome.is_err() {
            self.abandon();
        }
    }

    /// Track one confirmed property change, skipping and reporting as needed.
    fn observe(&mut self, event: ipc::Event) {
        match event {
            ipc::Event::Duration(seconds) => self.duration = Some(seconds),
            ipc::Event::Position(seconds) => {
                self.position = Some(seconds);
                let target = self
                    .skipper
                    .as_mut()
                    .and_then(|skipper| skipper.target(seconds, self.duration));
                if let Some(target) = target
                    && self
                        .connection
                        .as_mut()
                        .is_some_and(|connection| connection.seek(target).is_err())
                {
                    self.abandon();
                }
                if self
                    .reported
                    .is_none_or(|reported| (seconds - reported).abs() >= PROGRESS_STEP)
                {
                    self.report(seconds);
                }
            }
        }
    }

    /// Continue playback without IPC, skips or further progress.
    fn abandon(&mut self) {
        self.connection = None;
        self.endpoint = None;
    }

    /// Pass a confirmed position to the worker.
    fn report(&mut self, seconds: f64) {
        if let Ok(position) = Duration::try_from_secs_f64(seconds) {
            (self.on_progress)(Progress {
                position,
                duration: self
                    .duration
                    .and_then(|duration| Duration::try_from_secs_f64(duration).ok()),
            });
            self.reported = Some(seconds);
        }
    }

    /// Report the last confirmed position if it has not been reported yet.
    fn finish(&mut self) {
        if let Some(seconds) = self.position
            && self.reported != Some(seconds)
        {
            self.report(seconds);
        }
    }
}

/// Stream one selected video and reap its player before returning to the library.
///
/// Equivalent to [`watch`] without sponsor skips and without progress reports.
///
/// # Errors
/// Returns a redacted error for invalid input, player failure, cancellation or deadline expiry.
/// spec: docs/specs/gpui-adapter.spec.md#youtube-native-playback-poc
#[cfg(test)]
pub(super) fn play(watch_url: &str, cancelled: &AtomicBool) -> Result<(), PlaybackError> {
    watch(
        watch_url,
        PlaybackOptions::default(),
        cancelled,
        &mut |_| {},
    )
}

/// Stream one selected video, skip sponsor segments when asked, and report confirmed progress.
///
/// Blocks the calling worker until the player exits, `cancelled` is set or the session limit
/// passes, then reaps the player. `on_progress` runs on the calling thread with positions the
/// player confirmed, and once more at the end with any unreported position. Community and IPC
/// failures never stop playback; they only remove skips and progress.
///
/// # Errors
/// Returns a redacted error for invalid input, player failure, cancellation or deadline expiry.
/// spec: docs/specs/gpui-adapter.spec.md#youtube-native-playback-poc
#[expect(
    clippy::disallowed_methods,
    reason = "The external player boundary supplies the monotonic session clock."
)]
pub(super) fn watch(
    watch_url: &str,
    options: PlaybackOptions,
    cancelled: &AtomicBool,
    on_progress: &mut dyn FnMut(Progress),
) -> Result<(), PlaybackError> {
    let video_id = video_id(watch_url).ok_or(PlaybackError::InvalidSelection)?;
    // Without a socket the video still plays, only without skips and progress.
    let endpoint = ipc::Endpoint::create().ok();
    let mut command = player_command(watch_url, endpoint.as_ref())?;
    if cancelled.load(Ordering::Relaxed) {
        return Err(PlaybackError::Cancelled);
    }
    let start = Instant::now();
    let mut child = command.spawn().map_err(|_| PlaybackError::Unavailable)?;
    let mut player = Player(&mut child);
    let mut monitor = Monitor::new(endpoint.as_ref(), on_progress);
    let finished = AtomicBool::new(false);
    let outcome = std::thread::scope(|scope| {
        let mut lookup = options.skip_sponsors.then(|| {
            scope.spawn(|| {
                sponsorblock::segments(video_id, &|| {
                    cancelled.load(Ordering::Relaxed) || finished.load(Ordering::Relaxed)
                })
            })
        });
        let outcome = player.wait(
            cancelled,
            || SESSION_LIMIT.saturating_sub(start.elapsed()),
            |budget| {
                if lookup
                    .as_ref()
                    .is_some_and(std::thread::ScopedJoinHandle::is_finished)
                    && let Some(Ok(Ok(segments))) =
                        lookup.take().map(std::thread::ScopedJoinHandle::join)
                {
                    monitor.skip(segments);
                }
                monitor.idle(budget);
            },
        );
        // An unfinished lookup aborts at its next progress check, bounding the scope's join.
        finished.store(true, Ordering::Relaxed);
        outcome
    });
    drop(player);
    monitor.finish();
    outcome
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
        let command = player_command(VIDEO, None).unwrap();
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
                Player(&mut child).wait(&AtomicBool::new(cancelled), || Duration::ZERO, |_| {}),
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

    /// Community lookups carry only a four-character hash prefix of the video ID.
    #[test]
    fn hides_the_video_id_behind_a_hash_prefix() {
        assert_eq!(hash_prefix("Ab9_-123456"), "62be");
    }

    /// The player receives the session socket and still nothing but the selected video after `--`.
    #[test]
    #[cfg(unix)]
    fn passes_the_session_socket_before_the_selection() {
        let endpoint = ipc::Endpoint::create().unwrap();
        let command = player_command(VIDEO, Some(&endpoint)).unwrap();
        let args: Vec<_> = command.get_args().collect();
        let separator = args.iter().position(|arg| *arg == "--").unwrap();
        assert_eq!(
            args.get(separator.saturating_sub(1)),
            Some(&endpoint.argument().as_os_str())
        );
        assert_eq!(
            args.get(separator + 1..),
            Some(&[std::ffi::OsStr::new(VIDEO)][..])
        );
    }

    /// A sponsor segment is skipped once by seeking, and confirmed progress is reported in steps
    /// and at the end.
    #[test]
    #[cfg(unix)]
    fn skips_sponsors_and_reports_confirmed_progress() {
        use std::io::{BufRead, Write};
        let (player, ours) = std::os::unix::net::UnixStream::pair().unwrap();
        let mut reports = Vec::new();
        let mut on_progress = |progress: Progress| reports.push(progress);
        let mut monitor = Monitor::new(None, &mut on_progress);
        monitor.connection = Some(ipc::Connection::new(ours).unwrap());
        monitor.skip(vec![sponsorblock::Segment {
            start: 20.0,
            end: 45.0,
            video_duration: None,
        }]);
        let mut writer = player.try_clone().unwrap();
        for (id, data) in [
            (2, 600.0),
            (1, 0.0),
            (1, 4.0),
            (1, 21.0),
            (1, 45.0),
            (1, 47.5),
        ] {
            writeln!(
                writer,
                r#"{{"event":"property-change","id":{id},"data":{data}}}"#
            )
            .unwrap();
        }
        monitor.idle(Duration::from_secs(1));
        let mut command = String::new();
        let _ = std::io::BufReader::new(player)
            .read_line(&mut command)
            .unwrap();
        assert_eq!(command, "{\"command\":[\"seek\",45.0,\"absolute\"]}\n");
        monitor.finish();
        drop(monitor);
        let at = |seconds| Progress {
            position: Duration::from_secs_f64(seconds),
            duration: Some(Duration::from_secs(600)),
        };
        assert_eq!(reports, [at(0.0), at(21.0), at(45.0), at(47.5)]);
    }

    /// A closed IPC connection leaves playback running without skips or further progress.
    #[test]
    #[cfg(unix)]
    fn continues_without_ipc_after_the_connection_fails() {
        let (player, ours) = std::os::unix::net::UnixStream::pair().unwrap();
        let mut reports = 0_u32;
        let mut on_progress = |_: Progress| reports = reports.saturating_add(1);
        let mut monitor = Monitor::new(None, &mut on_progress);
        monitor.connection = Some(ipc::Connection::new(ours).unwrap());
        drop(player);
        monitor.idle(Duration::from_secs(1));
        assert!(monitor.connection.is_none());
        monitor.idle(Duration::from_millis(1));
        monitor.finish();
        drop(monitor);
        assert_eq!(reports, 0);
    }
}
