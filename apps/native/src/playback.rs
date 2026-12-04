//! Own libmpv and render native frames into the app's existing GPUI window, with optional
//! community integrations: `SponsorBlock` skips and `DeArrow` branding.
//! spec: docs/specs/gpui-adapter.spec.md#youtube-native-playback-poc

mod dearrow;
mod http;
mod native;
mod sponsorblock;

pub(super) use dearrow::{branding, thumbnail};
use http::CommunityError;

use sha2::{Digest, Sha256};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use yaai_ui_gpui::{YouTubePlaybackControl, YouTubePlayer};

/// Maximum lifetime including extraction.
const SESSION_LIMIT: Duration = Duration::from_hours(24);
/// Worker cadence, bounding cancellation and transport latency.
const POLL_INTERVAL: Duration = Duration::from_millis(8);
/// Cadence of position reads, bounding how late a sponsor skip may start.
const POSITION_INTERVAL: Duration = Duration::from_millis(250);
/// Report progress again once the confirmed position moves this far, in seconds.
const PROGRESS_STEP: f64 = 10.0;
/// Initial SDR render size for the embedded POC.
const WIDTH: u32 = 1280;
/// Initial SDR render height for the embedded POC.
const HEIGHT: u32 = 720;
/// Free space left to the rest of the system when budgeting the playback cache.
const DISK_RESERVE: u64 = 2 << 30;
/// Length of the provider's video identifier in ASCII bytes.
const VIDEO_ID_LENGTH: usize = 11;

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

/// Where the whole-media buffer is written and how much each direction may hold.
/// INV-PLAYBACK-002
pub(super) struct DiskCache {
    /// Existing directory for libmpv's temporary cache files, as the UTF-8 option value.
    directory: String,
    /// Byte limit for data ahead of, and separately behind, the playback position.
    per_direction: u64,
}

/// Split the free space after the reserve between read-ahead and played data.
/// `None` when nothing is left, so the total never exceeds the free space.
fn per_direction(available: u64) -> Option<u64> {
    Some(available.checked_sub(DISK_RESERVE)? / 2).filter(|bytes| *bytes > 0)
}

/// Budget the disk cache from the free space of the volume holding the platform cache directory.
/// `None` keeps libmpv's memory cache when the directory, its UTF-8 form or its free space is unknown.
/// spec: docs/specs/gpui-adapter.spec.md#youtube-native-playback-poc
fn disk_cache() -> Option<DiskCache> {
    let directory = dirs::cache_dir()?.join("yaai.os").join("playback");
    std::fs::create_dir_all(&directory).ok()?;
    let available = fs4::available_space(&directory).ok()?;
    Some(DiskCache {
        per_direction: per_direction(available)?,
        directory: directory.into_os_string().into_string().ok()?,
    })
}

/// Extract the video ID of a canonical HTTPS watch URL, with no playlist or option injection.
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

/// Admit exactly one explicitly selected video.
fn validate(watch_url: &str) -> Result<&str, PlaybackError> {
    video_id(watch_url).ok_or(PlaybackError::InvalidSelection)
}

/// The lookup key community services accept instead of the video ID: the first four
/// hexadecimal characters of its SHA-256.
fn hash_prefix(video_id: &str) -> String {
    let [first, second, ..]: [u8; 32] = Sha256::digest(video_id.as_bytes()).into();
    format!("{first:02x}{second:02x}")
}

/// Translate the app's transport vocabulary to native player commands.
fn command<T>(control: YouTubePlaybackControl, send: impl FnOnce(&[&str]) -> T) -> T {
    match control {
        YouTubePlaybackControl::Quality(id) => send(&["set", "vid", &id.to_string()]),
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

/// Positions confirmed by the player, the skips they trigger and the progress they report.
struct Tracker<'session> {
    /// Sponsor segments still to skip, once fetched.
    skipper: Option<sponsorblock::Skipper>,
    /// Last confirmed position in seconds.
    position: Option<f64>,
    /// Media duration in seconds, once known.
    duration: Option<f64>,
    /// Last position passed to `on_progress`.
    reported: Option<f64>,
    /// Receives `(position, duration)` on the worker; duration is zero until known.
    on_progress: &'session mut dyn FnMut(Duration, Duration),
}

impl<'session> Tracker<'session> {
    /// Start tracking a session with no skips.
    fn new(on_progress: &'session mut dyn FnMut(Duration, Duration)) -> Self {
        Self {
            skipper: None,
            position: None,
            duration: None,
            reported: None,
            on_progress,
        }
    }

    /// Skip these segments for the rest of the session.
    fn skip(&mut self, segments: Vec<sponsorblock::Segment>) {
        self.skipper = Some(sponsorblock::Skipper::new(segments));
    }

    /// Record one confirmed reading; return the absolute seek target of a sponsor to skip.
    fn observe(&mut self, position: f64, duration: Option<f64>) -> Option<f64> {
        if duration.is_some() {
            self.duration = duration;
        }
        self.position = Some(position);
        let target = self
            .skipper
            .as_mut()
            .and_then(|skipper| skipper.target(position, self.duration));
        if self
            .reported
            .is_none_or(|reported| (position - reported).abs() >= PROGRESS_STEP)
        {
            self.report(position);
        }
        target
    }

    /// Pass a confirmed position to the worker.
    fn report(&mut self, seconds: f64) {
        if let Ok(position) = Duration::try_from_secs_f64(seconds) {
            let duration = self
                .duration
                .and_then(|duration| Duration::try_from_secs_f64(duration).ok())
                .unwrap_or_default();
            (self.on_progress)(position, duration);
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

/// Stream one selected video into `output`, skip sponsor segments when asked, and report
/// confirmed progress.
///
/// Blocks the calling worker until playback ends, `cancelled` is set or the session limit
/// passes. `on_progress` runs on the calling thread with `(position, duration)` the player
/// confirmed, every [`PROGRESS_STEP`] seconds of movement and once more at the end; duration is
/// zero until the player knows it. Community failures never stop playback; they only remove skips.
///
/// # Errors
/// Returns redacted input, native player, cancellation or deadline errors.
/// spec: docs/specs/gpui-adapter.spec.md#youtube-native-playback-poc
pub(super) fn watch(
    watch_url: &str,
    output: &YouTubePlayer,
    skip_sponsors: bool,
    cancelled: &AtomicBool,
    on_progress: &mut dyn FnMut(Duration, Duration),
) -> Result<(), PlaybackError> {
    let video_id = validate(watch_url)?;
    if cancelled.load(Ordering::Acquire) {
        return Err(PlaybackError::Cancelled);
    }
    let mut tracker = Tracker::new(on_progress);
    let finished = AtomicBool::new(false);
    let outcome = std::thread::scope(|scope| {
        let lookup = skip_sponsors.then(|| {
            scope.spawn(|| {
                sponsorblock::segments(video_id, &|| {
                    cancelled.load(Ordering::Acquire) || finished.load(Ordering::Acquire)
                })
            })
        });
        let outcome = run(watch_url, output, cancelled, lookup, &mut tracker);
        // An unfinished lookup aborts at its next progress check, bounding the scope's join.
        finished.store(true, Ordering::Release);
        outcome
    });
    tracker.finish();
    outcome
}

/// Pending sponsor lookup, joined once it completes.
type Lookup<'scope> =
    std::thread::ScopedJoinHandle<'scope, Result<Vec<sponsorblock::Segment>, CommunityError>>;

/// Fit a reported display size inside the SDR output limit, preserving the picture aspect.
fn render_size(width: Option<i64>, height: Option<i64>) -> Option<(u32, u32)> {
    let w = u64::from(u32::try_from(width?).ok()?);
    let h = u64::from(u32::try_from(height?).ok()?);
    let width = w
        .min(3840)
        .min(w.saturating_mul(2160).checked_div(h)?)
        .max(1);
    let height = h
        .min(2160)
        .min(h.saturating_mul(3840).checked_div(w)?)
        .max(1);
    Some((u32::try_from(width).ok()?, u32::try_from(height).ok()?))
}

/// Drive one native session until it ends, applying transport controls, skips and frames.
#[expect(
    clippy::disallowed_methods,
    reason = "The native playback interpreter supplies its monotonic clock."
)]
fn run(
    watch_url: &str,
    output: &YouTubePlayer,
    cancelled: &AtomicBool,
    mut lookup: Option<Lookup<'_>>,
    tracker: &mut Tracker<'_>,
) -> Result<(), PlaybackError> {
    let generation = output.generation();
    let start = Instant::now();
    let mut player = native::Player::open(watch_url, disk_cache().as_ref())?;
    let mut resized = false;
    let (mut width, mut height) = (WIDTH, HEIGHT);
    let mut track_count = None;
    let mut qualities: std::sync::Arc<[(i64, u32)]> = std::sync::Arc::from([]);
    let mut next_sample = Duration::ZERO;
    let mut sampled = start;
    loop {
        let iteration = Instant::now();
        if cancelled.load(Ordering::Acquire) {
            return Err(PlaybackError::Cancelled);
        }
        if start.elapsed() >= SESSION_LIMIT {
            return Err(PlaybackError::TimedOut);
        }
        while let Some(control) = output.control(generation) {
            command(control, |args| player.command(args))?;
        }
        if lookup
            .as_ref()
            .is_some_and(std::thread::ScopedJoinHandle::is_finished)
            && let Some(Ok(Ok(segments))) = lookup.take().map(std::thread::ScopedJoinHandle::join)
        {
            tracker.skip(segments);
        }
        if sampled.elapsed() >= POSITION_INTERVAL {
            sampled = Instant::now();
            if let Some(position) = player.number(c"time-pos")?
                && let Some(target) = tracker.observe(position, player.number(c"duration")?)
            {
                player.command(&["seek", &target.to_string(), "absolute"])?;
            }
        }
        if player.finished()? {
            return Ok(());
        }
        if start.elapsed() >= next_sample {
            next_sample = start.elapsed().saturating_add(Duration::from_millis(200));
            let count = player.integer(c"track-list/count")?;
            if count != track_count || (qualities.is_empty() && count.unwrap_or_default() > 0) {
                qualities = player.qualities(count.unwrap_or_default())?.into();
                track_count = count;
            }
            if let Some(size) = render_size(player.integer(c"dwidth")?, player.integer(c"dheight")?)
            {
                resized |= (width, height) != size;
                (width, height) = size;
            }
            output.sample(
                generation,
                yaai_ui_gpui::YouTubeTransportState {
                    qualities: std::sync::Arc::clone(&qualities),
                    selected_track: player.integer(c"vid")?,
                    elapsed: player.number(c"time-pos")?.unwrap_or_default(),
                    buffered: player.number(c"demuxer-cache-time")?.unwrap_or_default(),
                    duration: player.number(c"duration")?.unwrap_or_default(),
                    paused: player.paused(),
                    volume: player.number(c"volume")?.unwrap_or(100.0),
                },
            );
        }
        if output.accepts_frame()
            && let Some(pixels) = player.render(width, height, resized)?
        {
            output.present(generation, width, height, pixels);
            resized = false;
        }
        std::thread::sleep(POLL_INTERVAL.saturating_sub(iteration.elapsed()));
    }
}

#[cfg(test)]
mod tests {
    //! Input, transport, skip and progress checks do not require a network or native library.
    use super::*;

    /// Reject all extra syntax before opening any native resources.
    #[test]
    fn confines_playback_to_one_video() {
        assert_eq!(
            validate("https://www.youtube.com/watch?v=Ab9_-123456"),
            Ok("Ab9_-123456")
        );
        for invalid in [
            "http://www.youtube.com/watch?v=Ab9_-123456",
            "https://youtube.com/watch?v=Ab9_-123456",
            "https://www.youtube.com/watch?v=Ab9_-12345",
            "https://www.youtube.com/watch?v=Ab9_-1234567",
            "https://www.youtube.com/watch?v=Ab9_-1234é",
            "https://www.youtube.com/watch?v=Ab9_-12345/",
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

    /// Switching the video track keeps HD pixels and bounds oversize or malformed dimensions.
    #[test]
    fn sizes_frames_for_the_current_track() {
        assert_eq!(render_size(Some(1920), Some(1080)), Some((1920, 1080)));
        assert_eq!(render_size(Some(7680), Some(4320)), Some((3840, 2160)));
        assert_eq!(render_size(Some(1440), Some(2560)), Some((1215, 2160)));
        assert_eq!(render_size(Some(0), Some(1080)), None);
        command(YouTubePlaybackControl::Quality(7), |args| {
            assert_eq!(args, ["set", "vid", "7"]);
        });
    }

    /// The cache budget leaves the reserve free and fits both directions in what remains.
    #[test]
    fn budgets_the_cache_within_free_space() {
        assert_eq!(per_direction(DISK_RESERVE + 10), Some(5));
        assert_eq!(per_direction(DISK_RESERVE + 1), None);
        assert_eq!(per_direction(DISK_RESERVE), None);
        assert_eq!(per_direction(0), None);
    }

    /// Community lookups carry only a four-character hash prefix of the video ID.
    #[test]
    fn hides_the_video_id_behind_a_hash_prefix() {
        assert_eq!(hash_prefix("Ab9_-123456"), "62be");
    }

    /// A sponsor segment is skipped once, and confirmed progress is reported in steps and at the end.
    #[test]
    fn skips_sponsors_and_reports_confirmed_progress() {
        let mut reports = Vec::new();
        let mut on_progress =
            |position: Duration, duration: Duration| reports.push((position, duration));
        let mut tracker = Tracker::new(&mut on_progress);
        assert_eq!(tracker.observe(0.0, None), None);
        tracker.skip(vec![sponsorblock::Segment {
            start: 20.0,
            end: 45.0,
            video_duration: None,
        }]);
        assert_eq!(tracker.observe(4.0, Some(600.0)), None);
        assert_eq!(tracker.observe(21.0, None), Some(45.0));
        assert_eq!(tracker.observe(21.5, None), None);
        assert_eq!(tracker.observe(45.0, None), None);
        assert_eq!(tracker.observe(47.5, None), None);
        tracker.finish();
        tracker.finish();
        drop(tracker);
        let at = |seconds, duration| {
            (
                Duration::from_secs_f64(seconds),
                Duration::from_secs(duration),
            )
        };
        assert_eq!(
            reports,
            [at(0.0, 0), at(21.0, 600), at(45.0, 600), at(47.5, 600)]
        );
    }

    /// Cancellation before opening the player returns without native resources.
    #[test]
    fn honours_cancellation_before_opening() {
        let mut reports = 0_u32;
        assert_eq!(
            watch(
                "https://www.youtube.com/watch?v=Ab9_-123456",
                &yaai_ui_gpui::YouTubePlayback::channel().1,
                true,
                &AtomicBool::new(true),
                &mut |_, _| reports = reports.saturating_add(1),
            ),
            Err(PlaybackError::Cancelled)
        );
        assert_eq!(reports, 0);
    }
}
