//! Remote input and service results for the liked-videos screen.
//! screen: docs/screens/youtube-library.screen.md

use std::time::{Duration, Instant};

/// One operation submitted to the session-owning worker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum YouTubeRequest {
    /// Restore saved authorization on screen entry.
    Restore,
    /// Request a new device grant.
    SignIn,
    /// Check the pending grant once.
    Poll,
    /// Fetch the first page or a continuation.
    Page(Option<String>),
    /// Stream one explicitly activated video on the native player.
    Play(String),
    /// Forget the session.
    SignOut,
}

/// One selectable video from the viewer's liked collection.
#[derive(Clone, Debug)]
pub struct YouTubeVideo {
    /// Provider title.
    pub title: String,
    /// Optional provider thumbnail.
    pub thumbnail_url: Option<String>,
    /// Validated canonical watch URL.
    pub watch_url: String,
}

/// Worker response without account credentials.
#[derive(Debug)]
pub enum YouTubeReply {
    /// Display the human-readable device grant.
    Code {
        /// Provider verification address.
        url: String,
        /// User-facing verification code.
        code: String,
        /// Minimum polling interval.
        interval: Duration,
        /// Lifetime of the device code.
        expires_in: Duration,
    },
    /// Await the next polling interval.
    Pending,
    /// Extend the polling interval.
    SlowDown,
    /// The worker now holds a session.
    Authorized,
    /// One page of explicitly liked videos.
    Page {
        /// Items in provider order.
        videos: Vec<YouTubeVideo>,
        /// Continuation for the next page.
        next: Option<String>,
    },
    /// Viewer declined the grant.
    Denied,
    /// Grant or session expired.
    Expired,
    /// Recoverable service failure.
    Failed,
    /// Newly issued authorization needs a storage retry.
    SaveFailed,
    /// OAuth client settings are missing.
    Configuration,
    /// Worker cleared its session.
    SignedOut,
    /// Native playback ended or was dismissed.
    Played,
    /// Native playback could not complete; retain the library for retry.
    PlaybackFailed,
}

/// Information shown above the controls.
#[derive(Debug)]
pub(super) enum Status {
    /// Ready to sign in.
    SignedOut,
    /// Active worker call.
    Working,
    /// Device grant awaiting consent.
    Code(String, String),
    /// Current page.
    Ready,
    /// Native player owns playback while the page remains available.
    Playing,
    /// Playback failed without losing the current page.
    PlaybackFailed,
    /// Service returned an error.
    Failed,
    /// Authentication expired.
    Expired,
    /// Consent was refused.
    Denied,
    /// Missing client credentials.
    Configuration,
}

/// A user action, independent of its input device.
#[derive(Debug, Clone)]
pub(super) enum Action {
    /// Start or retry a worker operation.
    Request(YouTubeRequest),
    /// Open the provider after explicit confirmation.
    Open(String),
}

/// Back dismisses playback before it can close the library.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Back {
    /// Cancel the owned native player and retain the page.
    CancelPlayback,
    /// Close the library when no player is active.
    Close,
}

/// Model shared by pointer and remote interactions.
#[derive(Debug)]
pub(super) struct Model {
    /// Current presentation.
    pub(super) status: Status,
    /// Visible page data.
    pub(super) videos: Vec<YouTubeVideo>,
    /// Next page cursor.
    next: Option<String>,
    /// Active row.
    pub(super) focus: usize,
    /// Operation to repeat on failure.
    pub(super) request: YouTubeRequest,
    /// Mutable server-directed poll interval.
    pub(super) interval: Duration,
    /// Monotonic expiry of this grant.
    pub(super) deadline: Option<Instant>,
}

impl Default for Model {
    fn default() -> Self {
        Self {
            status: Status::SignedOut,
            videos: Vec::new(),
            next: None,
            focus: 0,
            request: YouTubeRequest::SignIn,
            interval: Duration::ZERO,
            deadline: None,
        }
    }
}

impl Model {
    /// Translate transport input only while the native player owns the screen.
    pub(super) fn playback_control(
        &self,
        key: yaai_sample_library::Key,
    ) -> Option<super::YouTubePlaybackControl> {
        use super::YouTubePlaybackControl as Control;
        use yaai_sample_library::Key;
        if !matches!(self.status, Status::Playing) {
            return None;
        }
        match key {
            Key::Ok => Some(Control::Pause),
            Key::Left => Some(Control::SeekBackward),
            Key::Right => Some(Control::SeekForward),
            Key::Up => Some(Control::Louder),
            Key::Down => Some(Control::Quieter),
            Key::Back => None,
        }
    }

    /// Resolve Back independently of which native window received the key.
    pub(super) fn back(&self) -> Back {
        if matches!(self.status, Status::Playing) {
            Back::CancelPlayback
        } else {
            Back::Close
        }
    }

    /// Count rows in the current state.
    pub(super) fn count(&self) -> usize {
        match self.status {
            Status::Playing => self.videos.len(),
            Status::Ready | Status::PlaybackFailed => self
                .videos
                .len()
                .saturating_add(usize::from(self.next.is_some()))
                .saturating_add(1),
            Status::Working | Status::Configuration => 0,
            Status::SignedOut
            | Status::Code(..)
            | Status::Failed
            | Status::Expired
            | Status::Denied => 1,
        }
    }

    /// Move remote or pointer focus within the current control bounds.
    pub(super) fn focus_on(&mut self, index: usize) {
        if matches!(self.status, Status::Playing) {
            return;
        }
        self.focus = index.min(self.count().saturating_sub(1));
    }

    /// Resolve one activation from the same projection used for rendering.
    pub(super) fn action(&self, index: usize) -> Option<Action> {
        if index >= self.count() {
            return None;
        }
        Some(match &self.status {
            Status::Code(url, _) => Action::Open(url.clone()),
            Status::Ready | Status::PlaybackFailed => {
                if let Some(video) = self.videos.get(index) {
                    Action::Request(YouTubeRequest::Play(video.watch_url.clone()))
                } else if index == self.videos.len() && self.next.is_some() {
                    Action::Request(YouTubeRequest::Page(self.next.clone()))
                } else {
                    Action::Request(YouTubeRequest::SignOut)
                }
            }
            Status::Failed => Action::Request(self.request.clone()),
            Status::SignedOut | Status::Expired | Status::Denied => {
                Action::Request(YouTubeRequest::SignIn)
            }
            Status::Working | Status::Playing | Status::Configuration => return None,
        })
    }

    /// Mark one submitted operation; polling preserves the displayed code.
    pub(super) fn start(&mut self, request: &YouTubeRequest) {
        if matches!(request, YouTubeRequest::Play(_)) {
            self.status = Status::Playing;
        } else if *request != YouTubeRequest::Poll || !matches!(self.status, Status::Code(..)) {
            self.status = Status::Working;
            self.focus = 0;
            self.videos.clear();
            self.next = None;
        }
        self.request = request.clone();
    }

    /// Apply a service event, returning the immediate follow-on request if any.
    pub(super) fn receive(&mut self, reply: YouTubeReply, now: Instant) -> Option<YouTubeRequest> {
        match reply {
            YouTubeReply::Code {
                url,
                code,
                interval,
                expires_in,
            } => {
                self.status = Status::Code(url, code);
                self.interval = interval.max(Duration::from_secs(1));
                self.deadline = now.checked_add(expires_in);
            }
            YouTubeReply::Pending => {}
            YouTubeReply::SlowDown => {
                self.interval = self.interval.saturating_add(Duration::from_secs(5));
            }
            YouTubeReply::Authorized => return Some(YouTubeRequest::Page(None)),
            YouTubeReply::Page { videos, next } => {
                self.videos = videos;
                self.next = next;
                self.status = Status::Ready;
            }
            YouTubeReply::Failed => {
                if self.request == YouTubeRequest::Poll {
                    self.request = YouTubeRequest::SignIn;
                }
                self.status = Status::Failed;
            }
            YouTubeReply::SaveFailed => self.status = Status::Failed,
            YouTubeReply::Denied => self.status = Status::Denied,
            YouTubeReply::Expired => self.status = Status::Expired,
            YouTubeReply::Configuration => self.status = Status::Configuration,
            YouTubeReply::SignedOut => *self = Self::default(),
            YouTubeReply::Played => self.status = Status::Ready,
            YouTubeReply::PlaybackFailed => self.status = Status::PlaybackFailed,
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Startup restores a session or falls back to the existing sign-in action.
    #[test]
    fn restores_on_entry() {
        let mut model = Model::default();
        model.start(&YouTubeRequest::Restore);
        let now = super::super::now_at_boundary();
        let _ = model.receive(YouTubeReply::Failed, now);
        assert!(matches!(
            model.action(0),
            Some(Action::Request(YouTubeRequest::Restore))
        ));
        model.start(&YouTubeRequest::Restore);
        assert_eq!(
            model.receive(YouTubeReply::Authorized, now),
            Some(YouTubeRequest::Page(None))
        );
        let _ = model.receive(YouTubeReply::SignedOut, now);
        assert!(matches!(
            model.action(0),
            Some(Action::Request(YouTubeRequest::SignIn))
        ));
    }

    /// Replay consent, pagination and sign-out through the same states the remote activates.
    #[test]
    fn device_code_page_and_watch() {
        let now = super::super::now_at_boundary();
        let mut model = Model::default();
        assert!(matches!(
            model.action(0),
            Some(Action::Request(YouTubeRequest::SignIn))
        ));
        model.start(&YouTubeRequest::SignIn);
        assert_eq!(model.count(), 0);
        let _ = model.receive(
            YouTubeReply::Code {
                url: "https://google.com/device".into(),
                code: "TEST".into(),
                interval: Duration::from_secs(5),
                expires_in: Duration::from_secs(300),
            },
            now,
        );
        assert!(
            matches!(model.action(0),Some(Action::Open(url)) if url == "https://google.com/device")
        );
        model.start(&YouTubeRequest::Poll);
        let _ = model.receive(YouTubeReply::SlowDown, now);
        assert_eq!(model.interval, Duration::from_secs(10));
        let _ = model.receive(YouTubeReply::SaveFailed, now);
        assert!(matches!(
            model.action(0),
            Some(Action::Request(YouTubeRequest::Poll))
        ));
        model.start(&YouTubeRequest::Poll);
        assert_eq!(
            model.receive(YouTubeReply::Authorized, now),
            Some(YouTubeRequest::Page(None))
        );
        model.start(&YouTubeRequest::Page(None));
        let _ = model.receive(
            YouTubeReply::Page {
                videos: vec![YouTubeVideo {
                    title: "Video".into(),
                    thumbnail_url: None,
                    watch_url: "https://www.youtube.com/watch?v=abcdefghijk".into(),
                }],
                next: Some("next".into()),
            },
            now,
        );
        assert!(
            matches!(model.action(0),Some(Action::Request(YouTubeRequest::Play(url))) if url.ends_with("abcdefghijk"))
        );
        assert!(
            matches!(model.action(1),Some(Action::Request(YouTubeRequest::Page(Some(cursor)))) if cursor=="next")
        );
        assert!(matches!(
            model.action(2),
            Some(Action::Request(YouTubeRequest::SignOut))
        ));
        assert!(model.action(3).is_none());
        model.start(&YouTubeRequest::SignOut);
        let _ = model.receive(YouTubeReply::SignedOut, now);
        assert!(model.videos.is_empty());
        assert!(matches!(model.status, Status::SignedOut));
    }

    /// A failed continuation retries its own page; expired consent goes back to sign-in.
    #[test]
    fn failed_page_and_expired_grant_recover() {
        let now = super::super::now_at_boundary();
        let mut model = Model::default();
        model.start(&YouTubeRequest::Page(Some("second".into())));
        let _ = model.receive(YouTubeReply::Failed, now);
        assert!(
            matches!(model.action(0),Some(Action::Request(YouTubeRequest::Page(Some(cursor)))) if cursor=="second")
        );
        let _ = model.receive(YouTubeReply::Expired, now);
        assert!(matches!(
            model.action(0),
            Some(Action::Request(YouTubeRequest::SignIn))
        ));
    }

    /// Every transport input stays inside playback and Back retains its cancellation meaning.
    #[test]
    fn playback_owns_transport_input() {
        use super::super::YouTubePlaybackControl as Control;
        use yaai_sample_library::Key;
        let mut model = Model::default();
        assert_eq!(model.playback_control(Key::Ok), None);
        model.start(&YouTubeRequest::Play(
            "https://www.youtube.com/watch?v=abcdefghijk".into(),
        ));
        for (key, expected) in [
            (Key::Ok, Control::Pause),
            (Key::Left, Control::SeekBackward),
            (Key::Right, Control::SeekForward),
            (Key::Up, Control::Louder),
            (Key::Down, Control::Quieter),
        ] {
            assert_eq!(model.playback_control(key), Some(expected));
        }
        assert_eq!(model.playback_control(Key::Back), None);
        assert_eq!(model.back(), Back::CancelPlayback);
    }

    /// Playback holds the selected row, rejects duplicate activation and recovers locally.
    #[test]
    fn playback_preserves_page_focus_and_retry() {
        let now = super::super::now_at_boundary();
        let mut model = Model::default();
        let _ = model.receive(
            YouTubeReply::Page {
                videos: vec![
                    YouTubeVideo {
                        title: "First video".into(),
                        thumbnail_url: None,
                        watch_url: "https://www.youtube.com/watch?v=01234567890".into(),
                    },
                    YouTubeVideo {
                        title: "Selected video".into(),
                        thumbnail_url: Some(
                            "https://i.ytimg.com/vi/abcdefghijk/hqdefault.jpg".into(),
                        ),
                        watch_url: "https://www.youtube.com/watch?v=abcdefghijk".into(),
                    },
                ],
                next: Some("next-page".into()),
            },
            now,
        );
        let request = YouTubeRequest::Play("https://www.youtube.com/watch?v=abcdefghijk".into());
        model.focus_on(1);
        model.start(&request);
        assert_eq!(model.back(), Back::CancelPlayback);
        assert_eq!(model.count(), 2);
        assert!(model.action(1).is_none());
        assert!(model.action(2).is_none());
        model.focus_on(0);
        assert_eq!(model.focus, 1);
        let _ = model.receive(YouTubeReply::PlaybackFailed, now);
        assert_eq!(model.videos.len(), 2);
        assert!(
            model
                .videos
                .get(1)
                .and_then(|video| video.thumbnail_url.as_ref())
                .is_some()
        );
        assert_eq!(model.next.as_deref(), Some("next-page"));
        assert!(matches!(model.action(1), Some(Action::Request(retry)) if retry == request));
        model.start(&request);
        let _ = model.receive(YouTubeReply::Played, now);
        assert!(matches!(model.status, Status::Ready));
        assert_eq!(model.back(), Back::Close);
        assert_eq!(model.focus, 1);
        assert_eq!(model.videos.len(), 2);
    }
}
