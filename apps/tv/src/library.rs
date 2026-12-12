//! Native library boundary. The account worker keeps protocol keys and cursors private.
//! spec: docs/specs/tv-library.spec.md
use yaai_profile_store::ProfileStore;
use yaai_services::queue::ProfileId;

/// Jellyfin server session.
pub mod jellyfin;
/// Profile-bound queue references.
pub mod lineup;
/// Plex server session.
pub mod plex;
/// Cross-library search and source selection.
pub mod search;

/// A viewer-scoped discovery query, kept separate from typed search terms.
/// spec: docs/specs/tv-library.spec.md#discovery
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shelf {
    /// Incomplete playback.
    Resume,
    /// Playable movies and episodes in descending addition order.
    Recent,
    /// Played movies and episodes in descending viewing order.
    Watched,
    /// Newest music tracks.
    Music,
}

/// One explicit request to a single source.
pub enum Request<'a> {
    /// Restore this profile, or return Connect.
    Restore,
    /// Start pairing. Only Jellyfin takes an origin.
    Pair(&'a str),
    /// Query an existing challenge.
    Poll,
    /// Drop pending sign-in.
    Cancel,
    /// Retry a failed grant save.
    RetrySave,
    /// Clear only this profile's provider.
    Forget,
    /// Choose a Plex server.
    Server(usize),
    /// List configured libraries.
    Root,
    /// Read a discovery collection.
    Collection(Shelf),
    /// Search across this source.
    Search(&'a str),
    /// Descend into a collection or resolve a playable row.
    Open(usize),
    /// Request the following page.
    More,
    /// Restore previous collection, or return Exit.
    Back,
}

/// Renderable row without network capabilities.
pub struct Row {
    /// Private matching evidence, never serialized to a display row.
    candidate: Option<yaai_services::identity::Candidate>,
    /// Library, folder or media name.
    pub title: String,
    /// Context such as artist, show or year.
    pub detail: String,
    /// Activating this row opens playback.
    pub playable: bool,
}

/// Passed directly to the media transport. Never format or persist.
pub struct Stream {
    /// Media name for the overlay.
    pub title: String,
    /// Direct media endpoint.
    pub url: String,
    /// Authentication header name.
    pub header: &'static str,
    /// Authentication header value.
    pub value: String,
    /// Resume point in milliseconds.
    pub position: u64,
    /// Credited performers for the music view.
    pub artist: Option<String>,
    /// Album title for the music view.
    pub album: Option<String>,
    /// Validated server image for the cover loader only.
    pub cover: Option<String>,
    /// Music transport.
    pub music: bool,
}

/// Worker reply, deliberately with redacted diagnostics.
pub enum Reply {
    /// Offer sign-in.
    Connect,
    /// Show a short-lived user code.
    Code(String),
    /// Continue polling.
    Pending,
    /// Verification timed out.
    Expired,
    /// Choose a server.
    Servers(Vec<String>),
    /// Full current collection, next page availability and focus index.
    Page(Vec<Row>, bool, usize),
    /// Open a direct source.
    Play(Stream),
    /// Return to main navigation.
    Exit,
    /// Retry the last operation.
    Failed,
    /// Retry durable storage.
    Storage,
}

/// Platform-independent, worker-owned protocol state.
pub trait Session {
    /// Discard redundant navigation history after a top-level combined query.
    fn retain_current(&mut self) {}

    /// A persisted server is ready for queries.
    fn connected(&self) -> bool;
    /// Execute a bounded action for the profile assigned at construction.
    fn request(&mut self, store: &mut ProfileStore, request: Request<'_>) -> Reply;
    /// Create a disconnected session with a stable profile-scoped device identifier.
    fn new(owner: ProfileId, device: String) -> Self;
}

impl std::fmt::Debug for Request<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Request([redacted])")
    }
}

impl std::fmt::Debug for Reply {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Reply([redacted])")
    }
}

impl std::fmt::Debug for Row {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Row([redacted])")
    }
}

impl std::fmt::Debug for Stream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Stream([redacted])")
    }
}

#[cfg(target_os = "android")]
mod bridge;
