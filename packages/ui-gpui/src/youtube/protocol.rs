//! Typed operations exchanged between the `YouTube` screens and the session-owning worker.
//! screen: docs/screens/youtube-home.screen.md#events
//!
//! Account credentials and provider calls stay on the worker side; the screens only describe intent.

use super::YouTubePlaybackControl;
use std::time::Duration;

/// Provider identity of one video.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct VideoId(pub String);

/// Opaque provider continuation for the next page of a collection or comment thread.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageToken(pub String);

/// One browsable collection of the signed-in account.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum YouTubeCollection {
    /// The signed-in `YouTube` TV Home feed.
    Home,
    /// The account's watch history, in provider order.
    History,
    /// Provider Trending, requested only on explicit selection.
    Trending,
    /// The account's Watch later list, in provider order.
    WatchLater,
}

impl YouTubeCollection {
    /// Collections in the order the tab row presents them.
    pub const ALL: [Self; 4] = [Self::Home, Self::History, Self::Trending, Self::WatchLater];
}

/// The account's rating of one video.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Rating {
    /// Neither liked nor disliked.
    #[default]
    None,
    /// Liked.
    Like,
    /// Disliked.
    Dislike,
}

/// One selectable video from a collection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct YouTubeVideo {
    /// Provider identity, used for ratings, saved state, comments and community branding.
    pub id: VideoId,
    /// Provider title.
    pub title: String,
    /// Optional provider thumbnail.
    pub thumbnail_url: Option<String>,
    /// Validated canonical watch URL.
    pub watch_url: String,
}

/// Community title and thumbnail for one video; each part is optional and the original remains the fallback.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Branding {
    /// Community title, when one is available.
    pub title: Option<String>,
    /// Community thumbnail, when one is available.
    pub thumbnail_url: Option<String>,
}

/// One top-level comment on a video.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct YouTubeComment {
    /// Display name of the author.
    pub author: String,
    /// Plain comment text.
    pub text: String,
}

/// One operation submitted to the session-owning worker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum YouTubeRequest {
    /// Restore the saved authorization on screen entry.
    Restore,
    /// Request a new device grant.
    SignIn,
    /// Check the pending grant once.
    Poll,
    /// Fetch the first page of a collection, or the continuation after `cursor`.
    Page {
        /// Collection to read.
        collection: YouTubeCollection,
        /// Continuation, or `None` for the first page.
        cursor: Option<PageToken>,
    },
    /// Read the account's rating and Watch later membership of the selected video.
    Account(VideoId),
    /// Set or clear the account's rating of one video.
    Rate {
        /// Video to rate.
        video: VideoId,
        /// Requested rating; [`Rating::None`] clears it.
        rating: Rating,
    },
    /// Add the video to Watch later or remove it.
    Save {
        /// Video to change.
        video: VideoId,
        /// Requested membership.
        saved: bool,
    },
    /// Fetch the first page of comments, or the continuation after `cursor`.
    Comments {
        /// Video whose comments to read.
        video: VideoId,
        /// Continuation, or `None` for the first page.
        cursor: Option<PageToken>,
    },
    /// Look up `DeArrow` community branding for videos; failures leave the originals.
    Branding(Vec<VideoId>),
    /// Stream one explicitly activated video on the native player and report progress to the account's history.
    Play {
        /// Video to play.
        video: VideoId,
        /// Validated canonical watch URL.
        watch_url: String,
        /// Skip `SponsorBlock` sponsor segments; a `SponsorBlock` failure must leave the video playable.
        sponsor_block: bool,
    },
    /// Forget the session.
    SignOut,
}

/// Worker response without account credentials.
#[derive(Debug, Clone, PartialEq, Eq)]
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
    /// One page of a collection, answering [`YouTubeRequest::Page`].
    Page {
        /// Items in provider order.
        videos: Vec<YouTubeVideo>,
        /// Continuation for the next page.
        next: Option<PageToken>,
    },
    /// The confirmed account state of one video, answering [`YouTubeRequest::Account`].
    Account {
        /// Current rating.
        rating: Rating,
        /// Whether the video is in Watch later.
        saved: bool,
    },
    /// The account confirmed a rating, answering [`YouTubeRequest::Rate`].
    Rated(Rating),
    /// The account confirmed Watch later membership, answering [`YouTubeRequest::Save`].
    Saved(bool),
    /// One page of comments, answering [`YouTubeRequest::Comments`].
    Comments {
        /// Comments in provider order.
        comments: Vec<YouTubeComment>,
        /// Continuation for the next page.
        next: Option<PageToken>,
    },
    /// The video's owner turned comments off.
    CommentsDisabled,
    /// Community branding found for some of the requested videos, answering [`YouTubeRequest::Branding`].
    Branding(Vec<(VideoId, Branding)>),
    /// Viewer declined the grant.
    Denied,
    /// Grant or session expired.
    Expired,
    /// Recoverable service failure.
    Failed,
    /// Newly issued authorization could not be stored; retrying the same step stores it again.
    SaveFailed,
    /// OAuth client settings are missing.
    Configuration,
    /// Worker cleared its session.
    SignedOut,
    /// Native playback ended or was dismissed.
    Played,
    /// Native playback could not complete; retain the screen for retry.
    PlaybackFailed,
}

/// Identity of one submitted operation, echoed with its reply so stale results can be discarded.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(super) struct Ticket(pub(super) u64);

/// Issues increasing tickets for one window.
#[derive(Debug, Default)]
pub(super) struct Tickets {
    /// Last issued value.
    last: u64,
}

impl Tickets {
    /// Issue the next ticket.
    pub(super) fn issue(&mut self) -> Ticket {
        self.last = self.last.saturating_add(1);
        Ticket(self.last)
    }
}

/// Work the native interpreter performs after an update.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Effect {
    /// Submit one operation to the worker.
    Send(Ticket, YouTubeRequest),
    /// Open the provider verification address after explicit activation.
    Open(String),
    /// Forward one transport intent to the native player.
    Control(YouTubePlaybackControl),
    /// Stop the native player; the worker answers the playback request.
    CancelPlayback,
    /// Drop every queued operation of the previous session.
    Reset,
    /// Close the window.
    Close,
}
