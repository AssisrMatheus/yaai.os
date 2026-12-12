//! Authenticated playback reports for one direct stream.
//! The caller owns one timeline per opened title and forwards observed media
//! clock samples. Read-ahead never reaches this module.
//! spec: docs/specs/jellyfin-source.spec.md#playback-reports

use std::time::Duration;

use serde_json::json;

use super::{Error, Jellyfin, catalogue::ItemId, playback::SourceId, valid_id};

/// Jellyfin position unit: 100 ns ticks per millisecond.
const TICKS_PER_MS: u64 = 10_000;

/// Observed player state for a report.
/// spec: docs/specs/jellyfin-source.spec.md#playback-reports
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackState {
    /// The media clock is advancing.
    Playing,
    /// The media clock is held.
    Paused,
    /// Playback ended; the last report of a timeline.
    Stopped,
}

/// Server-visible progress of one timeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// No start accepted yet.
    Pending,
    /// The server accepted the start report.
    Started,
    /// A stop was attempted. The timeline accepts nothing further.
    Ended,
}

/// Delivery reported to the server for the timeline's current session.
/// spec: docs/specs/jellyfin-source.spec.md#playback-reports
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Method {
    /// Original static stream.
    DirectPlay,
    /// Server remux of the original streams.
    DirectStream,
    /// Server conversion of at least one stream.
    Transcode,
}

impl Method {
    /// Jellyfin `PlayMethod` name.
    const fn name(self) -> &'static str {
        match self {
            Self::DirectPlay => "DirectPlay",
            Self::DirectStream => "DirectStream",
            Self::Transcode => "Transcode",
        }
    }
}

/// Play session chosen by the caller for one open.
#[derive(Debug, Clone, PartialEq, Eq)]
struct PlaySession(String);

/// Planned effect of one report, decided without I/O.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    /// Post to `path`, then enter `done` on success or `failed` on failure.
    Send {
        /// Playstate route below the configured base.
        path: &'static str,
        /// Phase after an accepted report.
        done: Phase,
        /// Phase after a failed report.
        failed: Phase,
    },
    /// Send nothing and enter this phase.
    Refuse(Phase),
}

/// Transition for one observed state. A stop always ends the timeline.
/// spec: docs/specs/jellyfin-source.spec.md#playback-reports
const fn next(phase: Phase, state: PlaybackState) -> Step {
    match (phase, state) {
        (Phase::Pending, PlaybackState::Playing) => Step::Send {
            path: "Sessions/Playing",
            done: Phase::Started,
            failed: Phase::Pending,
        },
        (Phase::Started, PlaybackState::Playing | PlaybackState::Paused) => Step::Send {
            path: "Sessions/Playing/Progress",
            done: Phase::Started,
            failed: Phase::Started,
        },
        (Phase::Started, PlaybackState::Stopped) => Step::Send {
            path: "Sessions/Playing/Stopped",
            done: Phase::Ended,
            failed: Phase::Ended,
        },
        (Phase::Pending, PlaybackState::Paused) => Step::Refuse(Phase::Pending),
        (Phase::Pending | Phase::Ended, PlaybackState::Stopped)
        | (Phase::Ended, PlaybackState::Playing | PlaybackState::Paused) => {
            Step::Refuse(Phase::Ended)
        }
    }
}

/// One opened title's report sequence, bound to the first valid play session.
/// spec: docs/specs/jellyfin-source.spec.md#playback-reports
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Timeline {
    /// Reported item.
    item: ItemId,
    /// Media source chosen for the direct stream.
    source: SourceId,
    /// Play session fixed by the first valid report.
    session: Option<PlaySession>,
    /// Report progress.
    phase: Phase,
    /// Delivery reported for the bound session.
    method: Method,
}

impl Timeline {
    /// Begin an unbound timeline for the item and source just opened.
    #[must_use]
    pub const fn new(item: ItemId, source: SourceId) -> Self {
        Self {
            item,
            source,
            session: None,
            phase: Phase::Pending,
            method: Method::DirectPlay,
        }
    }

    /// Whether a stop has been attempted.
    #[must_use]
    pub fn ended(&self) -> bool {
        self.phase == Phase::Ended
    }

    /// Abandon the timeline without a report, for example when the player
    /// fails before playback starts.
    pub const fn end(&mut self) {
        self.phase = Phase::Ended;
    }

    /// Reported item.
    pub(crate) const fn item(&self) -> &ItemId {
        &self.item
    }

    /// Media source of the opened title.
    pub(crate) const fn source(&self) -> &SourceId {
        &self.source
    }

    /// Whether `session` differs from the bound one and no accepted start
    /// awaits its stop, so a new attempt may take over.
    /// spec: docs/specs/jellyfin-source.spec.md#video-alternatives
    pub(crate) fn can_rebind(&self, session: &str) -> bool {
        self.phase != Phase::Started
            && self
                .session
                .as_ref()
                .is_none_or(|PlaySession(bound)| !bound.eq_ignore_ascii_case(session))
    }

    /// Bind a new attempt's session and restart reporting with its method.
    /// The caller checks `can_rebind` and validates the session first.
    /// spec: docs/specs/jellyfin-source.spec.md#video-alternatives
    pub(crate) fn rebind(&mut self, session: &str, method: Method) {
        self.session = Some(PlaySession(session.to_owned()));
        self.phase = Phase::Pending;
        self.method = method;
    }

    /// Bind the session on first use and reject a different one later.
    fn claim(&mut self, session: &str) -> Result<(), Error> {
        if !valid_id(session) {
            return Err(Error::InvalidInput);
        }
        match &self.session {
            Some(PlaySession(bound)) if bound != session => Err(Error::InvalidInput),
            Some(_) => Ok(()),
            None => {
                self.session = Some(PlaySession(session.to_owned()));
                Ok(())
            }
        }
    }
}

/// Convert an observed position to ticks, never beyond a known duration.
/// spec: docs/specs/jellyfin-source.spec.md#playback-reports
fn ticks(position: Duration, duration: Duration) -> u64 {
    let millis = |d: Duration| u64::try_from(d.as_millis()).unwrap_or(u64::MAX);
    let position = millis(position);
    let clamped = if duration.is_zero() {
        position
    } else {
        position.min(millis(duration))
    };
    // * Jellyfin stores ticks as a signed 64-bit integer.
    clamped
        .saturating_mul(TICKS_PER_MS)
        .min(i64::MAX.unsigned_abs())
}

impl Jellyfin {
    /// Report one observed state. The first `Playing` sends the start report and
    /// later states send progress. A stop ends the timeline whether or not the
    /// server accepts it. A pause or stop before an accepted start sends nothing.
    /// spec: docs/specs/jellyfin-source.spec.md#playback-reports
    /// # Errors
    /// Returns invalid input for a bad or changed session, a report before start
    /// or after stop, or the request's authorization, HTTP or transport error.
    /// A changed session leaves the timeline untouched.
    pub fn report(
        &self,
        timeline: &mut Timeline,
        state: PlaybackState,
        position: Duration,
        duration: Duration,
        session: &str,
    ) -> Result<(), Error> {
        timeline.claim(session)?;
        let (path, done, failed) = match next(timeline.phase, state) {
            Step::Send { path, done, failed } => (path, done, failed),
            Step::Refuse(phase) => {
                timeline.phase = phase;
                return Err(Error::InvalidInput);
            }
        };
        let body = json!({
            "ItemId": timeline.item.as_ref(),
            "MediaSourceId": timeline.source.as_ref(),
            "PlaySessionId": session,
            "PositionTicks": ticks(position, duration),
            "IsPaused": state == PlaybackState::Paused,
            "PlayMethod": timeline.method.name(),
            "CanSeek": true,
        });
        let sent = self.server.endpoint(path).and_then(|url| {
            let request = self.server.client.post(url).json(&body);
            self.server.submit(request, self.authorization())
        });
        timeline.phase = if sent.is_ok() { done } else { failed };
        sent
    }
}

#[cfg(test)]
mod tests {
    //! Report sequences against an offline Jellyfin endpoint.
    use super::*;
    use reqwest::{Method, StatusCode, header::AUTHORIZATION};
    use serde_json::Value;
    use std::cell::RefCell;

    /// Reverse-proxy prefix that every report must keep.
    const BASE: &str = "https://media.invalid/jellyfin";

    thread_local! {
        /// Path and JSON body of each request seen by the fixture.
        static SEEN: RefCell<Vec<(String, Value)>> = const { RefCell::new(Vec::new()) };
        /// Status returned for each successive request.
        static STATUS: RefCell<Vec<StatusCode>> = const { RefCell::new(Vec::new()) };
    }

    /// Record a report and answer with the next queued status and no content.
    fn fixture(request: &reqwest::blocking::Request) -> (StatusCode, Vec<u8>) {
        assert_eq!(request.method(), Method::POST);
        let header = &request.headers()[AUTHORIZATION];
        assert!(header.is_sensitive());
        assert!(
            header
                .to_str()
                .unwrap()
                .ends_with(r#"Token="private-token""#)
        );
        assert_eq!(request.url().query(), None);
        let body: Value =
            serde_json::from_slice(request.body().unwrap().as_bytes().unwrap()).unwrap();
        assert!(!body.to_string().contains("private-token"));
        SEEN.with(|seen| {
            seen.borrow_mut()
                .push((request.url().path().to_owned(), body));
        });
        let status = STATUS.with(|queue| {
            let mut queue = queue.borrow_mut();
            if queue.is_empty() {
                StatusCode::NO_CONTENT
            } else {
                queue.remove(0)
            }
        });
        (status, b"ignored secret body".to_vec())
    }

    /// Fresh session and timeline with an empty request log.
    fn start(statuses: &[StatusCode]) -> (Jellyfin, Timeline) {
        SEEN.with(|seen| seen.borrow_mut().clear());
        STATUS.with(|queue| *queue.borrow_mut() = statuses.to_vec());
        let mut client = Jellyfin::restore(BASE, "tv", "user", "private-token").unwrap();
        client.server.fixture = Some(fixture);
        let timeline = Timeline::new("film".parse().unwrap(), "source".parse().unwrap());
        (client, timeline)
    }

    /// Requests sent since `start`.
    fn seen() -> Vec<(String, Value)> {
        SEEN.with(|seen| seen.borrow().clone())
    }

    /// Shorthand for a millisecond duration.
    const fn ms(value: u64) -> Duration {
        Duration::from_millis(value)
    }

    /// spec: docs/specs/jellyfin-source.spec.md#playback-reports
    #[test]
    fn first_playing_starts_then_progress_pause_and_stop_follow_on_the_configured_origin() {
        let (client, mut timeline) = start(&[]);
        let end = ms(8_000);
        for (state, at) in [
            (PlaybackState::Playing, 1_500),
            (PlaybackState::Playing, 2_500),
            (PlaybackState::Paused, 3_000),
            (PlaybackState::Playing, 3_000),
            (PlaybackState::Stopped, 9_999),
        ] {
            client
                .report(&mut timeline, state, ms(at), end, "a1b2-c3")
                .unwrap();
        }
        assert!(timeline.ended());
        let seen = seen();
        let paths: Vec<_> = seen.iter().map(|(path, _)| path.as_str()).collect();
        assert_eq!(
            paths,
            [
                "/jellyfin/Sessions/Playing",
                "/jellyfin/Sessions/Playing/Progress",
                "/jellyfin/Sessions/Playing/Progress",
                "/jellyfin/Sessions/Playing/Progress",
                "/jellyfin/Sessions/Playing/Stopped",
            ]
        );
        assert_eq!(
            seen[0].1,
            json!({"ItemId":"film","MediaSourceId":"source","PlaySessionId":"a1b2-c3",
                "PositionTicks":15_000_000,"IsPaused":false,"PlayMethod":"DirectPlay","CanSeek":true})
        );
        assert_eq!(seen[2].1["IsPaused"], true);
        assert_eq!(seen[3].1["IsPaused"], false);
        assert_eq!(seen[4].1["PositionTicks"], 80_000_000);
    }

    /// spec: docs/specs/jellyfin-source.spec.md#playback-reports
    #[test]
    fn nothing_is_sent_before_start_for_another_session_or_after_stop() {
        let (client, mut timeline) = start(&[]);
        let report = |timeline: &mut Timeline, state, session| {
            client.report(timeline, state, ms(1), ms(2), session)
        };
        assert_eq!(
            report(&mut timeline, PlaybackState::Paused, "one"),
            Err(Error::InvalidInput)
        );
        for bad in ["", "two\r\n", "x/y"] {
            assert_eq!(
                report(&mut timeline, PlaybackState::Playing, bad),
                Err(Error::InvalidInput)
            );
        }
        assert_eq!(
            report(&mut timeline, PlaybackState::Playing, "two"),
            Err(Error::InvalidInput)
        );
        assert_eq!(seen(), []);
        report(&mut timeline, PlaybackState::Playing, "one").unwrap();
        assert_eq!(
            report(&mut timeline, PlaybackState::Stopped, "stale"),
            Err(Error::InvalidInput)
        );
        assert!(!timeline.ended());
        report(&mut timeline, PlaybackState::Stopped, "one").unwrap();
        assert_eq!(
            report(&mut timeline, PlaybackState::Playing, "one"),
            Err(Error::InvalidInput)
        );
        assert_eq!(seen().len(), 2);

        let (_, mut unstarted) = start(&[]);
        assert_eq!(
            client.report(&mut unstarted, PlaybackState::Stopped, ms(1), ms(2), "one"),
            Err(Error::InvalidInput)
        );
        assert!(unstarted.ended());
        assert_eq!(seen(), []);
    }

    /// spec: docs/specs/jellyfin-source.spec.md#playback-reports
    #[test]
    fn failed_start_is_retried_and_failed_stop_still_ends_without_leaking() {
        let (client, mut timeline) = start(&[
            StatusCode::SERVICE_UNAVAILABLE,
            StatusCode::NO_CONTENT,
            StatusCode::UNAUTHORIZED,
        ]);
        let failed = client
            .report(&mut timeline, PlaybackState::Playing, ms(1), ms(0), "s")
            .unwrap_err();
        assert_eq!(failed, Error::Http(503));
        client
            .report(&mut timeline, PlaybackState::Playing, ms(2), ms(0), "s")
            .unwrap();
        let denied = client
            .report(&mut timeline, PlaybackState::Stopped, ms(3), ms(0), "s")
            .unwrap_err();
        assert_eq!(denied, Error::Unauthorized);
        assert!(timeline.ended());
        let paths: Vec<_> = seen().into_iter().map(|(path, _)| path).collect();
        assert_eq!(
            paths,
            [
                "/jellyfin/Sessions/Playing",
                "/jellyfin/Sessions/Playing",
                "/jellyfin/Sessions/Playing/Stopped",
            ]
        );
        for text in [
            format!("{failed}{failed:?}{denied}{denied:?}"),
            format!("{timeline:?}{client:?}"),
        ] {
            assert!(!text.contains("private-token") && !text.contains("secret"));
        }
    }

    /// spec: docs/specs/jellyfin-source.spec.md#playback-reports
    #[test]
    fn every_stop_ends_and_only_a_started_timeline_reports_progress() {
        use PlaybackState::{Paused, Playing, Stopped};
        for phase in [Phase::Pending, Phase::Started, Phase::Ended] {
            let ended = |step| {
                matches!(
                    step,
                    Step::Send {
                        done: Phase::Ended,
                        failed: Phase::Ended,
                        ..
                    } | Step::Refuse(Phase::Ended)
                )
            };
            assert!(ended(next(phase, Stopped)), "stop from {phase:?} must end");
        }
        assert_eq!(next(Phase::Pending, Paused), Step::Refuse(Phase::Pending));
        assert!(matches!(
            next(Phase::Pending, Playing),
            Step::Send {
                failed: Phase::Pending,
                done: Phase::Started,
                ..
            }
        ));
        assert_eq!(next(Phase::Ended, Playing), Step::Refuse(Phase::Ended));
    }

    /// spec: docs/specs/jellyfin-source.spec.md#playback-reports
    #[test]
    fn ticks_clamp_to_known_duration_and_saturate() {
        assert_eq!(ticks(ms(1_234), ms(0)), 12_340_000);
        assert_eq!(ticks(ms(5_000), ms(4_000)), 40_000_000);
        assert_eq!(
            ticks(Duration::MAX, Duration::ZERO),
            i64::MAX.unsigned_abs()
        );
        assert_eq!(ticks(Duration::from_micros(999), ms(0)), 0);
    }
}
