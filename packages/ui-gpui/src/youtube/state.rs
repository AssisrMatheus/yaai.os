//! Sign-in states and the session that routes input and worker results between sign-in and Home.
//! screen: docs/screens/youtube-library.screen.md
//! screen: docs/screens/youtube-home.screen.md#lifecycle

use super::home::{Home, Position};
use super::protocol::{Effect, Ticket, Tickets, YouTubeReply, YouTubeRequest};
use std::time::{Duration, Instant};
use yaai_sample_library::Key;

/// Information shown above the sign-in control.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Status {
    /// Ready to sign in.
    SignedOut,
    /// Active worker call.
    Working,
    /// Device grant awaiting consent.
    Code(String, String),
    /// Service returned an error.
    Failed,
    /// Authentication expired.
    Expired,
    /// Consent was refused.
    Denied,
    /// Missing client credentials.
    Configuration,
}

/// Sign-in model; Home takes over once the worker holds a session.
#[derive(Debug)]
pub(super) struct Model {
    /// Current presentation.
    pub(super) status: Status,
    /// Mutable server-directed poll interval.
    pub(super) interval: Duration,
    /// Monotonic expiry of this grant.
    pub(super) deadline: Option<Instant>,
}

impl Default for Model {
    fn default() -> Self {
        Self::at(Status::SignedOut)
    }
}

impl Model {
    /// A sign-in model showing `status`.
    fn at(status: Status) -> Self {
        Self {
            status,
            interval: Duration::ZERO,
            deadline: None,
        }
    }

    /// Whether the single control is shown.
    pub(super) fn actionable(&self) -> bool {
        !matches!(self.status, Status::Working | Status::Configuration)
    }

    /// Apply a sign-in result.
    fn receive(&mut self, reply: YouTubeReply, now: Instant) {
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
            YouTubeReply::Denied => self.status = Status::Denied,
            YouTubeReply::Expired => self.status = Status::Expired,
            YouTubeReply::Configuration => self.status = Status::Configuration,
            YouTubeReply::SignedOut => *self = Self::default(),
            // NOTE: Authorized is routed by the session; any other answer is a failed sign-in step.
            YouTubeReply::Authorized
            | YouTubeReply::Failed
            | YouTubeReply::Page { .. }
            | YouTubeReply::Account { .. }
            | YouTubeReply::Rated(_)
            | YouTubeReply::Saved(_)
            | YouTubeReply::Comments { .. }
            | YouTubeReply::CommentsDisabled
            | YouTubeReply::Branding(_)
            | YouTubeReply::Played
            | YouTubeReply::PlaybackFailed => self.status = Status::Failed,
        }
    }
}

/// The screen on display.
#[derive(Debug)]
pub(super) enum Screen {
    /// Sign-in.
    Library(Model),
    /// The signed-in account.
    Home(Box<Home>),
}

/// Owns ticket issue and routes each result to the screen that requested it.
#[derive(Debug)]
pub(super) struct Session {
    /// Screen on display.
    pub(super) screen: Screen,
    /// Ticket issuer shared by both screens.
    tickets: Tickets,
    /// Latest sign-in operation; older sign-in replies are stale.
    awaiting: Option<Ticket>,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            screen: Screen::Library(Model::default()),
            tickets: Tickets::default(),
            awaiting: None,
        }
    }
}

impl Session {
    /// Interpret one remote or keyboard input.
    pub(super) fn key(&mut self, key: Key) -> Vec<Effect> {
        match &mut self.screen {
            Screen::Home(home) => home.key(key, &mut self.tickets),
            Screen::Library(_) => match key {
                Key::Ok => self.activate(),
                Key::Back => vec![Effect::Close],
                Key::Up | Key::Down | Key::Left | Key::Right => Vec::new(),
            },
        }
    }

    /// Activate the sign-in control.
    pub(super) fn activate(&mut self) -> Vec<Effect> {
        let Screen::Library(model) = &mut self.screen else {
            return Vec::new();
        };
        if !model.actionable() {
            return Vec::new();
        }
        if let Status::Code(url, _) = &model.status {
            return vec![Effect::Open(url.clone())];
        }
        model.status = Status::Working;
        self.sign_in(YouTubeRequest::SignIn)
    }

    /// Focus and activate a Home control under the pointer.
    pub(super) fn click(&mut self, position: Position) -> Vec<Effect> {
        match &mut self.screen {
            Screen::Home(home) => home.click(position, &mut self.tickets),
            Screen::Library(_) => Vec::new(),
        }
    }

    /// Check the displayed grant once, or expire it after its deadline.
    pub(super) fn poll(&mut self, now: Instant) -> Vec<Effect> {
        let Screen::Library(model) = &mut self.screen else {
            return Vec::new();
        };
        if !matches!(model.status, Status::Code(..)) {
            return Vec::new();
        }
        if model.deadline.is_none_or(|deadline| now >= deadline) {
            model.status = Status::Expired;
            return Vec::new();
        }
        self.sign_in(YouTubeRequest::Poll)
    }

    /// Issue one sign-in operation; it supersedes any earlier one.
    fn sign_in(&mut self, request: YouTubeRequest) -> Vec<Effect> {
        let ticket = self.tickets.issue();
        self.awaiting = Some(ticket);
        vec![Effect::Send(ticket, request)]
    }

    /// Apply one worker result, discarding replies the current screen no longer awaits.
    pub(super) fn receive(
        &mut self,
        ticket: Ticket,
        reply: YouTubeReply,
        now: Instant,
    ) -> Vec<Effect> {
        match &mut self.screen {
            Screen::Library(model) => {
                if self.awaiting != Some(ticket) {
                    return Vec::new();
                }
                if reply == YouTubeReply::Authorized {
                    self.awaiting = None;
                    let (home, effects) = Home::open(&mut self.tickets);
                    self.screen = Screen::Home(Box::new(home));
                    return effects;
                }
                // NOTE: a failed poll cannot resume its grant, so every retry starts a new sign-in.
                model.receive(reply, now);
                Vec::new()
            }
            Screen::Home(home) => {
                if !home.owns(ticket) {
                    return Vec::new();
                }
                if reply == YouTubeReply::Expired {
                    self.leave(Status::Expired)
                } else if reply == YouTubeReply::SignedOut {
                    self.leave(Status::SignedOut)
                } else {
                    home.receive(ticket, reply, &mut self.tickets)
                }
            }
        }
    }

    /// Report a request the worker could not accept as that operation's failure.
    pub(super) fn rejected(
        &mut self,
        ticket: Ticket,
        request: &YouTubeRequest,
        now: Instant,
    ) -> Vec<Effect> {
        let reply = if matches!(request, YouTubeRequest::Play { .. }) {
            YouTubeReply::PlaybackFailed
        } else {
            YouTubeReply::Failed
        };
        self.receive(ticket, reply, now)
    }

    /// Clear account data, cancel pending work and return to sign-in.
    fn leave(&mut self, status: Status) -> Vec<Effect> {
        self.screen = Screen::Library(Model::at(status));
        self.awaiting = None;
        vec![Effect::Reset]
    }

    /// The displayed grant's polling interval and deadline, while one is shown.
    pub(super) fn polling(&self, now: Instant) -> Option<Duration> {
        let Screen::Library(model) = &self.screen else {
            return None;
        };
        if !matches!(model.status, Status::Code(..)) {
            return None;
        }
        let remaining = model
            .deadline
            .map_or_default(|deadline| deadline.saturating_duration_since(now));
        Some(model.interval.min(remaining))
    }
}

#[cfg(test)]
mod tests {
    //! Replays sign-in, the hand-over to Home and session loss.
    use super::super::protocol::{VideoId, YouTubeCollection, YouTubeVideo};
    use super::*;

    /// Ticket and request of the only effect.
    fn sent(effects: &[Effect]) -> (Ticket, YouTubeRequest) {
        match effects {
            [Effect::Send(ticket, request)] => (*ticket, request.clone()),
            other => panic!("expected one request, got {other:?}"),
        }
    }

    /// Sign in, approve and land on Home with its first page requested.
    fn signed_in(now: Instant) -> (Session, Ticket) {
        let mut session = Session::default();
        let (ticket, request) = sent(&session.key(Key::Ok));
        assert_eq!(request, YouTubeRequest::SignIn);
        let _ = session.receive(
            ticket,
            YouTubeReply::Code {
                url: "https://google.com/device".into(),
                code: "TEST".into(),
                interval: Duration::from_secs(5),
                expires_in: Duration::from_secs(300),
            },
            now,
        );
        assert_eq!(
            session.key(Key::Ok),
            vec![Effect::Open("https://google.com/device".into())]
        );
        assert_eq!(session.polling(now), Some(Duration::from_secs(5)));
        let (poll, request) = sent(&session.poll(now));
        assert_eq!(request, YouTubeRequest::Poll);
        let (page, request) = sent(&session.receive(poll, YouTubeReply::Authorized, now));
        assert_eq!(
            request,
            YouTubeRequest::Page {
                collection: YouTubeCollection::Home,
                cursor: None
            }
        );
        (session, page)
    }

    /// Approval enters Home and loads it; late sign-in replies are ignored there.
    #[test]
    fn sign_in_enters_home() {
        let now = super::super::now_at_boundary();
        let (mut session, page) = signed_in(now);
        assert!(matches!(session.screen, Screen::Home(_)));
        assert_eq!(
            session.receive(Ticket(1), YouTubeReply::Denied, now).len(),
            0
        );
        let _ = session.receive(
            page,
            YouTubeReply::Page {
                videos: vec![YouTubeVideo {
                    id: VideoId("a".into()),
                    title: "A".into(),
                    thumbnail_url: None,
                    watch_url: "https://www.youtube.com/watch?v=a".into(),
                }],
                next: None,
            },
            now,
        );
        let Screen::Home(home) = &session.screen else {
            panic!("expected Home");
        };
        assert_eq!(home.feed().videos.len(), 1);
    }

    /// Signing out drops pending reads and offers another account the sign-in control.
    #[test]
    fn sign_out_discards_account_work() {
        let now = super::super::now_at_boundary();
        let (mut session, page) = signed_in(now);
        let effects = session.click(Position { line: 1, column: 2 });
        let [Effect::Reset, Effect::Send(ticket, YouTubeRequest::SignOut)] = effects.as_slice()
        else {
            panic!("expected session reset and sign-out");
        };
        assert_eq!(session.receive(page, YouTubeReply::Failed, now), Vec::new());
        assert_eq!(
            session.receive(*ticket, YouTubeReply::SignedOut, now),
            vec![Effect::Reset]
        );
        assert_eq!(sent(&session.key(Key::Ok)).1, YouTubeRequest::SignIn);
    }

    /// An expired session clears account data, cancels queued work and offers sign-in again.
    #[test]
    fn expiry_clears_account_data_and_cancels_work() {
        let now = super::super::now_at_boundary();
        let (mut session, page) = signed_in(now);
        assert_eq!(
            session.receive(page, YouTubeReply::Expired, now),
            vec![Effect::Reset]
        );
        assert!(matches!(
            &session.screen,
            Screen::Library(model) if model.status == Status::Expired
        ));
        let (_, request) = sent(&session.key(Key::Ok));
        assert_eq!(request, YouTubeRequest::SignIn);
    }

    /// A grant past its deadline expires without polling; a rejected send fails locally.
    #[test]
    fn expired_grant_and_rejected_send_recover() {
        let now = super::super::now_at_boundary();
        let mut session = Session::default();
        let (ticket, request) = sent(&session.key(Key::Ok));
        let _ = session.rejected(ticket, &request, now);
        assert!(
            matches!(&session.screen, Screen::Library(model) if model.status == Status::Failed)
        );
        let (ticket, _) = sent(&session.key(Key::Ok));
        let _ = session.receive(
            ticket,
            YouTubeReply::Code {
                url: "u".into(),
                code: "c".into(),
                interval: Duration::from_secs(5),
                expires_in: Duration::ZERO,
            },
            now,
        );
        assert_eq!(session.poll(now).len(), 0);
        assert!(
            matches!(&session.screen, Screen::Library(model) if model.status == Status::Expired)
        );
    }

    /// Back closes from sign-in.
    #[test]
    fn back_closes_sign_in() {
        assert_eq!(Session::default().key(Key::Back), vec![Effect::Close]);
    }
}
