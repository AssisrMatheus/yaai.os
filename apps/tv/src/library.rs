//! Native library boundary. The account worker keeps protocol keys and cursors private.
//! spec: docs/specs/tv-library.spec.md
use yaai_profile_store::ProfileStore;
use yaai_services::queue::ProfileId;

#[cfg(any(target_os = "android", test))]
mod catalog;

/// Jellyfin server session.
pub mod jellyfin;
/// Profile-bound queue references.
pub mod lineup;
mod mixed;
/// Plex server session.
pub mod plex;
/// Cross-library search and source selection.
pub mod search;
/// Home shortcuts to server libraries.
pub mod shortcuts;
#[cfg(any(target_os = "android", test))]
mod siblings;
/// File choices retained for one playback session.
pub mod versions;
/// Spare sessions that prefetch a likely route and hand it over.
#[cfg(any(target_os = "android", test))]
mod warm;

/// Observed clock for a direct step. Stop the prior session only after its successor resolves.
/// spec: docs/specs/tv-library.spec.md#timeline
struct FinalClock {
    /// Original player session.
    session: String,
    /// Position observed on the player.
    position: std::time::Duration,
    /// Known media length.
    duration: std::time::Duration,
}

/// A viewer-scoped discovery query, kept separate from typed search terms.
/// spec: docs/specs/tv-library.spec.md#discovery
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shelf {
    /// Independent discovery rows in default Home.
    Mixed,
    /// Incomplete playback.
    Resume,
    /// Playable movies and episodes in descending addition order.
    Recent,
    /// Played movies and episodes in descending viewing order.
    Watched,
    /// Newest music tracks.
    Music,
}

/// Limit each component independently, so a long parent cannot displace a season.
/// spec: docs/specs/tv-library.spec.md#browse
const HEADING_COMPONENT: usize = 128;

/// Keep provider metadata on a single heading line, without repeating a title.
/// spec: docs/specs/tv-library.spec.md#browse
fn folder_heading(title: &str, parent: Option<&str>) -> String {
    let component = |value: &str| {
        let bounded: String = value.trim().chars().take(HEADING_COMPONENT).collect();
        bounded.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    let title = component(title);
    match parent.map(component) {
        Some(p) if !p.is_empty() && p != title => format!("{p} · {title}"),
        _ => title,
    }
}

/// spec: docs/specs/tv-library.spec.md#browse
#[test]
fn folder_headings_keep_distinct_parent_context() {
    assert_eq!(
        folder_heading(" Season 2 ", Some("Show\nName")),
        "Show Name · Season 2"
    );
    assert_eq!(folder_heading("Artist", Some(" Artist ")), "Artist");
    let long = "光".repeat(HEADING_COMPONENT);
    assert_eq!(
        folder_heading("S1", Some(&format!("{long}x"))),
        format!("{long} · S1")
    );
}

/// One explicit request to a single source.
pub enum Request<'a> {
    /// Restore this profile, or return Connect.
    Restore,
    /// Start pairing. Only Jellyfin takes an origin.
    Pair(&'a str),
    /// Recheck the active request after a blocking approval poll, before persistence.
    Poll(&'a dyn Fn() -> bool),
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
    /// Cancellable mixed discovery for a Library preview.
    CatalogHome(&'a std::sync::atomic::AtomicBool),
    /// Search across this source.
    Search(&'a str),
    /// Descend into a collection or resolve a playable row.
    Open(usize),
    /// Request the following page.
    More,
    /// Restore previous collection, or return Exit.
    Back,
}

/// Carry credentials to the image loader only when at least one resource exists.
/// spec: docs/specs/tv-library.spec.md#browse
#[cfg(any(target_os = "android", test))]
fn artwork_plan(
    details: &serde_json::Value,
    origin: &str,
    header: (&str, &str),
    cover: Option<&str>,
    fallback: Option<&str>,
    logo: Option<&str>,
) -> serde_json::Value {
    let (header, value) = header;
    match (cover, logo) {
        (None, None) => serde_json::json!({"details":details}),
        (None, Some(title)) => serde_json::json!({
            "details":details,"origin":origin,"header":header,"value":value,"logo":title
        }),
        (Some(image), title) => serde_json::json!({
            "details":details,"origin":origin,"header":header,"value":value,"logo":title,
            "cover":image,"fallback":fallback.filter(|other| *other != image)
        }),
    }
}

/// spec: docs/specs/tv-library.spec.md#browse
#[test]
fn logo_only_items_keep_their_own_authentication_without_a_cover() {
    let details = serde_json::json!({"seconds":100});
    for (header, origin, path) in [
        (
            "Authorization",
            "https://jf.invalid",
            "/Items/1/Images/Logo?tag=a",
        ),
        (
            "X-Plex-Token",
            "https://plex.invalid",
            "/library/metadata/1/clearLogo/2",
        ),
    ] {
        let url = format!("{origin}{path}");
        let plan = artwork_plan(&details, origin, (header, "test"), None, None, Some(&url));
        assert_eq!(
            plan,
            serde_json::json!({"details":details,"origin":origin,"header":header,"value":"test","logo":url})
        );
        let empty = artwork_plan(&details, origin, (header, "test"), None, None, None);
        assert_eq!(empty, serde_json::json!({"details":details}));
    }
}

/// Project a visible item's descriptive fields separately from its private transport.
/// spec: docs/specs/tv-library.spec.md#browse
#[cfg(any(target_os = "android", test))]
fn description(
    summary: Option<&str>,
    duration: Option<std::time::Duration>,
    position: Option<std::time::Duration>,
    playable: bool,
) -> serde_json::Value {
    let text = catalog::synopsis(summary);
    let seconds = duration.unwrap_or_default().as_secs();
    let resume = position.unwrap_or_default().as_secs();
    serde_json::json!({"summary":text.trim(),"seconds":seconds,"playable":playable,
        "resume":if resume < seconds {resume} else {0}})
}

#[test]
fn details_bound_unicode_and_drop_finished_resume_positions() {
    use std::time::Duration;
    let length = Some(Duration::from_secs(125));
    let fields = description(Some(&"🎬".repeat(2049)), length, length, true);
    assert_eq!(fields["summary"], "🎬".repeat(2048));
    assert_eq!(fields["resume"], 0);
    assert_eq!(
        description(Some(" A\nB "), length, Some(Duration::from_secs(4)), true),
        serde_json::json!({"summary":"A B","seconds":125,"resume":4,"playable":true})
    );
}

/// Keep episode coordinates ahead of long series names on narrow cards.
/// spec: docs/specs/tv-library.spec.md#browse
fn episode_label(season: Option<u32>, episode: Option<u32>, end: Option<u32>) -> Option<String> {
    let number = episode?;
    let prefix = season.map_or_else(String::new, |n| format!("S{n}"));
    let suffix = end
        .filter(|n| *n > number)
        .map_or_else(String::new, |n| format!("–{n}"));
    Some(format!("{prefix}E{number}{suffix}"))
}

#[test]
fn episode_labels_keep_specials_and_ranges_without_guessing_missing_coordinates() {
    assert_eq!(
        episode_label(Some(0), Some(2), Some(3)).as_deref(),
        Some("S0E2–3")
    );
    assert_eq!(episode_label(None, Some(1), Some(1)).as_deref(), Some("E1"));
    assert_eq!(episode_label(Some(1), None, Some(1)), None);
}

/// Logical library content independent of display geometry and translated labels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MediaKind {
    /// Movie, series or season.
    Title,
    /// Album or artist.
    Music,
    /// A playable song.
    Track,
    /// Episode, clip or general collection.
    Other,
}

/// Renderable row without network capabilities.
pub struct Row {
    /// Private metadata for the viewer-scoped catalog.
    #[cfg(any(target_os = "android", test))]
    info: catalog::Info,
    /// Default Home group only. Absent on regular collections and search.
    shelf: Option<mixed::Group>,
    /// Private matching evidence, never serialized to a display row.
    candidate: Option<yaai_services::identity::Candidate>,
    /// Library, folder or media name.
    pub title: String,
    /// Context such as artist, show or year.
    pub detail: String,
    /// Plex section icon, absent on media.
    pub section: Option<&'static str>,
    /// Activating this row opens playback.
    pub playable: bool,
    /// Content type supplied by the server.
    pub kind: MediaKind,
}

/// An approved text file bound to the original authenticated playback transport.
/// spec: docs/specs/tv-library.spec.md#external-subtitles
#[derive(Clone)]
pub struct TextFile {
    /// Forced role independent of the presentation label.
    pub forced: bool,
    /// Provider explicitly identified hearing assistance.
    pub hearing_impaired: bool,
    /// Same-origin, token-free address.
    pub url: String,
    /// Native text parser identifier.
    pub format: &'static str,
    /// Display name when supplied by the server.
    pub name: Option<String>,
    /// Language when identified.
    pub language: Option<String>,
}

/// Passed directly to the media transport. Never format or persist.
pub struct Stream {
    /// Namespaced provider identity, fingerprinted before crossing the bridge.
    pub playback_group: String,
    /// Direct file choices for this title only. Empty for a single file.
    pub versions: Vec<versions::Version>,
    /// Media name for the overlay.
    pub title: String,
    /// Original release year from this provider item.
    pub release_year: Option<u16>,
    /// Validated server root and logo for the current title only.
    #[cfg(any(target_os = "android", test))]
    logo: Option<Box<TitleLogo>>,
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
    /// An original audio track must remain audible after repackaging.
    pub expects_audio: bool,
    /// External subtitles for this exact file, independent of the delivery mode.
    pub files: Vec<TextFile>,
    /// Music transport.
    pub music: bool,
}

/// Bind a title image to the same provider that supplied the stream.
/// spec: docs/specs/tv-library.spec.md#browse
#[cfg(any(target_os = "android", test))]
struct TitleLogo {
    /// Authenticated server root.
    origin: String,
    /// Validated provider image.
    image: String,
}

#[cfg(any(target_os = "android", test))]
impl Stream {
    /// Only the image loader receives this temporary authenticated plan.
    /// spec: docs/specs/tv-library.spec.md#browse
    fn title_artwork(&self) -> Option<serde_json::Value> {
        let logo = self.logo.as_ref()?;
        Some(artwork_plan(
            &serde_json::Value::Null,
            &logo.origin,
            (self.header, &self.value),
            None,
            None,
            Some(&logo.image),
        ))
    }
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
    Play(Box<Stream>),
    /// Return to main navigation.
    Exit,
    /// Retry the last operation.
    Failed,
    /// Retry durable storage.
    Storage,
}

/// Platform-independent, worker-owned protocol state.
pub trait Session {
    /// Only navigable library roots provide keys. Never expose one to presentation.
    /// spec: docs/specs/tv-library.spec.md#discovery
    fn library_key(&self, index: usize) -> Option<&str>;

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

impl std::fmt::Debug for TextFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("TextFile([redacted])")
    }
}

impl std::fmt::Debug for Stream {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Stream([redacted])")
    }
}

#[cfg(target_os = "android")]
mod bridge;
