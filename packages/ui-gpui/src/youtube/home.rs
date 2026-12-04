//! Collections, account state, comments and playback for the `YouTube` Home screen, independent of the renderer.
//! screen: docs/screens/youtube-home.screen.md

use super::YouTubePlaybackControl;
use super::protocol::{
    Branding, Effect, PageToken, Rating, Ticket, Tickets, VideoId, YouTubeCollection,
    YouTubeComment, YouTubeReply, YouTubeRequest, YouTubeVideo,
};
use std::collections::{BTreeMap, HashMap};
use yaai_sample_library::Key;

/// Optional community services the viewer toggles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Service {
    /// Community titles and thumbnails.
    DeArrow,
    /// Skip reported sponsor segments during playback.
    SponsorBlock,
}

impl Service {
    /// Services in the order the toggle row presents them.
    const ALL: [Self; 2] = [Self::DeArrow, Self::SponsorBlock];
}

/// Controls of one video, in row order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    /// Open native playback.
    Play,
    /// Set or clear a like.
    Like,
    /// Set or clear a dislike.
    Dislike,
    /// Add to or remove from Watch later.
    WatchLater,
    /// Expand the video's comments.
    Comments,
}

impl Part {
    /// Parts in the order a video row presents them.
    pub(super) const ALL: [Self; 5] = [
        Self::Play,
        Self::Like,
        Self::Dislike,
        Self::WatchLater,
        Self::Comments,
    ];
}

/// One focusable control.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Control {
    /// Collection tab.
    Tab(YouTubeCollection),
    /// Community service toggle.
    Toggle(Service),
    /// Release the account and return to device sign-in.
    SignOut,
    /// One control of the video at this index of the active collection.
    Video(usize, Part),
    /// Next page of the collection or comment thread.
    More,
    /// Repeat the failed collection or comment request.
    Retry,
    /// One comment at this index, focusable so the remote can read through the thread.
    Comment(usize),
}

/// One horizontal line of controls; directional keys move between and within lines without wrapping.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Line {
    /// Collection tabs.
    Tabs,
    /// `DeArrow` and `SponsorBlock`.
    Services,
    /// Controls of one video.
    Video(usize),
    /// The next page.
    More,
    /// Recovery from a failed request.
    Retry,
    /// One comment.
    Comment(usize),
}

impl Line {
    /// Controls on this line.
    pub(super) fn controls(self) -> Vec<Control> {
        match self {
            Self::Tabs => YouTubeCollection::ALL
                .into_iter()
                .map(Control::Tab)
                .collect(),
            Self::Services => Service::ALL
                .into_iter()
                .map(Control::Toggle)
                .chain([Control::SignOut])
                .collect(),
            Self::Video(index) => Part::ALL
                .into_iter()
                .map(|part| Control::Video(index, part))
                .collect(),
            Self::More => vec![Control::More],
            Self::Retry => vec![Control::Retry],
            Self::Comment(index) => vec![Control::Comment(index)],
        }
    }
}

/// Focus coordinates within the current lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Position {
    /// Line index.
    pub(super) line: usize,
    /// Control index within the line.
    pub(super) column: usize,
}

/// Request state of a collection or comment thread.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum Load {
    /// Never requested.
    #[default]
    Idle,
    /// A request is in flight; earlier items stay visible.
    Loading,
    /// The latest request succeeded.
    Ready,
    /// The latest request failed; earlier items stay visible and Retry repeats it.
    Failed,
    /// The video's comments are turned off.
    Disabled,
}

/// One collection's items, kept so a revisit refreshes in place.
#[derive(Debug, Default)]
pub(super) struct Feed {
    /// Items in provider order.
    pub(super) videos: Vec<YouTubeVideo>,
    /// Continuation for More.
    next: Option<PageToken>,
    /// Latest request state.
    pub(super) load: Load,
    /// Continuation of the latest request, repeated by Retry; `None` for the first page.
    cursor: Option<PageToken>,
}

impl Feed {
    /// Whether the latest request continues the current items.
    fn appending(&self) -> bool {
        self.load == Load::Loading && self.cursor.is_some()
    }
}

/// The four collections.
#[derive(Debug, Default)]
struct Feeds {
    /// Signed-in `YouTube` TV Home videos.
    home: Feed,
    /// Watch history.
    history: Feed,
    /// Trending.
    trending: Feed,
    /// Watch later.
    watch_later: Feed,
}

impl Feeds {
    /// Borrow one collection.
    fn get(&self, collection: YouTubeCollection) -> &Feed {
        match collection {
            YouTubeCollection::Home => &self.home,
            YouTubeCollection::History => &self.history,
            YouTubeCollection::Trending => &self.trending,
            YouTubeCollection::WatchLater => &self.watch_later,
        }
    }

    /// Mutably borrow one collection.
    fn get_mut(&mut self, collection: YouTubeCollection) -> &mut Feed {
        match collection {
            YouTubeCollection::Home => &mut self.home,
            YouTubeCollection::History => &mut self.history,
            YouTubeCollection::Trending => &mut self.trending,
            YouTubeCollection::WatchLater => &mut self.watch_later,
        }
    }
}

/// The expanded comments of one video.
#[derive(Debug)]
pub(super) struct Thread {
    /// Video the comments belong to.
    video: VideoId,
    /// Displayed title of that video.
    pub(super) title: String,
    /// Comments in provider order.
    pub(super) comments: Vec<YouTubeComment>,
    /// Continuation for More.
    next: Option<PageToken>,
    /// Latest request state.
    pub(super) load: Load,
    /// Continuation of the latest request, repeated by Retry.
    cursor: Option<PageToken>,
    /// Focus to restore when the thread collapses.
    origin: Position,
}

impl Thread {
    /// Whether the latest request continues the current comments.
    fn appending(&self) -> bool {
        self.load == Load::Loading && self.cursor.is_some()
    }
}

/// What the screen knows about the account's state of one video.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Known {
    /// The account state is being read.
    Checking,
    /// Reading failed; activating a rating or Watch later control reads again.
    Failed,
    /// The last confirmed account state.
    Confirmed {
        /// Confirmed rating.
        rating: Rating,
        /// Confirmed Watch later membership.
        saved: bool,
    },
}

/// Confirmed account state of one video plus the latest unconfirmed write of each kind.
#[derive(Debug)]
struct Entry {
    /// Confirmed state.
    known: Known,
    /// Latest rating write awaiting confirmation.
    rating: Option<(Ticket, Rating)>,
    /// Latest Watch later write awaiting confirmation.
    saved: Option<(Ticket, bool)>,
}

/// Outcome announced in the status region until the next activation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Notice {
    /// A rating or Watch later change failed; the confirmed state is shown again.
    WriteFailed,
    /// Native playback failed; the selection stays for retry.
    PlaybackFailed,
}

/// The submitted operation a ticket stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Operation {
    /// Clear the worker session.
    SignOut,
    /// Collection page.
    Page(YouTubeCollection),
    /// Comment page.
    Comments(VideoId),
    /// Account state read.
    Account(VideoId),
    /// Rating write.
    Rate(VideoId),
    /// Watch later write.
    Save(VideoId),
    /// Community branding lookup.
    Branding(Vec<VideoId>),
    /// Native playback.
    Play,
}

/// Home model shared by pointer and remote interactions.
#[derive(Debug)]
pub(super) struct Home {
    /// Collection on display.
    pub(super) active: YouTubeCollection,
    /// Items per collection.
    feeds: Feeds,
    /// Account state per video, kept across collections so a confirmed change shows everywhere.
    entries: HashMap<VideoId, Entry>,
    /// `DeArrow` results per video; an empty entry records that none exists.
    branding: HashMap<VideoId, Branding>,
    /// Prefer community titles and thumbnails.
    pub(super) dearrow: bool,
    /// Skip sponsor segments during playback.
    pub(super) sponsor_block: bool,
    /// Expanded comments.
    pub(super) thread: Option<Thread>,
    /// Focused control.
    pub(super) focus: Position,
    /// Whether native playback owns input.
    pub(super) playing: bool,
    /// Latest outcome to announce.
    pub(super) notice: Option<Notice>,
    /// Live operations; a reply whose ticket is absent is stale and discarded.
    pending: BTreeMap<Ticket, Operation>,
}

impl Home {
    /// Enter after sign-in, focused on Home, and request its first page.
    pub(super) fn open(tickets: &mut Tickets) -> (Self, Vec<Effect>) {
        let mut home = Self {
            active: YouTubeCollection::Home,
            feeds: Feeds::default(),
            entries: HashMap::new(),
            branding: HashMap::new(),
            dearrow: false,
            sponsor_block: false,
            thread: None,
            focus: Position::default(),
            playing: false,
            notice: None,
            pending: BTreeMap::new(),
        };
        let effects = home.browse(YouTubeCollection::Home, tickets);
        (home, effects)
    }

    /// Whether a reply with this ticket is still wanted.
    pub(super) fn owns(&self, ticket: Ticket) -> bool {
        self.pending.contains_key(&ticket)
    }

    /// The collection on display.
    pub(super) fn feed(&self) -> &Feed {
        self.feeds.get(self.active)
    }

    /// Lines in visual order.
    pub(super) fn lines(&self) -> Vec<Line> {
        if let Some(thread) = &self.thread {
            let mut lines: Vec<Line> = (0..thread.comments.len()).map(Line::Comment).collect();
            lines.extend(trailing(
                thread.load,
                thread.next.is_some(),
                thread.appending(),
            ));
            return lines;
        }
        let feed = self.feed();
        let mut lines = vec![Line::Tabs, Line::Services];
        lines.extend((0..feed.videos.len()).map(Line::Video));
        lines.extend(trailing(feed.load, feed.next.is_some(), feed.appending()));
        lines
    }

    /// The focused control, if any line exists.
    pub(super) fn focused(&self) -> Option<Control> {
        self.lines()
            .get(self.focus.line)
            .and_then(|line| line.controls().get(self.focus.column).copied())
    }

    /// Title to display: the community title when `DeArrow` is on and one exists, else the original.
    pub(super) fn title<'a>(&'a self, video: &'a YouTubeVideo) -> &'a str {
        self.branded(video)
            .and_then(|branding| branding.title.as_deref())
            .unwrap_or(&video.title)
    }

    /// Thumbnail candidates in preference order; the renderer falls back when one cannot load.
    pub(super) fn artwork<'a>(&'a self, video: &'a YouTubeVideo) -> [Option<&'a str>; 2] {
        [
            self.branded(video)
                .and_then(|branding| branding.thumbnail_url.as_deref()),
            video.thumbnail_url.as_deref(),
        ]
    }

    /// Community branding of one video while `DeArrow` is on.
    fn branded(&self, video: &YouTubeVideo) -> Option<&Branding> {
        self.dearrow.then(|| self.branding.get(&video.id)).flatten()
    }

    /// Account state of one video, if requested.
    pub(super) fn known(&self, video: &VideoId) -> Option<Known> {
        self.entries.get(video).map(|entry| entry.known)
    }

    /// Displayed rating: the latest unconfirmed write, else the confirmed rating.
    pub(super) fn rating(&self, video: &VideoId) -> Option<Rating> {
        let entry = self.entries.get(video)?;
        entry
            .rating
            .map(|(_, rating)| rating)
            .or(match entry.known {
                Known::Confirmed { rating, .. } => Some(rating),
                Known::Checking | Known::Failed => None,
            })
    }

    /// Displayed Watch later membership: the latest unconfirmed write, else the confirmed membership.
    pub(super) fn saved(&self, video: &VideoId) -> Option<bool> {
        let entry = self.entries.get(video)?;
        entry.saved.map(|(_, saved)| saved).or(match entry.known {
            Known::Confirmed { saved, .. } => Some(saved),
            Known::Checking | Known::Failed => None,
        })
    }

    /// Interpret one remote or keyboard input.
    pub(super) fn key(&mut self, key: Key, tickets: &mut Tickets) -> Vec<Effect> {
        if self.playing {
            return vec![match key {
                Key::Back => Effect::CancelPlayback,
                Key::Ok => Effect::Control(YouTubePlaybackControl::Pause),
                Key::Left => Effect::Control(YouTubePlaybackControl::SeekBackward),
                Key::Right => Effect::Control(YouTubePlaybackControl::SeekForward),
                Key::Up => Effect::Control(YouTubePlaybackControl::Louder),
                Key::Down => Effect::Control(YouTubePlaybackControl::Quieter),
            }];
        }
        let Position { line, column } = self.focus;
        match key {
            Key::Up => self.move_to(line.saturating_sub(1), column, tickets),
            Key::Down => self.move_to(line.saturating_add(1), column, tickets),
            Key::Left => self.move_to(line, column.saturating_sub(1), tickets),
            Key::Right => self.move_to(line, column.saturating_add(1), tickets),
            Key::Ok => self.activate(tickets),
            Key::Back => self.back(tickets),
        }
    }

    /// Focus and activate the control under the pointer.
    pub(super) fn click(&mut self, position: Position, tickets: &mut Tickets) -> Vec<Effect> {
        if self.playing {
            return Vec::new();
        }
        let mut effects = self.move_to(position.line, position.column, tickets);
        if self.focus == position {
            effects.extend(self.activate(tickets));
        }
        effects
    }

    /// Move focus within bounds and read the account state of a newly selected video.
    fn move_to(&mut self, line: usize, column: usize, tickets: &mut Tickets) -> Vec<Effect> {
        self.focus = Position { line, column };
        self.clamp();
        self.select(tickets)
    }

    /// Keep focus on an existing control after the lines change.
    fn clamp(&mut self) {
        let lines = self.lines();
        let line = self.focus.line.min(lines.len().saturating_sub(1));
        let width = lines.get(line).map_or(0, |line| line.controls().len());
        self.focus = Position {
            line,
            column: self.focus.column.min(width.saturating_sub(1)),
        };
    }

    /// Request the account state of the selected video once.
    fn select(&mut self, tickets: &mut Tickets) -> Vec<Effect> {
        let Some(Control::Video(index, _)) = self.focused() else {
            return Vec::new();
        };
        let Some(id) = self.feed().videos.get(index).map(|video| video.id.clone()) else {
            return Vec::new();
        };
        if self.entries.contains_key(&id) {
            return Vec::new();
        }
        self.check(id, tickets)
    }

    /// Read one video's account state.
    fn check(&mut self, id: VideoId, tickets: &mut Tickets) -> Vec<Effect> {
        let ticket = tickets.issue();
        let entry = self.entries.entry(id.clone()).or_insert(Entry {
            known: Known::Checking,
            rating: None,
            saved: None,
        });
        entry.known = Known::Checking;
        let _ = self.pending.insert(ticket, Operation::Account(id.clone()));
        vec![Effect::Send(ticket, YouTubeRequest::Account(id))]
    }

    /// Activate the focused control.
    fn activate(&mut self, tickets: &mut Tickets) -> Vec<Effect> {
        let Some(control) = self.focused() else {
            return Vec::new();
        };
        self.notice = None;
        match control {
            Control::SignOut => {
                let ticket = tickets.issue();
                self.pending.clear();
                let _ = self.pending.insert(ticket, Operation::SignOut);
                vec![Effect::Reset, Effect::Send(ticket, YouTubeRequest::SignOut)]
            }
            Control::Tab(collection) => self.browse(collection, tickets),
            Control::Toggle(Service::DeArrow) => {
                self.dearrow = !self.dearrow;
                self.brand(tickets)
            }
            Control::Toggle(Service::SponsorBlock) => {
                self.sponsor_block = !self.sponsor_block;
                Vec::new()
            }
            Control::Video(index, part) => {
                let Some(video) = self.feed().videos.get(index).cloned() else {
                    return Vec::new();
                };
                self.video(&video, part, tickets)
            }
            Control::More => self.more(tickets),
            Control::Retry => self.retry(tickets),
            Control::Comment(_) => Vec::new(),
        }
    }

    /// Act on one control of a video.
    fn video(&mut self, video: &YouTubeVideo, part: Part, tickets: &mut Tickets) -> Vec<Effect> {
        match part {
            Part::Play => {
                let ticket = tickets.issue();
                self.playing = true;
                let _ = self.pending.insert(ticket, Operation::Play);
                vec![Effect::Send(
                    ticket,
                    YouTubeRequest::Play {
                        video: video.id.clone(),
                        watch_url: video.watch_url.clone(),
                        sponsor_block: self.sponsor_block,
                    },
                )]
            }
            Part::Like => self.rate(&video.id, Rating::Like, tickets),
            Part::Dislike => self.rate(&video.id, Rating::Dislike, tickets),
            Part::WatchLater => self.save(&video.id, tickets),
            Part::Comments => {
                let origin = self.focus;
                self.thread = Some(Thread {
                    video: video.id.clone(),
                    title: self.title(video).to_owned(),
                    comments: Vec::new(),
                    next: None,
                    load: Load::Idle,
                    cursor: None,
                    origin,
                });
                self.focus = Position::default();
                self.comments(None, tickets)
            }
        }
    }

    /// Set `choice`, or clear it when it is already the displayed rating.
    fn rate(&mut self, id: &VideoId, choice: Rating, tickets: &mut Tickets) -> Vec<Effect> {
        let Some(current) = self.rating(id) else {
            return self.recheck(id, tickets);
        };
        let rating = if current == choice {
            Rating::None
        } else {
            choice
        };
        let ticket = tickets.issue();
        if let Some(entry) = self.entries.get_mut(id) {
            entry.rating = Some((ticket, rating));
        }
        let _ = self.pending.insert(ticket, Operation::Rate(id.clone()));
        vec![Effect::Send(
            ticket,
            YouTubeRequest::Rate {
                video: id.clone(),
                rating,
            },
        )]
    }

    /// Toggle Watch later membership.
    fn save(&mut self, id: &VideoId, tickets: &mut Tickets) -> Vec<Effect> {
        let Some(current) = self.saved(id) else {
            return self.recheck(id, tickets);
        };
        let ticket = tickets.issue();
        if let Some(entry) = self.entries.get_mut(id) {
            entry.saved = Some((ticket, !current));
        }
        let _ = self.pending.insert(ticket, Operation::Save(id.clone()));
        vec![Effect::Send(
            ticket,
            YouTubeRequest::Save {
                video: id.clone(),
                saved: !current,
            },
        )]
    }

    /// Read the account state again unless a read is already in flight.
    fn recheck(&mut self, id: &VideoId, tickets: &mut Tickets) -> Vec<Effect> {
        if self.known(id) == Some(Known::Checking) {
            Vec::new()
        } else {
            self.check(id.clone(), tickets)
        }
    }

    /// Show a collection and refresh it from its first page, keeping earlier items visible meanwhile.
    fn browse(&mut self, collection: YouTubeCollection, tickets: &mut Tickets) -> Vec<Effect> {
        self.pending
            .retain(|_, operation| !matches!(operation, Operation::Page(_)));
        self.active = collection;
        self.page(None, tickets)
    }

    /// Request a page of the active collection.
    fn page(&mut self, cursor: Option<PageToken>, tickets: &mut Tickets) -> Vec<Effect> {
        let ticket = tickets.issue();
        let collection = self.active;
        let feed = self.feeds.get_mut(collection);
        feed.load = Load::Loading;
        feed.cursor.clone_from(&cursor);
        let _ = self.pending.insert(ticket, Operation::Page(collection));
        self.clamp();
        vec![Effect::Send(
            ticket,
            YouTubeRequest::Page { collection, cursor },
        )]
    }

    /// Request a page of the expanded comments.
    fn comments(&mut self, cursor: Option<PageToken>, tickets: &mut Tickets) -> Vec<Effect> {
        let Some(thread) = &mut self.thread else {
            return Vec::new();
        };
        let ticket = tickets.issue();
        thread.load = Load::Loading;
        thread.cursor.clone_from(&cursor);
        let video = thread.video.clone();
        let _ = self
            .pending
            .insert(ticket, Operation::Comments(video.clone()));
        vec![Effect::Send(
            ticket,
            YouTubeRequest::Comments { video, cursor },
        )]
    }

    /// Continue the collection or comment thread on display.
    fn more(&mut self, tickets: &mut Tickets) -> Vec<Effect> {
        if let Some(thread) = &self.thread {
            if thread.load != Load::Ready {
                return Vec::new();
            }
            let next = thread.next.clone();
            return next.map_or_else(Vec::new, |next| self.comments(Some(next), tickets));
        }
        let feed = self.feed();
        if feed.load != Load::Ready {
            return Vec::new();
        }
        let next = feed.next.clone();
        next.map_or_else(Vec::new, |next| self.page(Some(next), tickets))
    }

    /// Repeat the failed request on display.
    fn retry(&mut self, tickets: &mut Tickets) -> Vec<Effect> {
        if let Some(thread) = &self.thread {
            let cursor = thread.cursor.clone();
            return self.comments(cursor, tickets);
        }
        let cursor = self.feed().cursor.clone();
        self.page(cursor, tickets)
    }

    /// Look up community branding for displayed videos not yet looked up.
    fn brand(&mut self, tickets: &mut Tickets) -> Vec<Effect> {
        if !self.dearrow {
            return Vec::new();
        }
        let requested: Vec<&VideoId> = self
            .pending
            .values()
            .filter_map(|operation| match operation {
                Operation::Branding(videos) => Some(videos),
                Operation::Page(_)
                | Operation::Comments(_)
                | Operation::Account(_)
                | Operation::Rate(_)
                | Operation::Save(_)
                | Operation::SignOut
                | Operation::Play => None,
            })
            .flatten()
            .collect();
        let videos: Vec<VideoId> = self
            .feed()
            .videos
            .iter()
            .map(|video| &video.id)
            .filter(|id| !self.branding.contains_key(id) && !requested.contains(id))
            .cloned()
            .collect();
        if videos.is_empty() {
            return Vec::new();
        }
        let ticket = tickets.issue();
        let _ = self
            .pending
            .insert(ticket, Operation::Branding(videos.clone()));
        vec![Effect::Send(ticket, YouTubeRequest::Branding(videos))]
    }

    /// Collapse comments, return to Home, or close from Home.
    fn back(&mut self, tickets: &mut Tickets) -> Vec<Effect> {
        if let Some(thread) = self.thread.take() {
            self.pending
                .retain(|_, operation| !matches!(operation, Operation::Comments(_)));
            self.focus = thread.origin;
            self.clamp();
            return Vec::new();
        }
        if self.active == YouTubeCollection::Home {
            return vec![Effect::Close];
        }
        self.focus = Position::default();
        self.browse(YouTubeCollection::Home, tickets)
    }

    /// Apply the result of a live operation; session-wide outcomes are handled by the caller.
    pub(super) fn receive(
        &mut self,
        ticket: Ticket,
        reply: YouTubeReply,
        tickets: &mut Tickets,
    ) -> Vec<Effect> {
        let Some(operation) = self.pending.remove(&ticket) else {
            return Vec::new();
        };
        let effects = match operation {
            Operation::SignOut => Vec::new(),
            Operation::Page(collection) => self.paged(collection, reply, tickets),
            Operation::Comments(_) => {
                self.commented(reply);
                Vec::new()
            }
            Operation::Account(id) => {
                if let Some(entry) = self.entries.get_mut(&id) {
                    // NOTE: any other answer, including a mismatched one, counts as a failed read.
                    entry.known = if let YouTubeReply::Account { rating, saved } = reply {
                        Known::Confirmed { rating, saved }
                    } else {
                        Known::Failed
                    };
                }
                Vec::new()
            }
            Operation::Rate(id) => {
                self.rated(ticket, &id, &reply);
                Vec::new()
            }
            Operation::Save(id) => {
                self.saved_reply(ticket, &id, &reply);
                Vec::new()
            }
            Operation::Branding(videos) => {
                if let YouTubeReply::Branding(found) = reply {
                    let mut found: HashMap<VideoId, Branding> = found.into_iter().collect();
                    for id in videos {
                        let branding = found.remove(&id).unwrap_or_default();
                        let _ = self.branding.insert(id, branding);
                    }
                }
                // NOTE: a failed lookup leaves the originals and is retried on the next page or toggle.
                Vec::new()
            }
            Operation::Play => {
                self.playing = false;
                if reply != YouTubeReply::Played {
                    self.notice = Some(Notice::PlaybackFailed);
                }
                Vec::new()
            }
        };
        self.clamp();
        effects
    }

    /// Apply a collection page.
    fn paged(
        &mut self,
        collection: YouTubeCollection,
        reply: YouTubeReply,
        tickets: &mut Tickets,
    ) -> Vec<Effect> {
        let feed = self.feeds.get_mut(collection);
        if let YouTubeReply::Page { videos, next } = reply {
            if feed.cursor.is_some() {
                feed.videos.extend(videos);
            } else {
                feed.videos = videos;
            }
            feed.next = next;
            feed.load = Load::Ready;
            self.clamp();
            let mut effects = self.brand(tickets);
            effects.extend(self.select(tickets));
            effects
        } else {
            feed.load = Load::Failed;
            Vec::new()
        }
    }

    /// Apply a comment page.
    fn commented(&mut self, reply: YouTubeReply) {
        let Some(thread) = &mut self.thread else {
            return;
        };
        if let YouTubeReply::Comments { comments, next } = reply {
            if thread.cursor.is_some() {
                thread.comments.extend(comments);
            } else {
                thread.comments = comments;
            }
            thread.next = next;
            thread.load = Load::Ready;
        } else if reply == YouTubeReply::CommentsDisabled {
            thread.next = None;
            thread.load = Load::Disabled;
        } else {
            thread.load = Load::Failed;
        }
    }

    /// Confirm or roll back a rating write; an older failure keeps a newer unconfirmed write.
    fn rated(&mut self, ticket: Ticket, id: &VideoId, reply: &YouTubeReply) {
        let Some(entry) = self.entries.get_mut(id) else {
            return;
        };
        let latest = entry.rating.is_some_and(|(pending, _)| pending == ticket);
        if latest {
            entry.rating = None;
        }
        if let YouTubeReply::Rated(confirmed) = *reply {
            if let Known::Confirmed { rating, .. } = &mut entry.known {
                *rating = confirmed;
            }
        } else {
            self.notice = Some(Notice::WriteFailed);
        }
    }

    /// Confirm or roll back a Watch later write; an older failure keeps a newer unconfirmed write.
    fn saved_reply(&mut self, ticket: Ticket, id: &VideoId, reply: &YouTubeReply) {
        let Some(entry) = self.entries.get_mut(id) else {
            return;
        };
        let latest = entry.saved.is_some_and(|(pending, _)| pending == ticket);
        if latest {
            entry.saved = None;
        }
        if let YouTubeReply::Saved(confirmed) = *reply {
            if let Known::Confirmed { saved, .. } = &mut entry.known {
                *saved = confirmed;
            }
        } else {
            self.notice = Some(Notice::WriteFailed);
        }
    }
}

/// The line after the items: Retry after a failure, otherwise More while a continuation exists.
fn trailing(load: Load, next: bool, appending: bool) -> Option<Line> {
    match load {
        Load::Failed => Some(Line::Retry),
        Load::Ready if next => Some(Line::More),
        // NOTE: More stays in place while it loads so focus does not jump; activation is ignored meanwhile.
        Load::Loading if appending => Some(Line::More),
        Load::Idle | Load::Loading | Load::Ready | Load::Disabled => None,
    }
}

#[cfg(test)]
mod tests {
    //! Replays remote input and worker results through the Home model.
    use super::*;

    /// A video fixture with a stable identity.
    fn video(id: &str) -> YouTubeVideo {
        YouTubeVideo {
            id: VideoId(id.into()),
            title: format!("Title {id}"),
            thumbnail_url: Some(format!("https://i.ytimg.com/vi/{id}/hqdefault.jpg")),
            watch_url: format!("https://www.youtube.com/watch?v={id}"),
        }
    }

    /// Ticket and request of the only effect.
    fn sent(effects: &[Effect]) -> (Ticket, YouTubeRequest) {
        match effects {
            [Effect::Send(ticket, request)] => (*ticket, request.clone()),
            other => panic!("expected one request, got {other:?}"),
        }
    }

    /// Open Home and answer its first page.
    fn ready(videos: Vec<YouTubeVideo>, next: Option<&str>) -> (Home, Tickets) {
        let mut tickets = Tickets::default();
        let (mut home, effects) = Home::open(&mut tickets);
        let (ticket, _) = sent(&effects);
        let _ = home.receive(
            ticket,
            YouTubeReply::Page {
                videos,
                next: next.map(|next| PageToken(next.into())),
            },
            &mut tickets,
        );
        (home, tickets)
    }

    /// Press keys in order and return the effects of the last one.
    fn press(home: &mut Home, tickets: &mut Tickets, keys: &[Key]) -> Vec<Effect> {
        keys.iter()
            .fold(Vec::new(), |_, key| home.key(*key, tickets))
    }

    /// Sign-in loads Home with focus on its tab; directions stop at the edges without wrapping.
    #[test]
    fn opens_home_focused_and_moves_without_wrapping() {
        let mut tickets = Tickets::default();
        let (mut home, effects) = Home::open(&mut tickets);
        assert_eq!(
            sent(&effects).1,
            YouTubeRequest::Page {
                collection: YouTubeCollection::Home,
                cursor: None
            }
        );
        assert_eq!(home.focused(), Some(Control::Tab(YouTubeCollection::Home)));
        assert_eq!(home.feed().load, Load::Loading);
        let _ = press(&mut home, &mut tickets, &[Key::Left, Key::Up]);
        assert_eq!(home.focused(), Some(Control::Tab(YouTubeCollection::Home)));
        let _ = press(
            &mut home,
            &mut tickets,
            &[Key::Right, Key::Right, Key::Right, Key::Right],
        );
        assert_eq!(
            home.focused(),
            Some(Control::Tab(YouTubeCollection::WatchLater))
        );
        let _ = press(&mut home, &mut tickets, &[Key::Down, Key::Down]);
        assert_eq!(
            home.focused(),
            Some(Control::SignOut),
            "no video lines exist while the first page loads"
        );
    }

    /// Selecting a collection discards the previous one's late page; revisiting refreshes in place.
    #[test]
    fn navigation_discards_stale_pages_and_refreshes_on_revisit() {
        let mut tickets = Tickets::default();
        let (mut home, effects) = Home::open(&mut tickets);
        let (stale, _) = sent(&effects);
        let effects = press(&mut home, &mut tickets, &[Key::Right, Key::Right, Key::Ok]);
        let (trending, request) = sent(&effects);
        assert_eq!(
            request,
            YouTubeRequest::Page {
                collection: YouTubeCollection::Trending,
                cursor: None
            }
        );
        assert!(!home.owns(stale));
        let _ = home.receive(
            stale,
            YouTubeReply::Page {
                videos: vec![video("late")],
                next: None,
            },
            &mut tickets,
        );
        assert_eq!(home.feeds.get(YouTubeCollection::Home).videos.len(), 0);
        let _ = home.receive(
            trending,
            YouTubeReply::Page {
                videos: vec![video("t1")],
                next: None,
            },
            &mut tickets,
        );
        let effects = home.key(Key::Ok, &mut tickets);
        assert_eq!(
            sent(&effects).1,
            YouTubeRequest::Page {
                collection: YouTubeCollection::Trending,
                cursor: None
            }
        );
        assert_eq!(home.feed().load, Load::Loading);
        assert_eq!(
            home.feed().videos.len(),
            1,
            "the refresh keeps earlier items visible"
        );
    }

    /// Each collection distinguishes loading, empty and failure, and Retry repeats the failed page.
    #[test]
    fn empty_and_failed_collections_recover() {
        let (mut home, mut tickets) = ready(Vec::new(), None);
        assert_eq!(home.feed().load, Load::Ready);
        assert_eq!(home.feed().videos.len(), 0);
        assert_eq!(home.lines(), vec![Line::Tabs, Line::Services]);
        let effects = press(&mut home, &mut tickets, &[Key::Right, Key::Ok]);
        let (ticket, _) = sent(&effects);
        let _ = home.receive(ticket, YouTubeReply::Failed, &mut tickets);
        assert_eq!(home.feed().load, Load::Failed);
        assert_eq!(home.lines().last(), Some(&Line::Retry));
        let effects = press(&mut home, &mut tickets, &[Key::Down, Key::Down, Key::Ok]);
        assert_eq!(
            sent(&effects).1,
            YouTubeRequest::Page {
                collection: YouTubeCollection::History,
                cursor: None
            }
        );
    }

    /// More continues the collection, keeps focus in place while loading and Retry repeats the same cursor.
    #[test]
    fn more_appends_and_retries_its_cursor() {
        let (mut home, mut tickets) = ready(vec![video("a")], Some("p2"));
        let _ = press(&mut home, &mut tickets, &[Key::Down, Key::Down, Key::Down]);
        assert_eq!(home.focused(), Some(Control::More));
        let effects = home.key(Key::Ok, &mut tickets);
        let (ticket, request) = sent(&effects);
        assert_eq!(
            request,
            YouTubeRequest::Page {
                collection: YouTubeCollection::Home,
                cursor: Some(PageToken("p2".into()))
            }
        );
        assert_eq!(home.focused(), Some(Control::More));
        assert_eq!(
            home.key(Key::Ok, &mut tickets).len(),
            0,
            "no duplicate continuation"
        );
        let _ = home.receive(ticket, YouTubeReply::Failed, &mut tickets);
        assert_eq!(home.focused(), Some(Control::Retry));
        assert_eq!(home.feed().videos.len(), 1);
        let (ticket, request) = sent(&home.key(Key::Ok, &mut tickets));
        assert!(
            matches!(request, YouTubeRequest::Page { cursor: Some(PageToken(cursor)), .. } if cursor == "p2")
        );
        let _ = home.receive(
            ticket,
            YouTubeReply::Page {
                videos: vec![video("b")],
                next: None,
            },
            &mut tickets,
        );
        assert_eq!(home.feed().videos.len(), 2);
        assert_eq!(home.focused(), Some(Control::Video(1, Part::Play)));
    }

    /// Selecting a video reads its account state once; Like sets, a second Like clears.
    #[test]
    fn rating_toggles_from_the_confirmed_state() {
        let (mut home, mut tickets) = ready(vec![video("a")], None);
        let effects = press(&mut home, &mut tickets, &[Key::Down, Key::Down]);
        let (check, request) = sent(&effects);
        assert_eq!(request, YouTubeRequest::Account(VideoId("a".into())));
        let id = VideoId("a".into());
        assert_eq!(home.key(Key::Right, &mut tickets).len(), 0);
        assert_eq!(
            home.key(Key::Ok, &mut tickets).len(),
            0,
            "rating waits for the account state"
        );
        let _ = home.receive(
            check,
            YouTubeReply::Account {
                rating: Rating::Like,
                saved: false,
            },
            &mut tickets,
        );
        let (ticket, request) = sent(&home.key(Key::Ok, &mut tickets));
        assert_eq!(
            request,
            YouTubeRequest::Rate {
                video: id.clone(),
                rating: Rating::None
            }
        );
        assert_eq!(home.rating(&id), Some(Rating::None));
        let _ = home.receive(ticket, YouTubeReply::Rated(Rating::None), &mut tickets);
        let (_, request) = sent(&press(&mut home, &mut tickets, &[Key::Right, Key::Ok]));
        assert_eq!(
            request,
            YouTubeRequest::Rate {
                video: id,
                rating: Rating::Dislike
            }
        );
    }

    /// A failed write shows the previous confirmed state; an older failure keeps a newer accepted intent.
    #[test]
    fn failed_writes_restore_confirmed_state_by_identity() {
        let (mut home, mut tickets) = ready(vec![video("a")], None);
        let (check, _) = sent(&press(&mut home, &mut tickets, &[Key::Down, Key::Down]));
        let _ = home.receive(
            check,
            YouTubeReply::Account {
                rating: Rating::None,
                saved: true,
            },
            &mut tickets,
        );
        let id = VideoId("a".into());
        let (first, request) = sent(&press(
            &mut home,
            &mut tickets,
            &[Key::Right, Key::Right, Key::Right, Key::Ok],
        ));
        assert_eq!(
            request,
            YouTubeRequest::Save {
                video: id.clone(),
                saved: false
            }
        );
        let (second, request) = sent(&home.key(Key::Ok, &mut tickets));
        assert_eq!(
            request,
            YouTubeRequest::Save {
                video: id.clone(),
                saved: true
            }
        );
        let _ = home.receive(first, YouTubeReply::Failed, &mut tickets);
        assert_eq!(
            home.saved(&id),
            Some(true),
            "the newer intent survives the older failure"
        );
        let (third, _) = sent(&home.key(Key::Ok, &mut tickets));
        let _ = home.receive(second, YouTubeReply::Saved(true), &mut tickets);
        assert_eq!(home.saved(&id), Some(false));
        let _ = home.receive(third, YouTubeReply::Failed, &mut tickets);
        assert_eq!(
            home.saved(&id),
            Some(true),
            "the confirmed state returns after failure"
        );
        assert_eq!(home.notice, Some(Notice::WriteFailed));
    }

    /// A failed account read is retried by activating a rating control.
    #[test]
    fn failed_account_read_retries_on_activation() {
        let (mut home, mut tickets) = ready(vec![video("a")], None);
        let (check, _) = sent(&press(&mut home, &mut tickets, &[Key::Down, Key::Down]));
        let _ = home.receive(check, YouTubeReply::Failed, &mut tickets);
        assert_eq!(home.known(&VideoId("a".into())), Some(Known::Failed));
        let (_, request) = sent(&press(&mut home, &mut tickets, &[Key::Right, Key::Ok]));
        assert_eq!(request, YouTubeRequest::Account(VideoId("a".into())));
    }

    /// Comments expand into a pageable thread, distinguish disabled comments, and Back restores focus.
    #[test]
    fn comments_page_and_collapse() {
        let (mut home, mut tickets) = ready(vec![video("a")], None);
        let (check, _) = sent(&press(&mut home, &mut tickets, &[Key::Down, Key::Down]));
        let _ = home.receive(
            check,
            YouTubeReply::Account {
                rating: Rating::None,
                saved: false,
            },
            &mut tickets,
        );
        let effects = press(
            &mut home,
            &mut tickets,
            &[Key::Right, Key::Right, Key::Right, Key::Right, Key::Ok],
        );
        let (ticket, request) = sent(&effects);
        assert_eq!(
            request,
            YouTubeRequest::Comments {
                video: VideoId("a".into()),
                cursor: None
            }
        );
        let comment = YouTubeComment {
            author: "Ana".into(),
            text: "Nice".into(),
        };
        let _ = home.receive(
            ticket,
            YouTubeReply::Comments {
                comments: vec![comment.clone()],
                next: Some(PageToken("c2".into())),
            },
            &mut tickets,
        );
        assert_eq!(home.focused(), Some(Control::Comment(0)));
        let (ticket, request) = sent(&press(&mut home, &mut tickets, &[Key::Down, Key::Ok]));
        assert!(matches!(
            request,
            YouTubeRequest::Comments {
                cursor: Some(_),
                ..
            }
        ));
        assert_eq!(home.key(Key::Back, &mut tickets), Vec::new());
        assert!(home.thread.is_none());
        assert_eq!(home.focused(), Some(Control::Video(0, Part::Comments)));
        assert!(
            !home.owns(ticket),
            "a collapsed thread discards its late page"
        );
        let (ticket, _) = sent(&home.key(Key::Ok, &mut tickets));
        let _ = home.receive(ticket, YouTubeReply::CommentsDisabled, &mut tickets);
        assert_eq!(
            home.thread.as_ref().map(|thread| thread.load),
            Some(Load::Disabled)
        );
        assert_eq!(home.lines().len(), 0);
    }

    /// Back returns from a collection to Home and closes from Home.
    #[test]
    fn back_returns_home_then_exits() {
        let (mut home, mut tickets) = ready(vec![video("a")], None);
        let _ = press(&mut home, &mut tickets, &[Key::Right, Key::Ok, Key::Down]);
        assert_eq!(home.active, YouTubeCollection::History);
        let (_, request) = sent(&home.key(Key::Back, &mut tickets));
        assert_eq!(
            request,
            YouTubeRequest::Page {
                collection: YouTubeCollection::Home,
                cursor: None
            }
        );
        assert_eq!(home.focused(), Some(Control::Tab(YouTubeCollection::Home)));
        assert_eq!(home.key(Key::Back, &mut tickets), vec![Effect::Close]);
    }

    /// Playback passes the `SponsorBlock` option, routes input to the player, and restores the selection after failure.
    #[test]
    fn playback_uses_options_and_restores_selection() {
        let (mut home, mut tickets) = ready(vec![video("a"), video("b")], None);
        let _ = press(&mut home, &mut tickets, &[Key::Down, Key::Right, Key::Ok]);
        assert!(home.sponsor_block);
        let effects = press(&mut home, &mut tickets, &[Key::Down, Key::Down]);
        let (check, _) = sent(&effects);
        let _ = home.receive(
            check,
            YouTubeReply::Account {
                rating: Rating::None,
                saved: false,
            },
            &mut tickets,
        );
        let (ticket, request) = sent(&press(&mut home, &mut tickets, &[Key::Left, Key::Ok]));
        assert_eq!(
            request,
            YouTubeRequest::Play {
                video: VideoId("b".into()),
                watch_url: "https://www.youtube.com/watch?v=b".into(),
                sponsor_block: true
            }
        );
        for (key, control) in [
            (Key::Ok, YouTubePlaybackControl::Pause),
            (Key::Left, YouTubePlaybackControl::SeekBackward),
            (Key::Right, YouTubePlaybackControl::SeekForward),
            (Key::Up, YouTubePlaybackControl::Louder),
            (Key::Down, YouTubePlaybackControl::Quieter),
        ] {
            assert_eq!(
                home.key(key, &mut tickets),
                vec![Effect::Control(control)],
                "transport only, no duplicate playback"
            );
        }
        assert_eq!(home.focused(), Some(Control::Video(1, Part::Play)));
        assert_eq!(
            home.key(Key::Back, &mut tickets),
            vec![Effect::CancelPlayback]
        );
        let _ = home.receive(ticket, YouTubeReply::PlaybackFailed, &mut tickets);
        assert!(!home.playing);
        assert_eq!(home.notice, Some(Notice::PlaybackFailed));
        assert_eq!(home.focused(), Some(Control::Video(1, Part::Play)));
    }

    /// `DeArrow` prefers community titles and thumbnails and keeps the originals as fallbacks.
    #[test]
    fn dearrow_prefers_community_branding_with_fallbacks() {
        let (mut home, mut tickets) = ready(vec![video("a"), video("b")], None);
        let (ticket, request) = sent(&press(&mut home, &mut tickets, &[Key::Down, Key::Ok]));
        assert_eq!(
            request,
            YouTubeRequest::Branding(vec![VideoId("a".into()), VideoId("b".into())])
        );
        let _ = home.receive(
            ticket,
            YouTubeReply::Branding(vec![(
                VideoId("a".into()),
                Branding {
                    title: Some("Community".into()),
                    thumbnail_url: Some("https://dearrow.example/a.jpg".into()),
                },
            )]),
            &mut tickets,
        );
        let [a, b] = [video("a"), video("b")];
        assert_eq!(home.title(&a), "Community");
        assert_eq!(home.title(&b), "Title b");
        assert_eq!(
            home.artwork(&a),
            [
                Some("https://dearrow.example/a.jpg"),
                Some("https://i.ytimg.com/vi/a/hqdefault.jpg")
            ]
        );
        assert_eq!(
            home.key(Key::Ok, &mut tickets).len(),
            0,
            "turning off needs no lookup"
        );
        assert_eq!(home.title(&a), "Title a");
        assert_eq!(
            home.key(Key::Ok, &mut tickets).len(),
            0,
            "lookups are not repeated"
        );
    }

    /// A failed `DeArrow` lookup leaves originals and does not block playback.
    #[test]
    fn dearrow_failure_keeps_video_playable() {
        let (mut home, mut tickets) = ready(vec![video("a")], None);
        let (ticket, _) = sent(&press(&mut home, &mut tickets, &[Key::Down, Key::Ok]));
        let _ = home.receive(ticket, YouTubeReply::Failed, &mut tickets);
        let a = video("a");
        assert_eq!(home.title(&a), "Title a");
        let _ = press(&mut home, &mut tickets, &[Key::Down, Key::Left]);
        let effects = home.key(Key::Ok, &mut tickets);
        assert!(matches!(sent(&effects).1, YouTubeRequest::Play { .. }));
    }

    /// Pointer activation focuses and activates the same control as the remote.
    #[test]
    fn click_matches_remote_activation() {
        let (mut home, mut tickets) = ready(vec![video("a")], None);
        let effects = home.click(Position { line: 0, column: 2 }, &mut tickets);
        assert_eq!(
            home.focused(),
            Some(Control::Tab(YouTubeCollection::Trending))
        );
        assert_eq!(
            sent(&effects).1,
            YouTubeRequest::Page {
                collection: YouTubeCollection::Trending,
                cursor: None
            }
        );
    }
}
