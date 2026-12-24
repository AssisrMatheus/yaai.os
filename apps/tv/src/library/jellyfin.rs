//! Worker-owned Jellyfin session for TV browsing and direct playback.
//! Keeps provider tokens, Quick Connect challenges, item handles, pagination cursors
//! and active media identity private to the background worker.
//! spec: docs/specs/tv-library.spec.md
//! spec: docs/specs/jellyfin-source.spec.md
//! spec: docs/specs/profile-store.spec.md

use std::{
    fmt,
    time::{Duration, Instant},
};

use yaai_jellyfin_source::{
    Error as SourceError, Jellyfin as SourceClient,
    catalogue::{Cursor, Item, ItemId, Kind},
    playback::{Direct, Track},
    quick_connect::QuickConnect,
    timeline::Timeline,
};
use yaai_profile_store::{
    ProfileStore,
    grants::{Grant, Provider, Secret, UserId},
};
use yaai_services::queue::ProfileId;

#[cfg(any(target_os = "android", test))]
use super::catalog::{self, Info, Target};
use super::{Reply, Request, Row, Session, Shelf, Stream};

/// Observed player state accepted by [`Jellyfin::report`].
pub use yaai_jellyfin_source::timeline::PlaybackState;

/// HTTP header carrying the `MediaBrowser` authorization value to the player bridge.
/// spec: docs/specs/jellyfin-source.spec.md#direct-playback
const AUTH_HEADER: &str = "Authorization";

/// Maximum lifetime of a Quick Connect challenge before local expiry.
/// spec: docs/specs/jellyfin-source.spec.md#quick-connect
const QUICK_CONNECT_LIFETIME: Duration = Duration::from_secs(600);

/// Worker-only handle for the currently active Jellyfin title, retained for playback progress.
/// Never carries credentials, endpoints or headers.
/// spec: docs/specs/tv-library.spec.md#browse
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveMedia {
    /// Provider identity of the active title.
    id: ItemId,
    /// Whether the active title uses the music transport.
    music: bool,
    /// Source order used for an explicit audio preference across modes.
    audio: Box<[Track]>,
    /// Separate text tracks for alternate deliveries in original source order.
    subtitles: Box<[Track]>,
    /// Reported total running time when supplied by Jellyfin.
    duration: Option<Duration>,
}

impl ActiveMedia {
    /// Provider identity of the active title.
    #[must_use]
    pub fn id(&self) -> &ItemId {
        &self.id
    }

    /// Whether the active title uses the music transport.
    #[must_use]
    pub const fn music(&self) -> bool {
        self.music
    }

    /// Reported total running time when supplied by Jellyfin.
    #[must_use]
    pub const fn duration(&self) -> Option<Duration> {
        self.duration
    }
}

/// Ordered page returned by the internal Jellyfin backend seam.
struct Batch<K> {
    /// Renderable items in provider order.
    items: Vec<Item>,
    /// Opaque continuation token for the next page, if available.
    next: Option<K>,
}

/// Authenticated Jellyfin operations required by the worker session.
trait ClientApi {
    /// A client without a collections endpoint cannot supply a cursor.
    #[cfg(any(target_os = "android", test))]
    fn collections(
        &self,
        _cursor: Option<Self::Cursor>,
    ) -> Result<Batch<Self::Cursor>, SourceError> {
        Err(SourceError::InvalidInput)
    }
    /// Opaque pagination cursor type for this backend.
    type Cursor: Copy;

    /// Authenticated user identifier for durable storage.
    fn user_id(&self) -> &str;
    /// Durable session token for secure profile storage only.
    fn token(&self) -> &str;
    /// Authorization header value for same-origin direct playback without redirects.
    fn authorization(&self) -> &str;
    /// Origin for same-server artwork requests.
    #[cfg(any(target_os = "android", test))]
    fn server_root(&self) -> &str;
    /// List configured libraries visible to the authenticated user.
    fn libraries(&self) -> Result<Vec<Item>, SourceError>;
    /// Browse immediate children of a library, folder, show, season, artist or album.
    fn children(
        &self,
        parent: &ItemId,
        cursor: Option<Self::Cursor>,
    ) -> Result<Batch<Self::Cursor>, SourceError>;
    /// Search across all libraries for a nonblank term.
    fn search(
        &self,
        term: &str,
        cursor: Option<Self::Cursor>,
    ) -> Result<Batch<Self::Cursor>, SourceError>;
    /// Read one page of a discovery collection.
    fn collection(
        &self,
        collection: Shelf,
        cursor: Option<Self::Cursor>,
    ) -> Result<Batch<Self::Cursor>, SourceError>;
    /// Resolve a direct static playback plan for a playable item.
    fn playback(&self, item: &Item) -> Result<Vec<(Option<u32>, Direct)>, SourceError>;
    /// Older servers may have no membership endpoint.
    fn movie_collection(&self, _id: &ItemId) -> Option<ItemId> {
        None
    }
    /// Report one observed state for the active timeline.
    fn report(
        &self,
        timeline: &mut Timeline,
        state: PlaybackState,
        position: Duration,
        duration: Duration,
        session: &str,
    ) -> Result<(), SourceError>;
}

/// Internal seam isolating Jellyfin network I/O and monotonic time for offline tests.
trait Backend {
    /// Pending Quick Connect challenge owned by the worker.
    type Challenge;
    /// Authenticated Jellyfin client owned by the worker.
    type Client: ClientApi;
    /// Monotonic clock sample used for pairing expiry.
    type Instant: Copy;

    /// Sample monotonic time at the worker boundary.
    fn now(&self) -> Self::Instant;
    /// Monotonic duration elapsed since `started`.
    fn elapsed(&self, started: Self::Instant) -> Duration;
    /// Initiate Quick Connect pairing on the configured server.
    fn initiate(&self, server: &str, device: &str) -> Result<Self::Challenge, SourceError>;
    /// Read the six-digit pairing code for the pairing surface.
    fn code(challenge: &Self::Challenge) -> &str;
    /// Poll a pending challenge with elapsed monotonic time since initiation.
    fn poll(
        &self,
        challenge: &Self::Challenge,
        elapsed: Duration,
    ) -> Result<Option<Self::Client>, SourceError>;
    /// Restore a saved session for its server and profile device identity without I/O.
    fn restore(
        &self,
        server: &str,
        device: &str,
        user_id: &str,
        token: &str,
    ) -> Result<Self::Client, SourceError>;
}

/// Production backend backed by `yaai_jellyfin_source` and monotonic host time.
#[derive(Clone, Copy)]
struct Live;

impl ClientApi for SourceClient {
    #[cfg(any(target_os = "android", test))]
    fn collections(
        &self,
        cursor: Option<Self::Cursor>,
    ) -> Result<Batch<Self::Cursor>, SourceError> {
        let page = SourceClient::collections(self, cursor)?;
        Ok(Batch {
            items: page.items,
            next: page.next,
        })
    }
    type Cursor = Cursor;

    fn user_id(&self) -> &str {
        SourceClient::user_id(self)
    }

    fn token(&self) -> &str {
        SourceClient::token(self)
    }

    fn authorization(&self) -> &str {
        SourceClient::authorization(self)
    }

    #[cfg(any(target_os = "android", test))]
    fn server_root(&self) -> &str {
        SourceClient::server_root(self)
    }

    fn libraries(&self) -> Result<Vec<Item>, SourceError> {
        SourceClient::libraries(self)
    }

    fn children(
        &self,
        parent: &ItemId,
        cursor: Option<Self::Cursor>,
    ) -> Result<Batch<Self::Cursor>, SourceError> {
        let page = SourceClient::children(self, parent, cursor)?;
        Ok(Batch {
            items: page.items,
            next: page.next,
        })
    }

    fn search(
        &self,
        term: &str,
        cursor: Option<Self::Cursor>,
    ) -> Result<Batch<Self::Cursor>, SourceError> {
        let page = SourceClient::search(self, term, cursor)?;
        Ok(Batch {
            items: page.items,
            next: page.next,
        })
    }

    fn collection(
        &self,
        collection: Shelf,
        cursor: Option<Self::Cursor>,
    ) -> Result<Batch<Self::Cursor>, SourceError> {
        let page = match collection {
            Shelf::Mixed => return Err(SourceError::InvalidInput),
            Shelf::Resume => SourceClient::resume(self, cursor),
            Shelf::Music => SourceClient::music(self, cursor),
            Shelf::Recent => SourceClient::recent_video(self, cursor),
            Shelf::Watched => SourceClient::watched(self, cursor),
        }?;
        Ok(Batch {
            items: page.items,
            next: page.next,
        })
    }

    fn playback(&self, item: &Item) -> Result<Vec<(Option<u32>, Direct)>, SourceError> {
        SourceClient::play_versions(self, item)
    }

    fn movie_collection(&self, id: &ItemId) -> Option<ItemId> {
        SourceClient::movie_collection(self, id).ok().flatten()
    }

    fn report(
        &self,
        timeline: &mut Timeline,
        state: PlaybackState,
        position: Duration,
        duration: Duration,
        session: &str,
    ) -> Result<(), SourceError> {
        SourceClient::report(self, timeline, state, position, duration, session)
    }
}

impl Backend for Live {
    type Challenge = QuickConnect;
    type Client = SourceClient;
    type Instant = Instant;

    #[expect(
        clippy::disallowed_methods,
        reason = "BP-RUST-075: the worker boundary supplies monotonic time for Quick Connect expiry"
    )]
    fn now(&self) -> Self::Instant {
        Instant::now()
    }

    fn elapsed(&self, started: Self::Instant) -> Duration {
        self.now().saturating_duration_since(started)
    }

    fn initiate(&self, server: &str, device: &str) -> Result<Self::Challenge, SourceError> {
        QuickConnect::initiate(server, device)
    }

    fn code(challenge: &Self::Challenge) -> &str {
        challenge.code()
    }

    fn poll(
        &self,
        challenge: &Self::Challenge,
        elapsed: Duration,
    ) -> Result<Option<Self::Client>, SourceError> {
        challenge.poll(elapsed)
    }

    fn restore(
        &self,
        server: &str,
        device: &str,
        user_id: &str,
        token: &str,
    ) -> Result<Self::Client, SourceError> {
        SourceClient::restore(server, device, user_id, token)
    }
}

/// Collection source used so `More` appends the matching next page only.
enum Query {
    /// User-created groups.
    #[cfg(any(target_os = "android", test))]
    Collections,
    /// Default Home first pages with provider-local series folders.
    Mixed(super::mixed::Mixed<Item>),
    /// Configured libraries (`UserViews`, single unpaged list).
    Root,
    /// Discovery collection bound to its original filters.
    Collection(Shelf),
    /// Recursive search for a trimmed nonblank term.
    Search(String),
    /// Immediate children of a library, folder, show, season, artist or album.
    Children(ItemId),
}

/// Worker-owned collection level with provider item handles, cursor and focus index.
struct View<K> {
    /// Entered folder name, absent on independent top-level queries.
    heading: Option<String>,
    /// Source query that populated `items`.
    query: Query,
    /// Provider items in exact source order; indices correspond to rendered rows.
    items: Vec<Item>,
    /// Next-page cursor for this collection, absent when exhausted or unpaged.
    next: Option<K>,
    /// Row index to restore on `Back` or return after append.
    focus: usize,
}

impl<K> View<K> {
    /// Keep the same rows when restoring a mixed page from a series folder.
    fn reply(&self) -> Reply {
        let mut result = rows(&self.items);
        if let Query::Mixed(mixed) = &self.query {
            mixed.annotate(&mut result);
        }
        Reply::Page(result, self.next.is_some(), self.focus)
    }

    /// Return the local series only when this exact row is a folder.
    fn folder(&self, index: usize) -> Option<&super::mixed::Series<Item>> {
        let Query::Mixed(mixed) = &self.query else {
            return None;
        };
        mixed.folders.get(&index)
    }

    /// Load a shelf or the bounded discovery pages in one authenticated session.
    /// spec: docs/specs/tv-library.spec.md#discovery
    fn discover(
        client: &impl ClientApi<Cursor = K>,
        shelf: Shelf,
        cancelled: Option<&std::sync::atomic::AtomicBool>,
    ) -> Result<Self, SourceError> {
        let (query, items, next) = if shelf == Shelf::Mixed {
            let (items, mixed) = super::mixed::load(
                |kind| {
                    if cancelled.is_some_and(|flag| flag.load(std::sync::atomic::Ordering::Relaxed))
                    {
                        Ok(Vec::new())
                    } else {
                        client.collection(kind, None).map(|batch| batch.items)
                    }
                },
                |error| matches!(error, SourceError::Unauthorized),
                |item| item.id.as_ref(),
                |item| {
                    item.series
                        .as_deref()
                        .filter(|title| item.kind == Kind::Episode && !title.trim().is_empty())
                },
                |item| item.series_id.as_ref().map(AsRef::as_ref),
                |item| (item.parent_index, item.index),
            )?;
            (Query::Mixed(mixed), items, None)
        } else {
            let batch = client.collection(shelf, None)?;
            (Query::Collection(shelf), batch.items, batch.next)
        };
        Ok(Self {
            heading: None,
            query,
            items,
            next,
            focus: 0,
        })
    }
}

/// Navigation state and active playback handle for a connected session.
struct Browse<K> {
    /// Currently displayed collection, if loaded.
    current: Option<View<K>>,
    /// Previous collections pushed on descending `Open` and popped by `Back`.
    history: Vec<View<K>>,
    /// Typed handle to the most recently opened playable title for progress reporting.
    active: Option<Box<ActiveMedia>>,
    /// Unclaimed direct timeline for restoring the original after an HLS attempt.
    original: Option<Box<Timeline>>,
    /// Only the current stream may retire this server job.
    job: Option<String>,
    /// Report sequence for `active`, replaced on every open and dropped on stop.
    timeline: Option<Timeline>,
}

impl<K> Browse<K> {
    /// Empty browsing state for a freshly connected session.
    const fn new() -> Self {
        Self {
            current: None,
            history: Vec::new(),
            active: None,
            original: None,
            job: None,
            timeline: None,
        }
    }
}

/// Active Quick Connect challenge awaiting user approval.
struct Pending<B: Backend> {
    /// Configured base server URL preserved for grant storage.
    server: String,
    /// Worker-owned challenge carrying the secret.
    challenge: B::Challenge,
    /// Monotonic initiation timestamp for the ten-minute deadline.
    started: B::Instant,
}

/// Authenticated client whose issued grant failed durable storage and awaits retry.
struct Unsaved<C> {
    /// Authenticated client retained until the grant is persisted.
    client: C,
    /// Issued Jellyfin grant awaiting `ProfileStore::save_grant`.
    grant: Grant,
}

/// Connected Jellyfin client split from browse state for disjoint borrows.
struct Connected<C: ClientApi> {
    /// Authenticated client for metadata and playback reads.
    client: C,
    /// Current collection, navigation history and active media handle.
    browse: Browse<C::Cursor>,
}

#[cfg(any(target_os = "android", test))]
impl Connected<SourceClient> {
    /// Prefer video stills or tagged album art. Retain the server's path prefix.
    /// spec: docs/specs/tv-library.spec.md#queue
    fn queue_artwork(
        &self,
        key: &str,
        kind: yaai_services::queue::MediaKind,
    ) -> Option<serde_json::Value> {
        let id = key.parse::<ItemId>().ok()?;
        let origin = self.client.server_root();
        let thumb = format!("{origin}Items/{}/Images/Primary", id.as_ref());
        let known = self
            .browse
            .current
            .iter()
            .chain(self.browse.history.iter().rev())
            .flat_map(|view| &view.items)
            .find(|item| item.id == id && is_playable(item.kind))
            .and_then(|item| item.artwork.as_deref().or(item.backdrop.as_deref()));
        if kind == yaai_services::queue::MediaKind::Video {
            let still = format!("{origin}Items/{}/Images/Backdrop/0", id.as_ref());
            return Some(super::artwork_plan(
                &serde_json::Value::Null,
                origin,
                (AUTH_HEADER, self.client.authorization()),
                Some(&still),
                known.or(Some(&thumb)),
                None,
            ));
        }
        Some(super::artwork_plan(
            &serde_json::Value::Null,
            origin,
            (AUTH_HEADER, self.client.authorization()),
            known.or(Some(&thumb)),
            Some(&thumb),
            None,
        ))
    }
}

impl<C: ClientApi> Connected<C> {
    /// Wrap a newly authenticated or restored client with empty browse state.
    const fn new(client: C) -> Self {
        Self {
            client,
            browse: Browse::new(),
        }
    }
}

/// Exclusive lifecycle states for one profile's Jellyfin session.
/// spec: docs/specs/tv-library.spec.md#sessions
enum State<B: Backend> {
    /// No active session, pairing challenge or pending save.
    Disconnected,
    /// Explicit Quick Connect challenge in flight.
    Pairing(Pending<B>),
    /// Issued grant retained on the worker after a storage failure.
    Unsaved(Unsaved<B::Client>),
    /// Authenticated session ready for browsing and playback.
    Connected(Connected<B::Client>),
}

/// Internal session state machine parameterized over the backend seam.
struct Core<B: Backend> {
    /// Profile that exclusively owns this session and its durable grant.
    owner: ProfileId,
    /// Stable profile-scoped device identity sent to Jellyfin.
    device: String,
    /// Current lifecycle state.
    state: State<B>,
    /// Production or test backend implementation.
    backend: B,
}

impl<B: Backend> fmt::Debug for Core<B> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Jellyfin").finish_non_exhaustive()
    }
}

impl<B: Backend> Core<B> {
    /// Construct a disconnected session bound to one profile and device identifier.
    const fn new(owner: ProfileId, device: String, backend: B) -> Self {
        Self {
            owner,
            device,
            state: State::Disconnected,
            backend,
        }
    }

    /// spec: docs/specs/tv-library.spec.md#browse
    #[cfg(any(test, target_os = "android"))]
    fn heading(&self) -> Option<&str> {
        let State::Connected(connected) = &self.state else {
            return None;
        };
        connected.browse.current.as_ref()?.heading.as_deref()
    }

    /// Typed handle to the active playable title when connected and playing.
    fn active_media(&self) -> Option<&ActiveMedia> {
        match &self.state {
            State::Connected(connected) => connected.browse.active.as_deref(),
            State::Disconnected | State::Pairing(_) | State::Unsaved(_) => None,
        }
    }

    /// Dispatch one explicit worker request against this profile's store and backend.
    /// spec: docs/specs/tv-library.spec.md#sessions
    /// spec: docs/specs/tv-library.spec.md#browse
    fn request(&mut self, store: &mut ProfileStore, request: &Request<'_>) -> Reply {
        match *request {
            Request::Restore => self.restore(store),
            Request::Pair(origin) => self.pair(origin),
            Request::Poll(current) => self.poll(store, current),
            Request::Cancel => self.cancel(),
            Request::RetrySave => self.retry_save(store),
            Request::Forget => self.forget(store),
            Request::Server(_) => self.unsupported_server_choice(),
            Request::Root => self.load_root(store),
            Request::Collection(collection) => self.load_shelf(store, collection, None),
            Request::CatalogHome(flag) => self.load_shelf(store, Shelf::Mixed, Some(flag)),
            Request::Search(term) => self.load_search(store, term),
            Request::Open(index) => self.open(store, index),
            Request::More => self.more(store),
            Request::Back => self.back(),
        }
    }

    /// Restore only this profile's Jellyfin grant, or offer connection when absent.
    /// spec: docs/specs/tv-library.spec.md#sessions
    /// spec: docs/specs/profile-store.spec.md#provider-grants
    fn restore(&mut self, store: &mut ProfileStore) -> Reply {
        if matches!(self.state, State::Unsaved(_)) {
            return Reply::Storage;
        }
        let grant = match store.load_grant(self.owner, Provider::Jellyfin) {
            Ok(Some(grant)) => grant,
            Ok(None) => {
                self.state = State::Disconnected;
                return Reply::Connect;
            }
            Err(_) => return Reply::Storage,
        };
        let Grant::Jellyfin {
            server,
            user_id,
            session_token,
        } = grant
        else {
            return Reply::Failed;
        };
        let Ok(client) = self
            .backend
            .restore(&server, &self.device, &user_id.0, &session_token.0)
        else {
            return Reply::Failed;
        };
        self.state = State::Connected(Connected::new(client));
        self.load_root(store)
    }

    /// Initiate Quick Connect on an explicitly supplied server origin.
    /// spec: docs/specs/tv-library.spec.md#sessions
    /// spec: docs/specs/jellyfin-source.spec.md#quick-connect
    fn pair(&mut self, origin: &str) -> Reply {
        if matches!(self.state, State::Unsaved(_)) {
            return Reply::Storage;
        }
        if !valid_origin(origin) {
            return Reply::Failed;
        }
        let Ok(challenge) = self.backend.initiate(origin, &self.device) else {
            return Reply::Failed;
        };
        let code = B::code(&challenge).to_owned();
        let started = self.backend.now();
        self.state = State::Pairing(Pending {
            server: origin.to_owned(),
            challenge,
            started,
        });
        Reply::Code(code)
    }

    /// Poll an active Quick Connect challenge with elapsed monotonic time.
    /// spec: docs/specs/tv-library.spec.md#sessions
    /// spec: docs/specs/jellyfin-source.spec.md#quick-connect
    fn poll(&mut self, store: &mut ProfileStore, current: &dyn Fn() -> bool) -> Reply {
        let pending = match &self.state {
            State::Pairing(pending) => pending,
            State::Disconnected => return Reply::Connect,
            State::Unsaved(_) => return Reply::Storage,
            State::Connected(_) => return Reply::Failed,
        };
        let elapsed = self.backend.elapsed(pending.started);
        if elapsed >= QUICK_CONNECT_LIFETIME {
            self.state = State::Disconnected;
            return Reply::Expired;
        }
        match self.backend.poll(&pending.challenge, elapsed) {
            Ok(Some(_)) if !current() => self.cancel(),
            Ok(None) => Reply::Pending,
            Ok(Some(client)) => {
                let server = match std::mem::replace(&mut self.state, State::Disconnected) {
                    State::Pairing(pending) => pending.server,
                    State::Disconnected | State::Unsaved(_) | State::Connected(_) => {
                        return Reply::Failed;
                    }
                };
                self.persist_and_enter(store, server, client)
            }
            Err(SourceError::Expired) => {
                self.state = State::Disconnected;
                Reply::Expired
            }
            Err(SourceError::Unauthorized) => {
                self.state = State::Disconnected;
                Reply::Connect
            }
            Err(
                SourceError::InvalidInput
                | SourceError::Http(_)
                | SourceError::Transport
                | SourceError::InvalidResponse
                | SourceError::Unavailable,
            ) => Reply::Failed,
        }
    }

    /// Persist an approved grant before entering the library, retaining it on storage failure.
    /// spec: docs/specs/tv-library.spec.md#sessions
    /// spec: docs/specs/profile-store.spec.md#provider-grants
    fn persist_and_enter(
        &mut self,
        store: &mut ProfileStore,
        server: String,
        client: B::Client,
    ) -> Reply {
        let grant = Grant::Jellyfin {
            server,
            user_id: UserId(client.user_id().to_owned()),
            session_token: Secret(client.token().to_owned()),
        };
        if store.save_grant(self.owner, &grant).is_ok() {
            self.state = State::Connected(Connected::new(client));
            self.load_root(store)
        } else {
            self.state = State::Unsaved(Unsaved { client, grant });
            Reply::Storage
        }
    }

    /// Retry persisting a grant retained after a prior storage failure.
    /// spec: docs/specs/tv-library.spec.md#sessions
    fn retry_save(&mut self, store: &mut ProfileStore) -> Reply {
        let State::Unsaved(unsaved) = &self.state else {
            return match &self.state {
                State::Disconnected => Reply::Connect,
                State::Pairing(_) | State::Connected(_) | State::Unsaved(_) => Reply::Failed,
            };
        };
        if store.save_grant(self.owner, &unsaved.grant).is_err() {
            return Reply::Storage;
        }
        if let State::Unsaved(unsaved) = std::mem::replace(&mut self.state, State::Disconnected) {
            self.state = State::Connected(Connected::new(unsaved.client));
            return self.load_root(store);
        }
        Reply::Failed
    }

    /// Drop any pending pairing challenge or unsaved sign-in without disturbing a live session.
    /// spec: docs/specs/tv-library.spec.md#sessions
    fn cancel(&mut self) -> Reply {
        match &self.state {
            State::Disconnected => Reply::Connect,
            State::Pairing(_) | State::Unsaved(_) => {
                self.state = State::Disconnected;
                Reply::Connect
            }
            State::Connected(_) => Reply::Failed,
        }
    }

    /// Remove only this profile's Jellyfin grant and clear all in-memory session state.
    /// spec: docs/specs/tv-library.spec.md#sessions
    /// spec: docs/specs/profile-store.spec.md#provider-grants
    fn forget(&mut self, store: &mut ProfileStore) -> Reply {
        match store.remove_grant(self.owner, Provider::Jellyfin) {
            Ok(()) => {
                self.state = State::Disconnected;
                Reply::Connect
            }
            Err(_) => Reply::Storage,
        }
    }

    /// Reject server-list selection because Jellyfin configures its server explicitly.
    /// spec: docs/specs/tv-library.spec.md#sessions
    const fn unsupported_server_choice(&self) -> Reply {
        match &self.state {
            State::Disconnected => Reply::Connect,
            State::Unsaved(_) => Reply::Storage,
            State::Pairing(_) | State::Connected(_) => Reply::Failed,
        }
    }

    /// Load the user's top-level libraries and reset navigation history on success.
    /// spec: docs/specs/tv-library.spec.md#browse
    fn load_root(&mut self, store: &mut ProfileStore) -> Reply {
        let error = match &mut self.state {
            State::Disconnected => return Reply::Connect,
            State::Unsaved(_) => return Reply::Storage,
            State::Pairing(_) => return Reply::Failed,
            State::Connected(Connected { client, browse }) => match client.libraries() {
                Ok(items) => {
                    let reply = Reply::Page(rows(&items), false, 0);
                    browse.history.clear();
                    browse.current = Some(View {
                        heading: None,
                        query: Query::Root,
                        items,
                        next: None,
                        focus: 0,
                    });
                    return reply;
                }
                Err(error) => error,
            },
        };
        self.handle_error(store, error)
    }

    /// Load the requested collection and reset navigation history on success.
    /// spec: docs/specs/tv-library.spec.md#browse
    fn load_shelf(
        &mut self,
        store: &mut ProfileStore,
        collection: Shelf,
        cancelled: Option<&std::sync::atomic::AtomicBool>,
    ) -> Reply {
        let error = match &mut self.state {
            State::Disconnected => return Reply::Connect,
            State::Unsaved(_) => return Reply::Storage,
            State::Pairing(_) => return Reply::Failed,
            State::Connected(Connected { client, browse }) => {
                match View::discover(client, collection, cancelled) {
                    Ok(view) => {
                        let reply = view.reply();
                        browse.history.clear();
                        browse.current = Some(view);
                        return reply;
                    }
                    Err(error) => error,
                }
            }
        };
        self.handle_error(store, error)
    }

    /// Search recursively across libraries for a nonblank term, retaining the prior view on error.
    /// spec: docs/specs/tv-library.spec.md#browse
    fn load_search(&mut self, store: &mut ProfileStore, term: &str) -> Reply {
        let trimmed = term.trim();
        let error = match &mut self.state {
            State::Disconnected => return Reply::Connect,
            State::Unsaved(_) => return Reply::Storage,
            State::Pairing(_) => return Reply::Failed,
            State::Connected(Connected { client, browse }) => {
                if trimmed.is_empty() {
                    return Reply::Failed;
                }
                match client.search(trimmed, None) {
                    Ok(batch) => {
                        let has_more = batch.next.is_some();
                        let reply = Reply::Page(rows(&batch.items), has_more, 0);
                        browse.history.clear();
                        browse.current = Some(View {
                            heading: None,
                            query: Query::Search(trimmed.to_owned()),
                            items: batch.items,
                            next: batch.next,
                            focus: 0,
                        });
                        return reply;
                    }
                    Err(error) => error,
                }
            }
        };
        self.handle_error(store, error)
    }

    /// Descend into a container row or prepare a direct stream for a playable row.
    /// spec: docs/specs/tv-library.spec.md#browse
    /// spec: docs/specs/jellyfin-source.spec.md#direct-playback
    fn open(&mut self, store: &mut ProfileStore, index: usize) -> Reply {
        let error = match &mut self.state {
            State::Disconnected => return Reply::Connect,
            State::Unsaved(_) => return Reply::Storage,
            State::Pairing(_) => return Reply::Failed,
            State::Connected(Connected { client, browse }) => {
                let Some(view) = browse.current.as_mut() else {
                    return Reply::Failed;
                };
                let Some(item) = view.items.get(index) else {
                    return Reply::Failed;
                };
                if let Some(folder) = view.folder(index) {
                    let child = View {
                        heading: Some(super::folder_heading(&folder.title, None)),
                        query: Query::Collection(Shelf::Recent),
                        items: folder.episodes.clone(),
                        next: None,
                        focus: super::mixed::episode_focus(folder.episodes.iter().map(|item| {
                            (
                                item.position.is_some_and(|p| {
                                    !p.is_zero() && item.duration.is_none_or(|d| p < d)
                                }),
                                item.watched,
                            )
                        })),
                    };
                    let reply = child.reply();
                    view.focus = index;
                    if let Some(previous) = browse.current.replace(child) {
                        browse.history.push(previous);
                    }
                    return reply;
                }
                match item.kind {
                    Kind::Folder
                    | Kind::Series
                    | Kind::Season
                    | Kind::MusicAlbum
                    | Kind::MusicArtist => match client.children(&item.id, None) {
                        Ok(batch) => {
                            let parent = item.id.clone();
                            let has_more = batch.next.is_some();
                            let reply = Reply::Page(rows(&batch.items), has_more, 0);
                            view.focus = index;
                            let context = match item.kind {
                                Kind::Season => item.series.as_deref().or(view.heading.as_deref()),
                                Kind::MusicAlbum => item
                                    .artists
                                    .first()
                                    .map(String::as_str)
                                    .or(view.heading.as_deref()),
                                Kind::Folder
                                | Kind::Series
                                | Kind::MusicArtist
                                | Kind::Movie
                                | Kind::Episode
                                | Kind::Video
                                | Kind::Audio
                                | Kind::Other => None,
                            };
                            let next_view = View {
                                heading: Some(super::folder_heading(&item.title, context)),
                                query: Query::Children(parent),
                                items: batch.items,
                                next: batch.next,
                                focus: 0,
                            };
                            if let Some(previous) = browse.current.replace(next_view) {
                                browse.history.push(previous);
                            }
                            return reply;
                        }
                        Err(error) => error,
                    },
                    Kind::Movie | Kind::Episode | Kind::Video | Kind::Audio => {
                        match prepare(client, item) {
                            Ok((stream, active, timeline)) => {
                                browse.active = Some(Box::new(active));
                                browse.original = Some(Box::new(timeline.clone()));
                                browse.timeline = Some(timeline);
                                view.focus = index;
                                return Reply::Play(Box::new(stream));
                            }
                            Err(error) => error,
                        }
                    }
                    Kind::Other => return Reply::Failed,
                }
            }
        };
        self.handle_error(store, error)
    }

    /// Append the next page of the current collection and return all loaded rows.
    /// spec: docs/specs/tv-library.spec.md#browse
    fn more(&mut self, store: &mut ProfileStore) -> Reply {
        let error = match &mut self.state {
            State::Disconnected => return Reply::Connect,
            State::Unsaved(_) => return Reply::Storage,
            State::Pairing(_) => return Reply::Failed,
            State::Connected(Connected { client, browse }) => {
                let Some(view) = browse.current.as_mut() else {
                    return Reply::Failed;
                };
                let Some(cursor) = view.next else {
                    return view.reply();
                };
                let fetched = match &view.query {
                    Query::Root | Query::Mixed(_) => return view.reply(),
                    #[cfg(any(target_os = "android", test))]
                    Query::Collections => client.collections(Some(cursor)),
                    Query::Collection(collection) => client.collection(*collection, Some(cursor)),
                    Query::Search(term) => client.search(term, Some(cursor)),
                    Query::Children(parent) => client.children(parent, Some(cursor)),
                };
                match fetched {
                    Ok(batch) => {
                        let old_len = view.items.len();
                        view.items.extend(batch.items);
                        view.next = batch.next;
                        view.focus = if view.items.is_empty() {
                            0
                        } else {
                            old_len.min(view.items.len().saturating_sub(1))
                        };
                        return Reply::Page(rows(&view.items), view.next.is_some(), view.focus);
                    }
                    Err(error) => error,
                }
            }
        };
        self.handle_error(store, error)
    }

    /// Restore the previous collection and its selected row, or exit at the top level.
    /// spec: docs/specs/tv-library.spec.md#browse
    fn back(&mut self) -> Reply {
        let State::Connected(Connected { browse, .. }) = &mut self.state else {
            return Reply::Exit;
        };
        let Some(previous) = browse.history.pop() else {
            return Reply::Exit;
        };
        let reply = previous.reply();
        browse.current = Some(previous);
        reply
    }

    /// Report observed playback for the active title only. A stop drops the
    /// active title even when the server misses the final write.
    /// spec: docs/specs/tv-library.spec.md#timeline
    /// spec: docs/specs/jellyfin-source.spec.md#playback-reports
    fn report(
        &mut self,
        state: PlaybackState,
        position_ms: u64,
        duration_ms: u64,
        session: &str,
    ) -> bool {
        let State::Connected(Connected { client, browse }) = &mut self.state else {
            return false;
        };
        let Some(timeline) = browse.timeline.as_mut() else {
            return false;
        };
        let sent = client
            .report(
                timeline,
                state,
                Duration::from_millis(position_ms),
                Duration::from_millis(duration_ms),
                browse.job.as_deref().unwrap_or(session),
            )
            .is_ok();
        if timeline.ended() {
            browse.original = None;
            browse.timeline = None;
            browse.active = None;
        }
        sent
    }

    /// Revoke the stored grant only on definitive denial; retain state on transient errors.
    /// spec: docs/specs/profile-store.spec.md#provider-grants
    /// spec: docs/specs/tv-library.spec.md#browse
    fn handle_error(&mut self, store: &mut ProfileStore, error: SourceError) -> Reply {
        match error {
            SourceError::Unauthorized => {
                self.state = State::Disconnected;
                match store.remove_grant(self.owner, Provider::Jellyfin) {
                    Ok(()) => Reply::Connect,
                    Err(_) => Reply::Storage,
                }
            }
            SourceError::InvalidInput
            | SourceError::Expired
            | SourceError::Http(_)
            | SourceError::Transport
            | SourceError::InvalidResponse
            | SourceError::Unavailable => Reply::Failed,
        }
    }
}

/// Prepare both clock reporting and presentation from the same verified title.
/// spec: docs/specs/tv-library.spec.md#queue
fn prepare(
    client: &impl ClientApi,
    item: &Item,
) -> Result<(Stream, ActiveMedia, Timeline), SourceError> {
    use super::versions::{Version, detail};
    let mut plans = client.playback(item)?.into_iter();
    let (height, direct) = plans.next().ok_or(SourceError::Unavailable)?;
    let describe = |height, direct: &Direct| {
        detail(
            height,
            direct.video_codec.as_deref(),
            direct.dynamic_range.as_deref(),
            direct.audio.iter().filter_map(|a| a.language.as_deref()),
        )
    };
    let label = describe(height, &direct);
    let (mut stream, active, timeline) = prepare_file(client, item, direct);
    if item.kind == Kind::Movie
        && item.tmdb_collection.is_none()
        && let Some(group) = client.movie_collection(&item.id)
    {
        stream.playback_group = format!("collection:{}", group.as_ref());
    }
    if plans.len() == 0 || item.kind == Kind::Audio {
        return Ok((stream, active, timeline));
    }
    stream.versions.push(Version::from_stream(
        &stream,
        height,
        label,
        Some(Box::new((active.clone(), timeline.clone()))),
    ));
    for (height, plan) in plans {
        let label = describe(height, &plan);
        let (other, media, clock) = prepare_file(client, item, plan);
        stream.versions.push(Version::from_stream(
            &other,
            height,
            label,
            Some(Box::new((media, clock))),
        ));
    }
    Ok((stream, active, timeline))
}

/// Build one file and its source-bound clock together.
/// spec: docs/specs/tv-library.spec.md#direct-versions
fn prepare_file(
    client: &impl ClientApi,
    item: &Item,
    direct: Direct,
) -> (Stream, ActiveMedia, Timeline) {
    let music = item.kind == Kind::Audio;
    let timeline = Timeline::new(item.id.clone(), direct.source);
    let stream = Stream {
        playback_group: match (&item.series_id, item.tmdb_collection) {
            (Some(id), _) => format!("show:{}", id.as_ref()),
            (_, Some(id)) => format!("tmdb-collection:{id}"),
            _ => format!("item:{}", item.id.as_ref()),
        },
        versions: Vec::new(),
        title: item.title.clone(),
        release_year: item.year,
        #[cfg(any(target_os = "android", test))]
        logo: item.logo.as_ref().map(|image| {
            Box::new(super::TitleLogo {
                origin: client.server_root().to_owned(),
                image: image.clone(),
            })
        }),
        url: direct.url,
        header: AUTH_HEADER,
        value: client.authorization().to_owned(),
        position: resume_ms(item.position),
        artist: music.then(|| item.artists.join(", ")),
        album: item.album.clone(),
        cover: item.artwork.clone(),
        expects_audio: !direct.audio.is_empty(),
        files: direct
            .external
            .into_iter()
            .map(|(track, url)| super::TextFile {
                forced: track.forced,
                hearing_impaired: track.hearing_impaired,
                format: if url.ends_with("/Stream.ass") {
                    "ass"
                } else {
                    "vtt"
                },
                url,
                name: track.title,
                language: track.language,
            })
            .collect(),
        music,
    };
    let active = ActiveMedia {
        id: item.id.clone(),
        music,
        audio: direct.audio.into_boxed_slice(),
        subtitles: direct.subtitles.into_boxed_slice(),
        duration: item.duration,
    };
    (stream, active, timeline)
}

/// Worker-owned Jellyfin session for one profile.
/// spec: docs/specs/tv-library.spec.md
pub struct Jellyfin {
    /// Verified user views belonging to this viewer.
    #[cfg(any(target_os = "android", test))]
    roots: Vec<(String, Target)>,
    /// Profile-bound session state machine using the live Jellyfin adapter.
    core: Core<Live>,
}

impl fmt::Debug for Jellyfin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Jellyfin").finish_non_exhaustive()
    }
}

impl Jellyfin {
    /// spec: docs/specs/tv-library.spec.md#browse
    #[cfg(target_os = "android")]
    pub(super) fn heading(&self) -> Option<&str> {
        self.core.heading()
    }

    /// Rebind reporting and external text to the selected file together.
    /// spec: docs/specs/tv-library.spec.md#direct-versions
    #[cfg(any(target_os = "android", test))]
    pub(super) fn select_version(
        &mut self,
        active: &ActiveMedia,
        clock: &Timeline,
        session: &str,
        position: Option<u64>,
    ) -> Option<()> {
        let State::Connected(Connected { client, browse }) = &mut self.core.state else {
            return None;
        };
        if active.music || browse.active.as_ref()?.id != active.id || browse.job.is_some() {
            return None;
        }
        if let Some(time) = position {
            // A missed final report cannot prevent retiring the previous source.
            let _ = client.report(
                browse.timeline.as_mut()?,
                PlaybackState::Stopped,
                Duration::from_millis(time),
                active.duration.unwrap_or_default(),
                session,
            );
        }
        browse.active = Some(Box::new(active.clone()));
        browse.original = Some(Box::new(clock.clone()));
        browse.timeline = Some(clock.clone());
        Some(())
    }

    /// Replace the stream only after a complete plan has been validated.
    /// spec: docs/specs/tv-library.spec.md#jellyfin-video-compatibility
    #[cfg(any(target_os = "android", test))]
    pub(super) fn delivery(
        &mut self,
        mode: &str,
        job: &str,
        session: &str,
        position: Option<u64>,
        audio: Option<(usize, usize)>,
    ) -> Option<serde_json::Value> {
        use yaai_jellyfin_source::alternative::Delivery;
        let State::Connected(Connected { client, browse }) = &mut self.core.state else {
            return None;
        };
        let active = browse.active.as_ref()?;
        if active.music
            || browse
                .job
                .as_deref()
                .is_some_and(|id| id.eq_ignore_ascii_case(job))
        {
            return None;
        }
        let mut timeline = browse.original.as_deref()?.clone();
        let audio = audio
            .filter(|(_, count)| *count == active.audio.len())
            .and_then(|(index, _)| active.audio.get(index))
            .map(|track| track.index);
        let output = if mode == "direct" {
            None
        } else {
            let selection = match mode {
                "remux" => Delivery::Remux,
                "audio" => Delivery::ConvertAudio,
                "video" => Delivery::ConvertVideo,
                _ => return None,
            };
            Some(
                client
                    .alternative(&mut timeline, job, selection, audio)
                    .ok()?,
            )
        };
        let captions: Vec<_> = active.subtitles.iter().filter(|_| output.is_some()).filter_map(|track| {
            let url = client.subtitle_address(&timeline, track).ok()?;
            let language = track.language.as_deref().unwrap_or("und");
            Some(serde_json::json!({"url":url, "language":language, "name":track.title.as_deref().unwrap_or(language), "automatic":false}))
        }).collect();
        if let Some(time) = position {
            let _ = client.report(
                browse.timeline.as_mut()?,
                PlaybackState::Stopped,
                Duration::from_millis(time),
                active.duration.unwrap_or_default(),
                browse.job.as_deref().unwrap_or(session),
            );
        }
        if let Some(previous) = browse.job.take() {
            let _ = client.stop_encoding(&previous);
        }
        browse.job = output.as_ref().map(|_| job.to_owned());
        browse.timeline = Some(timeline);
        Some(serde_json::json!({"kind":"delivery","video":output,"captions":captions}))
    }

    /// Stop an HLS job even if the decoder never presented a frame.
    /// spec: docs/specs/tv-library.spec.md#jellyfin-video-compatibility
    pub(super) fn cancel_job(&mut self) {
        if let State::Connected(Connected { client, browse }) = &mut self.core.state {
            if let Some(job) = browse.job.take() {
                let _ = client.stop_encoding(&job);
            }
            browse.original = None;
            browse.timeline = None;
            browse.active = None;
        }
    }

    /// Primary image from a validated server row. Never accept a host from the view.
    /// spec: docs/specs/tv-library.spec.md#browse
    #[cfg(target_os = "android")]
    pub(super) fn artwork(&self, index: usize, primary: bool) -> Option<serde_json::Value> {
        let State::Connected(connection) = &self.core.state else {
            return None;
        };
        let view = connection.browse.current.as_ref()?;
        let item = view.items.get(index)?;
        if view.folder(index).is_some() {
            let origin = connection.client.server_root();
            let images = item.series_id.as_ref().map(|id| {
                let base = format!(
                    "{}/Items/{}/Images",
                    origin.trim_end_matches('/'),
                    id.as_ref()
                );
                (format!("{base}/Backdrop/0"), format!("{base}/Primary"))
            });
            return Some(super::mixed::show_artwork(
                origin,
                (AUTH_HEADER, connection.client.authorization()),
                images,
            ));
        }
        let details = super::description(
            item.overview.as_deref(),
            item.duration,
            item.position,
            is_playable(item.kind),
        );
        Some(super::artwork_plan(
            &details,
            connection.client.server_root(),
            (AUTH_HEADER, connection.client.authorization()),
            if primary {
                item.artwork.as_deref().or(item.backdrop.as_deref())
            } else {
                item.backdrop.as_deref().or(item.artwork.as_deref())
            },
            if primary {
                item.backdrop.as_deref()
            } else {
                item.artwork.as_deref()
            },
            item.logo.as_deref(),
        ))
    }

    /// Retain only playable keys in the queue.
    /// spec: docs/specs/tv-library.spec.md#queue
    #[must_use]
    pub fn queue_item(&self, index: usize) -> Option<(String, String, bool)> {
        let State::Connected(connection) = &self.core.state else {
            return None;
        };
        let view = connection.browse.current.as_ref()?;
        if view.folder(index).is_some() {
            return None;
        }
        let item = view.items.get(index)?;
        is_playable(item.kind).then(|| {
            (
                item.id.as_ref().to_owned(),
                item.title.clone(),
                item.kind == Kind::Audio,
            )
        })
    }

    /// spec: docs/specs/tv-library.spec.md#unified-library
    #[cfg(target_os = "android")]
    pub(super) fn set_watched(&self, index: usize, watched: bool) -> Option<()> {
        let State::Connected(connection) = &self.core.state else {
            return None;
        };
        let view = connection.browse.current.as_ref()?;
        if view.folder(index).is_some() {
            return None;
        }
        connection
            .client
            .set_watched(view.items.get(index)?, watched)
            .ok()
    }

    /// Exact playing title for matching a direct start to a saved occurrence.
    /// spec: docs/specs/tv-library.spec.md#queue
    #[cfg(target_os = "android")]
    pub(super) fn playing_key(&self) -> Option<&str> {
        let State::Connected(browser) = &self.core.state else {
            return None;
        };
        Some(browser.browse.active.as_ref()?.id().as_ref())
    }

    /// spec: docs/specs/tv-library.spec.md#queue
    #[cfg(target_os = "android")]
    pub(super) fn neighbors(&self) -> Option<super::siblings::Neighbors> {
        let State::Connected(browser) = &self.core.state else {
            return None;
        };
        let key = browser.browse.active.as_ref()?.id();
        let item = browser.client.queued(key).ok()?;
        let items = browser
            .client
            .playback_order(&item)
            .ok()?
            .into_iter()
            .map(|row| super::siblings::Sibling {
                key: row.id.as_ref().to_owned(),
                title: row.title,
                kind: yaai_services::queue::MediaKind::Video,
            })
            .collect();
        super::siblings::Neighbors::new(items, key.as_ref())
    }

    /// Read siblings from the active account without replacing its navigation stack.
    /// spec: docs/specs/tv-library.spec.md#queue
    #[cfg(target_os = "android")]
    pub(super) fn siblings(&self) -> Option<Vec<super::siblings::Sibling>> {
        use yaai_services::queue::MediaKind;
        let State::Connected(connection) = &self.core.state else {
            return None;
        };
        let key = connection.browse.active.as_ref()?.id();
        let item = connection.client.queued(key).ok()?;
        let Some(parent) = item.playback_parent else {
            return Some(Vec::new());
        };
        let page = connection.client.children(&parent, None).ok()?;
        let rows = page
            .items
            .into_iter()
            .filter(|row| {
                row.kind == item.kind && row.playback_parent.as_ref().is_none_or(|id| id == &parent)
            })
            .map(|row| super::siblings::Sibling {
                key: row.id.as_ref().to_owned(),
                title: row.title,
                kind: if row.kind == Kind::Audio {
                    MediaKind::Music
                } else {
                    MediaKind::Video
                },
            })
            .collect();
        Some(super::siblings::ordered(key.as_ref(), rows))
    }

    /// Resolve a thumbnail without requesting a new session or disturbing playback.
    /// spec: docs/specs/tv-library.spec.md#queue
    #[cfg(target_os = "android")]
    pub(super) fn queue_artwork(
        &self,
        key: &str,
        kind: yaai_services::queue::MediaKind,
    ) -> Option<serde_json::Value> {
        let State::Connected(connection) = &self.core.state else {
            return None;
        };
        connection.queue_artwork(key, kind)
    }

    /// Open a fresh item without moving focus or replacing the current page.
    /// spec: docs/specs/tv-library.spec.md#queue
    pub fn queue_play(&mut self, key: &str) -> Reply {
        self.step(key, None)
    }

    /// spec: docs/specs/tv-library.spec.md#timeline
    pub(super) fn step(&mut self, key: &str, clock: Option<super::FinalClock>) -> Reply {
        let State::Connected(connection) = &mut self.core.state else {
            return Reply::Failed;
        };
        let Ok(id) = key.parse() else {
            return Reply::Failed;
        };
        let Ok(item) = connection.client.queued(&id) else {
            return Reply::Failed;
        };
        if !is_playable(item.kind) {
            return Reply::Failed;
        }
        let Ok((stream, active, timeline)) = prepare(&connection.client, &item) else {
            return Reply::Failed;
        };
        if let (Some(previous), Some(clock)) = (&mut connection.browse.timeline, clock) {
            let _ = connection.client.report(
                previous,
                PlaybackState::Stopped,
                clock.position,
                clock.duration,
                connection.browse.job.as_deref().unwrap_or(&clock.session),
            );
        }
        if let Some(job) = connection.browse.job.take() {
            let _ = connection.client.stop_encoding(&job);
        }
        connection.browse.active = Some(Box::new(active));
        connection.browse.original = Some(Box::new(timeline.clone()));
        connection.browse.timeline = Some(timeline);
        Reply::Play(Box::new(stream))
    }

    /// Read only the current music selection, independently of stream startup.
    /// spec: docs/specs/tv-library.spec.md#lyrics
    #[cfg(target_os = "android")]
    pub(super) fn timed_lyrics(&self) -> Option<yaai_player::lyrics::Lyrics> {
        use yaai_player::lyrics::{Lyrics, TimedLine, TimedWord};
        let State::Connected(connected) = &self.core.state else {
            return None;
        };
        let item = connected
            .browse
            .active
            .as_ref()
            .filter(|media| media.music)?;
        let lines = connected.client.lyrics(item.id()).ok()?;
        Lyrics::from_timed(lines.into_iter().map(|line| {
            TimedLine {
                start: line.start,
                text: line.text,
                words: line
                    .words
                    .into_iter()
                    .map(|word| TimedWord {
                        start: word.start,
                        end: word.end,
                        range: word.range,
                    })
                    .collect(),
            }
        }))
        .ok()
    }

    /// Typed handle to the active playable title for playback progress reporting.
    /// spec: docs/specs/tv-library.spec.md#browse
    #[must_use]
    pub fn active_media(&self) -> Option<&ActiveMedia> {
        self.core.active_media()
    }

    /// Report observed playback of the active title. The caller verifies the
    /// play session it issued; a session differing from the first report is
    /// rejected. Returns whether the server accepted the report.
    /// spec: docs/specs/tv-library.spec.md#timeline
    /// spec: docs/specs/jellyfin-source.spec.md#playback-reports
    pub fn report(
        &mut self,
        state: PlaybackState,
        position_ms: u64,
        duration_ms: u64,
        session: &str,
    ) -> bool {
        let sent = self.core.report(state, position_ms, duration_ms, session);
        if state == PlaybackState::Stopped && self.core.active_media().is_none() {
            self.cancel_job();
        }
        sent
    }
}

/// spec: docs/specs/tv-library.spec.md#unified-library
#[cfg(any(target_os = "android", test))]
impl catalog::Source for Jellyfin {
    fn roots(&self) -> &[(String, Target)] {
        &self.roots
    }

    fn refresh(&mut self, rows: Vec<Row>) {
        let collections = matches!(&self.core.state, State::Connected(connection)
            if connection.client.collections(None).is_ok_and(|page| !page.items.is_empty()));
        self.roots = catalog::roots(rows, collections);
    }

    fn folder(
        &mut self,
        store: &mut ProfileStore,
        target: Target,
        shuffle: Option<&std::sync::atomic::AtomicBool>,
    ) -> Reply {
        let State::Connected(Connected { client, browse }) = &mut self.core.state else {
            return Reply::Connect;
        };
        let (query, result) = match target {
            Target::JellyfinEpisodes(key) => {
                let page = client
                    .series_episodes(&key)
                    .map(|items| yaai_jellyfin_source::catalogue::Page { items, next: None });
                (Query::Children(key), page)
            }
            Target::Children(key) => {
                let page = client.children(&key, None);
                (Query::Children(key), page)
            }
            Target::Collections => (Query::Collections, client.collections(None)),
            Target::PlexEpisodes(_)
            | Target::Section(_)
            | Target::Media(_)
            | Target::Members(_) => return Reply::Failed,
        };
        let result = if let Some(stop) = shuffle {
            let mut initial = Some(result);
            let members = catalog::shuffle_members(
                &query,
                stop,
                |branch, cursor| {
                    let page = if let Some(page) = initial.take() {
                        page?
                    } else {
                        match branch {
                            Query::Children(id) => client.children(id, cursor)?,
                            Query::Collections => client.collections(cursor)?,
                            Query::Mixed(_)
                            | Query::Root
                            | Query::Collection(_)
                            | Query::Search(_) => return Err(SourceError::InvalidInput),
                        }
                    };
                    Ok((page.items, page.next))
                },
                |item| {
                    if item.kind == Kind::Other && !item.collection {
                        return None;
                    }
                    Some((
                        item.id.as_ref().to_owned(),
                        (!is_playable(item.kind)).then(|| Query::Children(item.id.clone())),
                    ))
                },
            );
            match members {
                Ok(Some(items)) => Ok(yaai_jellyfin_source::catalogue::Page { items, next: None }),
                Ok(None) => return Reply::Exit,
                Err(error) => Err(error),
            }
        } else {
            result
        };
        match result {
            Ok(page) => {
                let view = View {
                    heading: None,
                    query,
                    items: page.items,
                    next: page.next,
                    focus: 0,
                };
                let reply = view.reply();
                browse.current = Some(view);
                browse.history.clear();
                reply
            }
            Err(error) => self.core.handle_error(store, error),
        }
    }
}

impl Session for Jellyfin {
    fn library_key(&self, index: usize) -> Option<&str> {
        let State::Connected(connected) = &self.core.state else {
            return None;
        };
        let view = connected.browse.current.as_ref()?;
        let item = view.items.get(index)?;
        (matches!(view.query, Query::Root) && item.kind == Kind::Folder).then_some(item.id.as_ref())
    }

    fn connected(&self) -> bool {
        matches!(self.core.state, State::Connected(_))
    }
    /// Execute a bounded action for the profile assigned at construction.
    /// spec: docs/specs/tv-library.spec.md
    fn request(&mut self, store: &mut ProfileStore, request: Request<'_>) -> Reply {
        #[cfg(any(target_os = "android", test))]
        if matches!(
            request,
            Request::Forget | Request::Restore | Request::Pair(_)
        ) {
            self.roots.clear();
        }
        if matches!(
            request,
            Request::Forget | Request::Restore | Request::Pair(_) | Request::Open(_)
        ) && matches!(&self.core.state, State::Connected(connection) if connection.browse.job.is_some())
        {
            self.cancel_job();
        }
        self.core.request(store, &request)
    }

    /// Create a disconnected Jellyfin session bound to one profile and stable device identity.
    /// spec: docs/specs/tv-library.spec.md#sessions
    fn new(owner: ProfileId, device: String) -> Self {
        Self {
            #[cfg(any(target_os = "android", test))]
            roots: Vec::new(),
            core: Core::new(owner, device, Live),
        }
    }
}

/// Reject empty, padded or control-bearing server origins before URL normalisation.
/// spec: docs/specs/jellyfin-source.spec.md#session
/// spec: docs/specs/profile-store.spec.md#provider-grants
fn valid_origin(origin: &str) -> bool {
    !origin.is_empty() && origin.trim() == origin && !origin.contains(char::is_control)
}

/// Convert provider items to presentation rows without exposing network endpoints or handles.
/// spec: docs/specs/tv-library.spec.md#browse
fn rows(items: &[Item]) -> Vec<Row> {
    items.iter().map(row).collect()
}

/// Keep item-level release evidence separate from server-local playback keys.
/// spec: docs/specs/tv-library.spec.md#search
fn candidate(item: &Item) -> Option<yaai_services::identity::Candidate> {
    use yaai_services::{
        identity::{Candidate, ExternalIds, ImdbId, Kind as Scope, TmdbId, TvdbId},
        queue::SourceId,
    };
    let kind = match item.kind {
        Kind::Movie => Scope::Movie,
        Kind::Series => Scope::Series,
        Kind::Episode => super::search::episode(item.parent_index, item.index, item.index_end),
        Kind::Folder
        | Kind::Season
        | Kind::MusicAlbum
        | Kind::MusicArtist
        | Kind::Video
        | Kind::Audio
        | Kind::Other => return None,
    };
    Some(Candidate {
        source: SourceId(2),
        title: yaai_repositories::TitleId::new(item.id.as_ref()).ok()?,
        kind,
        ids: ExternalIds {
            imdb: item.imdb.clone().map(ImdbId),
            tmdb: item.tmdb.clone().map(TmdbId),
            tvdb: item.tvdb.clone().map(TvdbId),
        },
        year: item.year,
        edition: item.edition.clone(),
        version: item.version.clone(),
    })
}

/// Project one Jellyfin catalogue item into a renderable TV row.
/// spec: docs/specs/tv-library.spec.md#browse
fn row(item: &Item) -> Row {
    Row {
        #[cfg(any(target_os = "android", test))]
        info: Info {
            collection: item.collection,
            target: (!is_playable(item.kind)).then(|| Target::Children(item.id.clone())),
            series: if item.kind == Kind::Series {
                Some((item.title.clone(), Target::Children(item.id.clone())))
            } else if item.kind == Kind::Episode {
                item.series
                    .clone()
                    .zip(item.series_id.clone().map(Target::Children))
            } else {
                None
            },
            watchable: matches!(item.kind, Kind::Movie | Kind::Episode | Kind::Season),
            episode: item.parent_index.zip(item.index),
            watched: item.watched,
            season: item.index.filter(|_| item.kind == Kind::Season),
            preference: catalog::preference(item.position, item.duration, item.height),
            summary: catalog::synopsis(item.overview.as_deref()),
        },
        shelf: None,
        section: None,
        candidate: candidate(item),
        title: item.title.clone(),
        detail: detail(item),
        playable: is_playable(item.kind),
        kind: match item.kind {
            Kind::Movie | Kind::Series | Kind::Season => super::MediaKind::Title,
            Kind::MusicAlbum | Kind::MusicArtist => super::MediaKind::Music,
            Kind::Audio => super::MediaKind::Track,
            Kind::Video | Kind::Episode | Kind::Folder | Kind::Other => super::MediaKind::Other,
        },
    }
}

/// Identify items whose activation prepares direct media playback.
const fn is_playable(kind: Kind) -> bool {
    match kind {
        Kind::Movie | Kind::Episode | Kind::Video | Kind::Audio => true,
        Kind::Folder
        | Kind::Series
        | Kind::Season
        | Kind::MusicAlbum
        | Kind::MusicArtist
        | Kind::Other => false,
    }
}

/// Format concise secondary context such as artist, show, episode code, album or year.
fn detail(item: &Item) -> String {
    let mut parts = Vec::new();
    if !item.artists.is_empty() {
        parts.push(item.artists.join(", "));
    } else if let Some(series) = &item.series {
        parts.push(series.clone());
    }
    match item.kind {
        Kind::Episode => {
            if let Some(label) = super::episode_label(item.parent_index, item.index, item.index_end)
            {
                parts.insert(0, label);
            }
        }
        Kind::Audio => {
            if let Some(album) = &item.album {
                parts.push(album.clone());
            }
        }
        Kind::Folder
        | Kind::Series
        | Kind::Season
        | Kind::MusicAlbum
        | Kind::MusicArtist
        | Kind::Movie
        | Kind::Video
        | Kind::Other => {}
    }
    if let Some(year) = item.year
        && (parts.is_empty()
            || matches!(
                item.kind,
                Kind::Movie | Kind::Video | Kind::Series | Kind::Season | Kind::MusicAlbum
            ))
    {
        parts.push(year.to_string());
    }
    parts.join(" · ")
}

/// Convert an optional resume offset into whole milliseconds for the player transport.
fn resume_ms(position: Option<Duration>) -> u64 {
    position.map_or(0, |duration| {
        u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
    })
}

#[cfg(test)]
mod tests {
    //! Offline tests for Jellyfin session lifecycle, browsing, playback and profile isolation.
    use super::*;
    use std::{
        cell::{Cell, RefCell},
        collections::VecDeque,
        fs,
        path::{Path, PathBuf},
        rc::Rc,
        sync::atomic::{AtomicU64, Ordering},
    };
    use yaai_profile_store::grants::{MachineId, Secret};

    /// Counter keeping disposable store directories unique across parallel tests.
    static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

    /// Disposable filesystem directory cleaned up on drop.
    struct TempDir {
        /// Absolute path to the temporary directory.
        path: PathBuf,
    }

    impl TempDir {
        /// Allocate an isolated temporary directory for one SQLite profile store.
        fn new(label: &str) -> Self {
            let id = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("yaai-tv-jf-{label}-{}-{id}", std::process::id()));
            fs::create_dir_all(&path).expect("create temp dir");
            Self { path }
        }

        /// Directory path passed to `ProfileStore::open`.
        fn path(&self) -> &Path {
            &self.path
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                // Restore write permission so cleanup succeeds after read-only storage tests.
                let _ = fs::set_permissions(&self.path, fs::Permissions::from_mode(0o700));
            }
            // Best-effort cleanup of disposable test fixture directory.
            let _ = fs::remove_dir_all(&self.path);
        }
    }

    /// Deterministic offline cursor for pagination tests.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct FakeCursor(u32);

    /// Recorded call observed by the fake backend to verify strict request isolation.
    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Call {
        /// Quick Connect initiation with server URL and device identity.
        Initiate(String, String),
        /// Quick Connect poll with elapsed duration.
        Poll(Duration),
        /// Session restore with server URL, device identity, user ID and token.
        Restore(String, String, String, String),
        /// Top-level libraries fetch.
        Libraries,
        /// Immediate children fetch with parent ID and optional cursor.
        Children(String, Option<FakeCursor>),
        /// Recursive search with term and optional cursor.
        Search(String, Option<FakeCursor>),
        /// Continue-watching fetch with optional cursor.
        Shelf(Shelf, Option<FakeCursor>),
        /// Direct playback resolution for one item ID.
        Playback(String),
        /// Report with item ID, state, position, duration and session.
        Report(String, PlaybackState, Duration, Duration, String),
    }

    /// Shared deterministic clock and typed strict response queues for one test.
    #[derive(Default)]
    struct Harness {
        /// Simulated monotonic elapsed time since test start.
        now: Cell<Duration>,
        /// Ordered log of every backend invocation.
        calls: RefCell<Vec<Call>>,
        /// Queued initiation results.
        initiate: RefCell<VecDeque<Result<FakeChallenge, SourceError>>>,
        /// Queued poll results.
        poll: RefCell<VecDeque<Result<Option<FakeClient>, SourceError>>>,
        /// Queued restore results.
        restore: RefCell<VecDeque<Result<FakeClient, SourceError>>>,
        /// Queued libraries results.
        libraries: RefCell<VecDeque<Result<Vec<Item>, SourceError>>>,
        /// Queued children page results.
        children: RefCell<VecDeque<Result<Batch<FakeCursor>, SourceError>>>,
        /// Queued search page results.
        search: RefCell<VecDeque<Result<Batch<FakeCursor>, SourceError>>>,
        /// Queued resume page results.
        resume: RefCell<VecDeque<Result<Batch<FakeCursor>, SourceError>>>,
        /// Queued playback results.
        playback: RefCell<VecDeque<Result<Direct, SourceError>>>,
        /// Queued report results.
        report: RefCell<VecDeque<Result<(), SourceError>>>,
    }

    impl Harness {
        /// Advance the deterministic monotonic clock.
        fn advance(&self, delta: Duration) {
            self.now.set(self.now.get().saturating_add(delta));
        }

        /// Record one backend invocation.
        fn record(&self, call: Call) {
            self.calls.borrow_mut().push(call);
        }

        /// Pop the next queued response or fail loudly on an unexpected call.
        fn take<T>(queue: &RefCell<VecDeque<T>>, operation: &str) -> T {
            queue
                .borrow_mut()
                .pop_front()
                .unwrap_or_else(|| panic!("UNEXPECTED_CALL: no canned response for {operation}"))
        }

        /// Snapshot recorded backend invocations.
        fn calls(&self) -> Vec<Call> {
            self.calls.borrow().clone()
        }

        /// Count unconsumed queued responses across all endpoints.
        fn remaining(&self) -> usize {
            [
                self.initiate.borrow().len(),
                self.poll.borrow().len(),
                self.restore.borrow().len(),
                self.libraries.borrow().len(),
                self.children.borrow().len(),
                self.search.borrow().len(),
                self.resume.borrow().len(),
                self.playback.borrow().len(),
                self.report.borrow().len(),
            ]
            .into_iter()
            .fold(0, usize::saturating_add)
        }
    }

    /// Fake Quick Connect challenge storing only its code.
    struct FakeChallenge {
        /// Six-digit pairing code displayed to the user.
        code: String,
    }

    /// Fake authenticated Jellyfin client sharing the test harness.
    struct FakeClient {
        /// User identifier returned to grant storage.
        user_id: String,
        /// Session token returned to grant storage.
        token: String,
        /// Authorization header passed to `Stream`.
        authorization: String,
        /// Shared test harness for recording and answering requests.
        harness: Rc<Harness>,
    }

    impl FakeClient {
        /// Construct a fake authenticated client for a test user and token.
        fn new(harness: &Rc<Harness>, user_id: &str, token: &str) -> Self {
            Self {
                user_id: user_id.to_owned(),
                token: token.to_owned(),
                authorization: format!(
                    r#"MediaBrowser Client="yaai.os", Device="yaai.os", DeviceId="tv", Version="0.1.0", Token="{token}""#
                ),
                harness: Rc::clone(harness),
            }
        }
    }

    impl ClientApi for FakeClient {
        type Cursor = FakeCursor;

        fn user_id(&self) -> &str {
            &self.user_id
        }

        fn token(&self) -> &str {
            &self.token
        }

        fn authorization(&self) -> &str {
            &self.authorization
        }

        fn server_root(&self) -> &'static str {
            "https://media.invalid/jf/"
        }

        fn libraries(&self) -> Result<Vec<Item>, SourceError> {
            self.harness.record(Call::Libraries);
            Harness::take(&self.harness.libraries, "libraries")
        }

        fn children(
            &self,
            parent: &ItemId,
            cursor: Option<Self::Cursor>,
        ) -> Result<Batch<Self::Cursor>, SourceError> {
            self.harness
                .record(Call::Children(parent.as_ref().to_owned(), cursor));
            Harness::take(&self.harness.children, "children")
        }

        fn search(
            &self,
            term: &str,
            cursor: Option<Self::Cursor>,
        ) -> Result<Batch<Self::Cursor>, SourceError> {
            self.harness.record(Call::Search(term.to_owned(), cursor));
            Harness::take(&self.harness.search, "search")
        }

        fn collection(
            &self,
            collection: Shelf,
            cursor: Option<Self::Cursor>,
        ) -> Result<Batch<Self::Cursor>, SourceError> {
            self.harness.record(Call::Shelf(collection, cursor));
            Harness::take(&self.harness.resume, "resume")
        }

        fn playback(&self, item: &Item) -> Result<Vec<(Option<u32>, Direct)>, SourceError> {
            self.harness
                .record(Call::Playback(item.id.as_ref().to_owned()));
            Harness::take(&self.harness.playback, "playback").map(|direct| vec![(None, direct)])
        }

        fn report(
            &self,
            timeline: &mut Timeline,
            state: PlaybackState,
            position: Duration,
            duration: Duration,
            session: &str,
        ) -> Result<(), SourceError> {
            if state == PlaybackState::Stopped {
                timeline.end();
            }
            self.harness.record(Call::Report(
                format!("{timeline:?}"),
                state,
                position,
                duration,
                session.to_owned(),
            ));
            Harness::take(&self.harness.report, "report")
        }
    }

    /// Fake backend wired into `Core` for deterministic offline tests.
    struct FakeBackend {
        /// Shared test harness.
        harness: Rc<Harness>,
    }

    impl Backend for FakeBackend {
        type Challenge = FakeChallenge;
        type Client = FakeClient;
        type Instant = Duration;

        fn now(&self) -> Self::Instant {
            self.harness.now.get()
        }

        fn elapsed(&self, started: Self::Instant) -> Duration {
            self.harness.now.get().saturating_sub(started)
        }

        fn initiate(&self, server: &str, device: &str) -> Result<Self::Challenge, SourceError> {
            self.harness
                .record(Call::Initiate(server.to_owned(), device.to_owned()));
            Harness::take(&self.harness.initiate, "initiate")
        }

        fn code(challenge: &Self::Challenge) -> &str {
            &challenge.code
        }

        fn poll(
            &self,
            _challenge: &Self::Challenge,
            elapsed: Duration,
        ) -> Result<Option<Self::Client>, SourceError> {
            self.harness.record(Call::Poll(elapsed));
            Harness::take(&self.harness.poll, "poll")
        }

        fn restore(
            &self,
            server: &str,
            device: &str,
            user_id: &str,
            token: &str,
        ) -> Result<Self::Client, SourceError> {
            self.harness.record(Call::Restore(
                server.to_owned(),
                device.to_owned(),
                user_id.to_owned(),
                token.to_owned(),
            ));
            Harness::take(&self.harness.restore, "restore")
        }
    }

    /// Build a minimal valid Jellyfin catalogue item for offline tests.
    fn item(id: &str, title: &str, kind: Kind) -> Item {
        Item {
            playback_parent: None,
            collection: false,
            height: None,
            id: id.parse().expect("valid item id"),
            title: title.to_owned(),
            kind,
            overview: None,
            series: None,
            series_id: None,
            tmdb_collection: None,
            album: None,
            artists: Vec::new(),
            year: None,
            imdb: None,
            tmdb: None,
            tvdb: None,
            edition: None,
            version: None,
            index_end: None,
            parent_index: None,
            index: None,
            duration: None,
            position: None,
            watched: false,
            backdrop: None,
            logo: None,
            artwork: Some(format!(
                "https://media.invalid/jf/Items/{id}/Images/Primary?tag=t"
            )),
        }
    }

    /// spec: docs/specs/tv-library.spec.md#queue
    #[test]
    fn queue_artwork_uses_the_exact_key_and_keeps_the_server_prefix() {
        let client = SourceClient::restore("https://media.invalid/jf", "tv", "user", "token")
            .expect("session");
        let mut connected = Connected::new(client);
        connected.browse.current = Some(View {
            heading: None,
            query: Query::Search("same".into()),
            items: vec![
                item("one", "same", Kind::Audio),
                item("two", "same", Kind::Audio),
            ],
            next: None,
            focus: 0,
        });
        let known = connected
            .queue_artwork("two", yaai_services::queue::MediaKind::Music)
            .expect("visible album art");
        assert_eq!(
            known["cover"],
            "https://media.invalid/jf/Items/two/Images/Primary?tag=t"
        );
        assert_eq!(
            known["fallback"],
            "https://media.invalid/jf/Items/two/Images/Primary"
        );
        assert_eq!(known["header"], AUTH_HEADER);
        let video = connected
            .queue_artwork("three", yaai_services::queue::MediaKind::Video)
            .expect("video still");
        assert_eq!(
            video["cover"],
            "https://media.invalid/jf/Items/three/Images/Backdrop/0"
        );
        assert_eq!(
            video["fallback"],
            "https://media.invalid/jf/Items/three/Images/Primary"
        );
        let other = connected
            .queue_artwork("three", yaai_services::queue::MediaKind::Music)
            .expect("off-page item");
        assert_eq!(
            other["cover"],
            "https://media.invalid/jf/Items/three/Images/Primary"
        );
        assert!(other["fallback"].is_null());
        for bad in ["", "..", "../one", "two?tag=t", "https://other.invalid"] {
            assert!(
                connected
                    .queue_artwork(bad, yaai_services::queue::MediaKind::Music)
                    .is_none()
            );
        }
    }

    /// Build a direct playback plan fixture.
    fn direct(url: &str, container: &str) -> Direct {
        Direct {
            url: url.to_owned(),
            source: "src".parse().expect("valid source id"),
            container: container.to_owned(),
            video_codec: Some("hevc".to_owned()),
            dynamic_range: None,
            dolby_vision_profile: None,
            audio: Vec::new(),
            subtitles: Vec::new(),
            external: Vec::new(),
        }
    }

    /// spec: docs/specs/tv-library.spec.md#jellyfin-video-compatibility
    #[test]
    fn alternative_preserves_verified_audio_and_rejects_stale_or_ambiguous_indices() {
        use yaai_jellyfin_source::playback::TrackIndex;
        const JOB: &str = "c16a1111-aaaa-bbbb-cccc-111111111111";
        for (selected, expected) in [
            (Some((0, 1)), true),
            (Some((0, 2)), false),
            (Some((1, 1)), false),
        ] {
            let mut worker = Jellyfin::new(ProfileId(1), "tv".into());
            assert!(
                worker
                    .delivery("audio", JOB, "direct", None, selected)
                    .is_none()
            );
            let client = SourceClient::restore("https://media.invalid/jf", "tv", "user", "token")
                .expect("session");
            let mut connected = Connected::new(client);
            let id: ItemId = "film".parse().expect("id");
            let timeline = Timeline::new(id.clone(), "src".parse().expect("source"));
            connected.browse.original = Some(Box::new(timeline.clone()));
            connected.browse.timeline = Some(timeline);
            connected.browse.active = Some(Box::new(ActiveMedia {
                id,
                music: false,
                duration: None,
                subtitles: Box::new([Track {
                    forced: false,
                    hearing_impaired: false,
                    index: TrackIndex(21),
                    codec: "ass".into(),
                    language: Some("eng".into()),
                    title: Some("Dialogue".into()),
                }]),
                audio: Box::new([Track {
                    forced: false,
                    hearing_impaired: false,
                    index: TrackIndex(17),
                    codec: "opus".into(),
                    language: None,
                    title: None,
                }]),
            }));
            worker.core.state = State::Connected(connected);
            assert!(
                worker
                    .delivery("bogus", JOB, "direct", None, selected)
                    .is_none()
            );
            let reply = worker
                .delivery("audio", JOB, "direct", None, selected)
                .expect("valid plan");
            let url = reply["video"].as_str().expect("url");
            assert_eq!(url.contains("AudioStreamIndex=17"), expected);
            let caption = &reply["captions"][0];
            assert_eq!(caption["name"], "Dialogue");
            assert_eq!(caption["language"], "eng");
            assert!(
                caption["url"]
                    .as_str()
                    .expect("address")
                    .ends_with("/Videos/film/src/Subtitles/21/Stream.ass")
            );
            assert!(!url.contains("token"));
            assert!(
                worker
                    .delivery("video", &JOB.to_ascii_uppercase(), "direct", None, selected)
                    .is_none()
            );
        }
    }

    /// Changes must bind subsequent conversions to the chosen source and reject a stale title.
    /// spec: docs/specs/tv-library.spec.md#direct-versions
    #[test]
    fn switching_files_rebinds_conversion_and_rejects_stale_choices() {
        const JOB: &str = "c16a1111-aaaa-bbbb-cccc-111111111111";
        let mut worker = Jellyfin::new(ProfileId(1), "tv".into());
        let client = SourceClient::restore("https://media.invalid/jf", "tv", "user", "token")
            .expect("session");
        let mut connected = Connected::new(client);
        let movie = item("film", "Title", Kind::Movie);
        let mut file = direct("https://media.invalid/jf/first", "mkv");
        let (_, active, original) = prepare_file(&connected.client, &movie, file.clone());
        connected.browse.active = Some(Box::new(active));
        connected.browse.timeline = Some(original.clone());
        connected.browse.original = Some(Box::new(original));
        file.source = "second".parse().expect("source");
        let (_, alternate, clock) = prepare_file(&connected.client, &movie, file);
        worker.core.state = State::Connected(connected);
        let mut stale = alternate.clone();
        stale.id = "other".parse().expect("id");
        assert!(
            worker
                .select_version(&stale, &clock, "direct", None)
                .is_none()
        );
        assert!(
            worker
                .select_version(&alternate, &clock, "direct", None)
                .is_some()
        );
        let reply = worker
            .delivery("audio", JOB, "direct", None, None)
            .expect("plan");
        assert!(
            reply["video"]
                .as_str()
                .expect("address")
                .contains("MediaSourceId=second")
        );
        assert!(
            worker
                .select_version(&alternate, &clock, "direct", None)
                .is_none()
        );
    }

    /// Build a Jellyfin grant fixture.
    fn jf_grant(server: &str, user_id: &str, token: &str) -> Grant {
        Grant::Jellyfin {
            server: server.to_owned(),
            user_id: UserId(user_id.to_owned()),
            session_token: Secret(token.to_owned()),
        }
    }

    /// Open a disposable SQLite profile store with one created profile.
    fn store_with_profile(label: &str, name: &str) -> (TempDir, ProfileStore, ProfileId) {
        let dir = TempDir::new(label);
        let mut store = ProfileStore::open(dir.path()).expect("open profile store");
        let owner = store.create(name).expect("create profile").id;
        (dir, store, owner)
    }

    /// Create a fake-backed session core with its controlling harness.
    fn fake_session(owner: ProfileId, device: &str) -> (Core<FakeBackend>, Rc<Harness>) {
        let harness = Rc::new(Harness::default());
        let core = Core::new(
            owner,
            device.to_owned(),
            FakeBackend {
                harness: Rc::clone(&harness),
            },
        );
        (core, harness)
    }

    /// Save a Jellyfin grant and restore a connected session loaded with `libraries`.
    fn connected_session(
        label: &str,
        device: &str,
        token: &str,
        libraries: Vec<Item>,
    ) -> (TempDir, ProfileStore, Core<FakeBackend>, Rc<Harness>) {
        let (dir, mut store, owner) = store_with_profile(label, "Viewer");
        store
            .save_grant(owner, &jf_grant("https://media.invalid/jf", "u1", token))
            .expect("save grant");
        let (mut session, harness) = fake_session(owner, device);
        harness
            .restore
            .borrow_mut()
            .push_back(Ok(FakeClient::new(&harness, "u1", token)));
        harness.libraries.borrow_mut().push_back(Ok(libraries));
        assert!(matches!(
            send(&mut session, &mut store, &Request::Restore),
            Reply::Page(_, false, 0)
        ));
        (dir, store, session, harness)
    }

    /// Send one request to a fake-backed session core.
    fn send(
        session: &mut Core<FakeBackend>,
        store: &mut ProfileStore,
        request: &Request<'_>,
    ) -> Reply {
        session.request(store, request)
    }

    /// spec: docs/specs/tv-library.spec.md#sessions
    /// spec: docs/specs/profile-store.spec.md#provider-grants
    #[test]
    fn restore_offers_connect_when_absent_and_loads_root_when_present() {
        let (_dir, mut store, owner) = store_with_profile("restore", "Living Room");
        let (mut session, harness) = fake_session(owner, "device-living");

        assert!(matches!(
            send(&mut session, &mut store, &Request::Restore),
            Reply::Connect
        ));
        assert_eq!(harness.calls(), []);

        let grant = jf_grant("https://media.invalid/jf", "user-1", "secret-token-1");
        store.save_grant(owner, &grant).expect("save fixture grant");

        harness.restore.borrow_mut().push_back(Ok(FakeClient::new(
            &harness,
            "user-1",
            "secret-token-1",
        )));
        harness.libraries.borrow_mut().push_back(Ok(vec![
            item("lib-movies", "Movies", Kind::Folder),
            item("lib-music", "Music", Kind::Folder),
        ]));

        let Reply::Page(page_rows, has_more, focus) =
            send(&mut session, &mut store, &Request::Restore)
        else {
            panic!("EXPECTED_PAGE: restore should enter root libraries");
        };
        assert!(!has_more);
        assert_eq!(focus, 0);
        assert_eq!(page_rows.len(), 2);
        assert_eq!(page_rows[0].title, "Movies");
        assert!(!page_rows[0].playable);
        assert_eq!(page_rows[1].title, "Music");

        assert_eq!(
            harness.calls(),
            vec![
                Call::Restore(
                    "https://media.invalid/jf".to_owned(),
                    "device-living".to_owned(),
                    "user-1".to_owned(),
                    "secret-token-1".to_owned(),
                ),
                Call::Libraries,
            ]
        );
        assert_eq!(harness.remaining(), 0);
        let debug = format!("{session:?}");
        assert!(!debug.contains("secret-token-1"));
        assert!(!debug.contains("media.invalid"));
    }

    /// spec: docs/specs/tv-library.spec.md#sessions
    /// spec: docs/specs/jellyfin-source.spec.md#quick-connect
    #[test]
    fn late_quick_connect_approval_does_not_save_a_grant() {
        let (_dir, mut store, owner) = store_with_profile("late", "Alice");
        let (mut session, harness) = fake_session(owner, "device-alice");
        harness.initiate.borrow_mut().push_back(Ok(FakeChallenge {
            code: "654321".to_owned(),
        }));
        assert!(matches!(
            send(
                &mut session,
                &mut store,
                &Request::Pair("https://media.invalid/jf")
            ),
            Reply::Code(_)
        ));
        harness.poll.borrow_mut().push_back(Ok(Some(FakeClient::new(
            &harness,
            "alice-id",
            "alice-token",
        ))));
        let current = || !harness.poll.borrow().is_empty();
        assert!(matches!(
            send(&mut session, &mut store, &Request::Poll(&current)),
            Reply::Connect
        ));
        assert!(
            store
                .load_grant(owner, Provider::Jellyfin)
                .unwrap()
                .is_none()
        );
    }

    /// spec: docs/specs/tv-library.spec.md#sessions
    #[test]
    fn quick_connect_handles_pending_retry_approval_persistence_and_redaction() {
        let (_dir, mut store, owner) = store_with_profile("pair", "Alice");
        let (mut session, harness) = fake_session(owner, "device-alice");

        for invalid in ["", "  https://media.invalid  ", "https://media.invalid\n"] {
            assert!(matches!(
                send(&mut session, &mut store, &Request::Pair(invalid)),
                Reply::Failed
            ));
        }
        assert_eq!(harness.calls(), []);

        harness.initiate.borrow_mut().push_back(Ok(FakeChallenge {
            code: "654321".to_owned(),
        }));
        let Reply::Code(code) = send(
            &mut session,
            &mut store,
            &Request::Pair("https://media.invalid/jf"),
        ) else {
            panic!("EXPECTED_CODE: valid pair should return six-digit code");
        };
        assert_eq!(code, "654321");
        let pairing_debug = format!("{session:?}");
        assert!(!pairing_debug.contains("654321"));
        assert!(!pairing_debug.contains("media.invalid"));

        harness.advance(Duration::from_secs(5));
        harness.poll.borrow_mut().push_back(Ok(None));
        assert!(matches!(
            send(&mut session, &mut store, &Request::Poll(&|| true)),
            Reply::Pending
        ));

        // Transient poll error retains the challenge for retry.
        harness.advance(Duration::from_secs(5));
        harness
            .poll
            .borrow_mut()
            .push_back(Err(SourceError::Transport));
        assert!(matches!(
            send(&mut session, &mut store, &Request::Poll(&|| true)),
            Reply::Failed
        ));

        harness.advance(Duration::from_secs(5));
        harness.poll.borrow_mut().push_back(Ok(Some(FakeClient::new(
            &harness,
            "alice-id",
            "alice-token",
        ))));
        harness
            .libraries
            .borrow_mut()
            .push_back(Ok(vec![item("lib-1", "Films", Kind::Folder)]));

        let Reply::Page(page_rows, has_more, focus) =
            send(&mut session, &mut store, &Request::Poll(&|| true))
        else {
            panic!("EXPECTED_PAGE: approved poll should persist grant and load root");
        };
        assert!(!has_more);
        assert_eq!(focus, 0);
        assert_eq!(page_rows[0].title, "Films");

        assert_eq!(
            store
                .load_grant(owner, Provider::Jellyfin)
                .expect("read saved grant"),
            Some(jf_grant(
                "https://media.invalid/jf",
                "alice-id",
                "alice-token"
            ))
        );
        assert_eq!(
            harness.calls(),
            vec![
                Call::Initiate(
                    "https://media.invalid/jf".to_owned(),
                    "device-alice".to_owned(),
                ),
                Call::Poll(Duration::from_secs(5)),
                Call::Poll(Duration::from_secs(10)),
                Call::Poll(Duration::from_secs(15)),
                Call::Libraries,
            ]
        );
        assert_eq!(harness.remaining(), 0);
    }

    /// spec: docs/specs/tv-library.spec.md#sessions
    /// spec: docs/specs/jellyfin-source.spec.md#quick-connect
    #[test]
    fn quick_connect_handles_expiry_denial_and_cancellation_without_reuse() {
        let (_dir, mut store, owner) = store_with_profile("qc-edges", "Bob");
        let (mut session, harness) = fake_session(owner, "device-bob");

        // Expiry at ten minutes stops polling without a network request.
        harness.initiate.borrow_mut().push_back(Ok(FakeChallenge {
            code: "111111".to_owned(),
        }));
        assert!(matches!(
            send(
                &mut session,
                &mut store,
                &Request::Pair("https://media.invalid")
            ),
            Reply::Code(_)
        ));
        harness.advance(Duration::from_mins(10));
        assert!(matches!(
            send(&mut session, &mut store, &Request::Poll(&|| true)),
            Reply::Expired
        ));
        assert!(matches!(
            send(&mut session, &mut store, &Request::Poll(&|| true)),
            Reply::Connect
        ));

        // Denial drops the challenge and returns to connect.
        harness.initiate.borrow_mut().push_back(Ok(FakeChallenge {
            code: "222222".to_owned(),
        }));
        assert!(matches!(
            send(
                &mut session,
                &mut store,
                &Request::Pair("https://media.invalid")
            ),
            Reply::Code(_)
        ));
        harness.advance(Duration::from_secs(10));
        harness
            .poll
            .borrow_mut()
            .push_back(Err(SourceError::Unauthorized));
        assert!(matches!(
            send(&mut session, &mut store, &Request::Poll(&|| true)),
            Reply::Connect
        ));
        assert!(matches!(
            send(&mut session, &mut store, &Request::Poll(&|| true)),
            Reply::Connect
        ));

        // Cancellation drops the pending challenge so no further poll hits the backend.
        harness.initiate.borrow_mut().push_back(Ok(FakeChallenge {
            code: "333333".to_owned(),
        }));
        assert!(matches!(
            send(
                &mut session,
                &mut store,
                &Request::Pair("https://media.invalid")
            ),
            Reply::Code(_)
        ));
        assert!(matches!(
            send(&mut session, &mut store, &Request::Cancel),
            Reply::Connect
        ));
        assert!(matches!(
            send(&mut session, &mut store, &Request::Poll(&|| true)),
            Reply::Connect
        ));

        assert_eq!(
            harness.calls(),
            vec![
                Call::Initiate("https://media.invalid".to_owned(), "device-bob".to_owned()),
                Call::Initiate("https://media.invalid".to_owned(), "device-bob".to_owned()),
                Call::Poll(Duration::from_secs(10)),
                Call::Initiate("https://media.invalid".to_owned(), "device-bob".to_owned()),
            ]
        );
        assert_eq!(harness.remaining(), 0);
    }

    /// spec: docs/specs/tv-library.spec.md#sessions
    /// spec: docs/specs/profile-store.spec.md#provider-grants
    #[cfg(unix)]
    #[test]
    fn failed_grant_save_is_retained_until_retry_save_succeeds() {
        use std::os::unix::fs::PermissionsExt;

        let (dir, mut store, owner) = store_with_profile("retry-save", "Carol");
        let (mut session, harness) = fake_session(owner, "device-carol");

        harness.initiate.borrow_mut().push_back(Ok(FakeChallenge {
            code: "444444".to_owned(),
        }));
        assert!(matches!(
            send(
                &mut session,
                &mut store,
                &Request::Pair("https://media.invalid/jf")
            ),
            Reply::Code(_)
        ));

        // Prevent SQLite from creating its journal file to trigger a real storage failure.
        fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o500))
            .expect("make store dir read-only");
        harness.poll.borrow_mut().push_back(Ok(Some(FakeClient::new(
            &harness,
            "carol-id",
            "carol-token",
        ))));
        assert!(matches!(
            send(&mut session, &mut store, &Request::Poll(&|| true)),
            Reply::Storage
        ));

        // While unsaved, refuse to enter the library or initiate a replacement grant.
        for blocked in [
            Request::Root,
            Request::Pair("https://media.invalid/jf"),
            Request::Restore,
            Request::RetrySave,
        ] {
            assert!(matches!(
                send(&mut session, &mut store, &blocked),
                Reply::Storage
            ));
        }

        // Restore write permission and retry saving without asking for another grant.
        fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o700))
            .expect("restore store dir permissions");
        harness
            .libraries
            .borrow_mut()
            .push_back(Ok(vec![item("lib-1", "Shows", Kind::Folder)]));
        let Reply::Page(page_rows, false, 0) = send(&mut session, &mut store, &Request::RetrySave)
        else {
            panic!("EXPECTED_PAGE: retry save should persist retained grant and enter root");
        };
        assert_eq!(page_rows[0].title, "Shows");
        assert_eq!(
            store
                .load_grant(owner, Provider::Jellyfin)
                .expect("saved after retry"),
            Some(jf_grant(
                "https://media.invalid/jf",
                "carol-id",
                "carol-token"
            ))
        );
        assert_eq!(harness.remaining(), 0);
    }

    /// spec: docs/specs/tv-library.spec.md#browse
    #[test]
    fn paging_appends_all_current_rows_and_stops_when_exhausted() {
        let (_dir, mut store, mut session, harness) = connected_session(
            "paging",
            "device-v",
            "t1",
            vec![
                item("lib-movies", "Movies", Kind::Folder),
                item("lib-shows", "Shows", Kind::Folder),
            ],
        );

        // Open Shows library -> page 1 of 2.
        harness.children.borrow_mut().push_back(Ok(Batch {
            items: vec![
                item("show-1", "Alpha", Kind::Series),
                item("show-2", "Beta", Kind::Series),
            ],
            next: Some(FakeCursor(2)),
        }));
        let Reply::Page(first_rows, true, 0) = send(&mut session, &mut store, &Request::Open(1))
        else {
            panic!("EXPECTED_PAGE: opening Shows library should list series");
        };
        assert_eq!(
            first_rows
                .iter()
                .map(|r| r.title.as_str())
                .collect::<Vec<_>>(),
            vec!["Alpha", "Beta"]
        );

        // Append page 2 and verify Reply::Page contains ALL current rows and focuses first new row.
        harness.children.borrow_mut().push_back(Ok(Batch {
            items: vec![
                item("show-3", "Gamma", Kind::Series),
                item("show-4", "Delta", Kind::Series),
            ],
            next: None,
        }));
        let Reply::Page(all_rows, false, 2) = send(&mut session, &mut store, &Request::More) else {
            panic!("EXPECTED_PAGE: More should append next page");
        };
        assert_eq!(
            all_rows
                .iter()
                .map(|r| r.title.as_str())
                .collect::<Vec<_>>(),
            vec!["Alpha", "Beta", "Gamma", "Delta"]
        );

        // Calling More on an exhausted list makes zero additional backend calls.
        let calls_before = harness.calls().len();
        let Reply::Page(same_rows, false, 2) = send(&mut session, &mut store, &Request::More)
        else {
            panic!("EXPECTED_PAGE: exhausted More should keep current page");
        };
        assert_eq!(same_rows.len(), 4);
        assert_eq!(harness.calls().len(), calls_before);
        assert_eq!(harness.remaining(), 0);
    }

    /// spec: docs/specs/tv-library.spec.md#browse
    #[test]
    fn descend_and_back_restore_previous_pages_selected_rows_and_cursors() {
        let (_dir, mut store, mut session, harness) = connected_session(
            "descend",
            "device-d",
            "t1",
            vec![
                item("lib-movies", "Movies", Kind::Folder),
                item("lib-shows", "Shows", Kind::Folder),
                item("lib-music", "Music", Kind::Folder),
            ],
        );

        // Shows has a pending cursor that must survive descending and returning via Back.
        harness.children.borrow_mut().push_back(Ok(Batch {
            items: vec![
                item("show-1", "Alpha", Kind::Series),
                item("show-2", "Delta", Kind::Series),
            ],
            next: Some(FakeCursor(2)),
        }));
        assert!(matches!(
            send(&mut session, &mut store, &Request::Open(1)),
            Reply::Page(_, true, 0)
        ));

        harness.children.borrow_mut().push_back(Ok(Batch {
            items: vec![item("season-1", "Season 1", Kind::Season)],
            next: None,
        }));
        assert!(matches!(
            send(&mut session, &mut store, &Request::Open(1)),
            Reply::Page(_, false, 0)
        ));

        let mut ep = item("ep-1", "Pilot", Kind::Episode);
        ep.series = Some("Delta".to_owned());
        ep.parent_index = Some(1);
        ep.index = Some(1);
        harness.children.borrow_mut().push_back(Ok(Batch {
            items: vec![ep, item("meta-1", "Extras", Kind::Other)],
            next: None,
        }));
        let Reply::Page(ep_rows, false, 0) = send(&mut session, &mut store, &Request::Open(0))
        else {
            panic!("EXPECTED_PAGE: opening season should list episodes");
        };
        assert_eq!(session.heading(), Some("Delta · Season 1"));
        assert!(ep_rows[0].playable);
        assert_eq!(ep_rows[0].detail, "S1E1 · Delta");
        assert!(!ep_rows[1].playable);

        // Out-of-bounds and non-playable Kind::Other fail without corrupting state.
        assert!(matches!(
            send(&mut session, &mut store, &Request::Open(1)),
            Reply::Failed
        ));
        assert!(matches!(
            send(&mut session, &mut store, &Request::Open(99)),
            Reply::Failed
        ));

        // Back restores Season 1 at index 0, Shows with its cursor at index 1, Root at index 1, then Exit.
        let Reply::Page(back_season, false, 0) = send(&mut session, &mut store, &Request::Back)
        else {
            panic!("EXPECTED_PAGE: back should restore season view");
        };
        assert_eq!(session.heading(), Some("Delta"));
        assert_eq!(back_season[0].title, "Season 1");

        let Reply::Page(back_shows, true, 1) = send(&mut session, &mut store, &Request::Back)
        else {
            panic!("EXPECTED_PAGE: back should restore Shows with cursor and selected index 1");
        };
        assert_eq!(back_shows[1].title, "Delta");

        // More after Back continues the restored Shows collection using its own cursor.
        harness.children.borrow_mut().push_back(Ok(Batch {
            items: vec![item("show-3", "Gamma", Kind::Series)],
            next: None,
        }));
        let Reply::Page(extended_shows, false, 2) = send(&mut session, &mut store, &Request::More)
        else {
            panic!("EXPECTED_PAGE: More after Back should continue restored collection");
        };
        assert_eq!(extended_shows.len(), 3);

        let Reply::Page(back_root, false, 1) = send(&mut session, &mut store, &Request::Back)
        else {
            panic!("EXPECTED_PAGE: back should restore Root with selected index 1");
        };
        assert_eq!(back_root[1].title, "Shows");

        assert!(matches!(
            send(&mut session, &mut store, &Request::Back),
            Reply::Exit
        ));
        assert_eq!(harness.remaining(), 0);
    }

    /// spec: docs/specs/tv-library.spec.md#discovery
    #[test]
    fn mixed_home_opens_grouped_episodes_and_preserves_suggestion_playback() {
        let (_dir, mut store, mut session, harness) = connected_session(
            "mixed",
            "device-m",
            "t1",
            vec![item("lib-1", "Library", Kind::Folder)],
        );
        let episode = |id: &str| {
            let mut row = item(id, id, Kind::Episode);
            row.series = Some("Delta".into());
            row.parent_index = Some(1);
            row.index = Some(if id == "two" { 2 } else { 3 });
            row.watched = id == "two";
            row
        };
        for items in [
            vec![episode("one")],
            vec![
                episode("three"),
                item("film", "Movie", Kind::Movie),
                episode("two"),
            ],
            vec![episode("two")],
        ] {
            harness
                .resume
                .borrow_mut()
                .push_back(Ok(Batch { items, next: None }));
        }
        let Reply::Page(rows, false, 0) =
            send(&mut session, &mut store, &Request::Collection(Shelf::Mixed))
        else {
            panic!("mixed page")
        };
        assert!(
            rows.iter()
                .map(|row| (
                    row.title.as_str(),
                    row.playable,
                    row.shelf.map(super::super::mixed::Group::key)
                ))
                .eq([
                    ("one", true, Some("resume")),
                    ("Delta", false, Some("recent")),
                    ("Movie", true, Some("recent")),
                    ("three", true, Some("for_you"))
                ])
        );
        assert!(
            matches!(send(&mut session, &mut store, &Request::Open(1)), Reply::Page(rows, false, 1) if rows.iter().map(|row| row.title.as_str()).eq(["two","three"]))
        );
        assert!(
            matches!(send(&mut session, &mut store, &Request::Back), Reply::Page(rows, false, 1) if rows.iter().any(|row| row.title == "Delta" && !row.playable))
        );
        harness.playback.borrow_mut().push_back(Ok(direct(
            "https://media.invalid/jf/Videos/three/stream",
            "mkv",
        )));
        assert!(
            matches!(send(&mut session, &mut store, &Request::Open(3)), Reply::Play(stream) if stream.title == "three")
        );
    }

    /// spec: docs/specs/tv-library.spec.md#discovery
    #[test]
    fn same_named_recent_shows_never_share_a_series_handle_or_history() {
        let (_dir, mut store, mut session, harness) = connected_session(
            "remake",
            "device",
            "token",
            vec![item("view", "TV", Kind::Folder)],
        );
        let episode = |id: &str, series: Option<&str>| {
            let mut row = item(id, id, Kind::Episode);
            row.series = Some("Delta".into());
            row.series_id = series.map(|value| value.parse().expect("series"));
            row
        };
        for items in [
            vec![episode("pilot", Some("first"))],
            vec![
                episode("next", Some("first")),
                episode("later", Some("first")),
                episode("remake", Some("second")),
                episode("unknown", None),
            ],
            Vec::new(),
        ] {
            harness
                .resume
                .borrow_mut()
                .push_back(Ok(Batch { items, next: None }));
        }
        let Reply::Page(rows, false, 0) =
            send(&mut session, &mut store, &Request::Collection(Shelf::Mixed))
        else {
            panic!("mixed page")
        };
        assert_eq!(
            rows.iter().map(|r| r.title.as_str()).collect::<Vec<_>>(),
            ["pilot", "Delta", "Delta", "Delta", "Delta"]
        );
        let mut catalog = catalog::Browser::default();
        catalog
            .begin("", &serde_json::json!({}), None)
            .expect("home");
        let cards = catalog.rows(1, "", &[], &rows);
        assert_eq!(cards.len(), 3);
        assert_eq!(cards[0]["title"], "pilot");
        assert_eq!(cards[1]["choices"][0]["index"], 2);
        assert_eq!(cards[2]["showPath"], "");
        catalog.hidden = vec![super::super::mixed::Group::Resume];
        let cards = catalog.rows(2, "", &[], &rows);
        assert_eq!(cards.len(), 3);
        assert_ne!(cards[0]["showPath"], cards[1]["showPath"]);
        catalog.hidden.push(super::super::mixed::Group::Recent);
        let cards = catalog.rows(3, "", &[], &rows);
        assert_eq!(cards.len(), 1);
        assert_eq!(cards[0]["shelf"], "for_you");
        assert_eq!(cards[0]["choices"][0]["index"], 4);
        assert!(matches!(send(&mut session, &mut store, &Request::Open(3)),
            Reply::Page(local, false, _) if local.len() == 1 && local[0].title == "unknown"));
    }

    /// spec: docs/specs/tv-library.spec.md#discovery
    #[test]
    fn mixed_home_keeps_the_available_page_and_fails_when_both_are_unavailable() {
        let (_dir, mut store, mut session, harness) = connected_session(
            "mixed-partial",
            "device-m",
            "t1",
            vec![item("lib-1", "Library", Kind::Folder)],
        );
        let page = || {
            Ok(Batch {
                items: vec![item("film", "Movie", Kind::Movie)],
                next: None,
            })
        };
        harness.resume.borrow_mut().extend([
            Err(SourceError::Transport),
            page(),
            page(),
            Err(SourceError::Transport),
            Err(SourceError::Transport),
            Err(SourceError::Transport),
        ]);
        let mut home = || send(&mut session, &mut store, &Request::Collection(Shelf::Mixed));
        for name in ["recent", "resume"] {
            let Reply::Page(rows, false, 0) = home() else {
                panic!("partial page")
            };
            assert!(
                matches!(rows.as_slice(), [row] if row.shelf.map(super::super::mixed::Group::key) == Some(name))
            );
        }
        assert!(matches!(home(), Reply::Failed));
    }

    /// spec: docs/specs/tv-library.spec.md#discovery
    #[test]
    fn mixed_home_drops_successful_rows_after_access_is_revoked() {
        let (_dir, mut store, mut session, harness) = connected_session(
            "mixed-auth",
            "device-m",
            "t1",
            vec![item("lib-1", "Library", Kind::Folder)],
        );
        harness.resume.borrow_mut().extend([
            Ok(Batch {
                items: vec![item("film", "Movie", Kind::Movie)],
                next: None,
            }),
            Err(SourceError::Unauthorized),
        ]);
        assert!(matches!(
            send(&mut session, &mut store, &Request::Collection(Shelf::Mixed)),
            Reply::Connect
        ));
        assert!(matches!(
            send(&mut session, &mut store, &Request::Open(0)),
            Reply::Connect
        ));
    }

    /// spec: docs/specs/tv-library.spec.md#discovery
    #[test]
    fn each_collection_keeps_its_own_continuation() {
        let (_dir, mut store, mut session, harness) = connected_session(
            "collections",
            "device-c",
            "t1",
            vec![item("lib-1", "Library", Kind::Folder)],
        );
        for collection in [Shelf::Recent, Shelf::Watched, Shelf::Music] {
            let kind = if collection == Shelf::Music {
                Kind::Audio
            } else {
                Kind::Movie
            };
            harness.resume.borrow_mut().extend([
                Ok(Batch {
                    items: vec![item("first", "First", kind)],
                    next: Some(FakeCursor(7)),
                }),
                Ok(Batch {
                    items: vec![item("second", "Second", kind)],
                    next: None,
                }),
            ]);
            assert!(matches!(
                send(&mut session, &mut store, &Request::Collection(collection)),
                Reply::Page(_, true, 0)
            ));
            assert!(
                matches!(send(&mut session, &mut store, &Request::More), Reply::Page(rows,false,1) if rows.len() == 2)
            );
            assert!(harness.calls().ends_with(&[
                Call::Shelf(collection, None),
                Call::Shelf(collection, Some(FakeCursor(7)))
            ]));
        }
    }

    /// spec: docs/specs/tv-library.spec.md#browse
    #[test]
    fn resume_search_and_errors_retain_collection_and_isolate_cursors() {
        let (_dir, mut store, mut session, harness) = connected_session(
            "search",
            "device-s",
            "t1",
            vec![item("lib-1", "Movies", Kind::Folder)],
        );

        // Load Resume page 1 with a continuation cursor.
        harness.resume.borrow_mut().push_back(Ok(Batch {
            items: vec![item("m1", "Unfinished Film", Kind::Movie)],
            next: Some(FakeCursor(1)),
        }));
        assert!(matches!(
            send(
                &mut session,
                &mut store,
                &Request::Collection(Shelf::Resume)
            ),
            Reply::Page(_, true, 0)
        ));

        // Blank search fails without hitting the backend and preserves Resume + its cursor.
        assert!(matches!(
            send(&mut session, &mut store, &Request::Search("   ")),
            Reply::Failed
        ));

        // Retrying More still advances Resume using its preserved cursor.
        harness
            .resume
            .borrow_mut()
            .push_back(Err(SourceError::Transport));
        assert!(matches!(
            send(&mut session, &mut store, &Request::More),
            Reply::Failed
        ));
        harness.resume.borrow_mut().push_back(Ok(Batch {
            items: vec![item("m2", "Second Unfinished", Kind::Movie)],
            next: None,
        }));
        let Reply::Page(resumed, false, 1) = send(&mut session, &mut store, &Request::More) else {
            panic!("EXPECTED_PAGE: retry More after transient error should succeed");
        };
        assert_eq!(resumed.len(), 2);

        // Search starts with cursor None and paginates with its own cursor and trimmed term.
        harness.search.borrow_mut().push_back(Ok(Batch {
            items: vec![item("s1", "Dune", Kind::Movie)],
            next: Some(FakeCursor(10)),
        }));
        assert!(matches!(
            send(&mut session, &mut store, &Request::Search("  Dune  ")),
            Reply::Page(_, true, 0)
        ));

        harness.search.borrow_mut().push_back(Ok(Batch {
            items: vec![item("s2", "Dune: Part Two", Kind::Movie)],
            next: None,
        }));
        let Reply::Page(found, false, 1) = send(&mut session, &mut store, &Request::More) else {
            panic!("EXPECTED_PAGE: Search More should append search page 2");
        };
        assert_eq!(
            found.iter().map(|r| r.title.as_str()).collect::<Vec<_>>(),
            vec!["Dune", "Dune: Part Two"]
        );

        assert_eq!(
            harness.calls(),
            vec![
                Call::Restore(
                    "https://media.invalid/jf".to_owned(),
                    "device-s".to_owned(),
                    "u1".to_owned(),
                    "t1".to_owned(),
                ),
                Call::Libraries,
                Call::Shelf(Shelf::Resume, None),
                Call::Shelf(Shelf::Resume, Some(FakeCursor(1))),
                Call::Shelf(Shelf::Resume, Some(FakeCursor(1))),
                Call::Search("Dune".to_owned(), None),
                Call::Search("Dune".to_owned(), Some(FakeCursor(10))),
            ]
        );
        assert_eq!(harness.remaining(), 0);
    }

    /// spec: docs/specs/tv-library.spec.md#browse
    /// spec: docs/specs/jellyfin-source.spec.md#direct-playback
    #[test]
    fn playable_selection_builds_direct_streams_and_tracks_active_media() {
        let (_dir, mut store, mut session, harness) = connected_session(
            "play",
            "device-p",
            "play-secret",
            vec![item("lib-1", "All", Kind::Folder)],
        );
        assert_eq!(session.active_media(), None);

        let mut movie = item("film-1", "Arrival", Kind::Movie);
        movie.year = Some(2016);
        movie.logo = Some("https://media.invalid/jf/Items/film-1/Images/Logo".to_owned());
        movie.duration = Some(Duration::from_mins(116));
        movie.position = Some(Duration::from_millis(45_250));

        let mut track = item("song-1", "Dogs", Kind::Audio);
        track.artists = vec!["Pink Floyd".to_owned()];
        track.album = Some("Animals".to_owned());
        track.duration = Some(Duration::from_secs(1024));

        harness.children.borrow_mut().push_back(Ok(Batch {
            items: vec![movie, track],
            next: None,
        }));
        let Reply::Page(listed, false, 0) = send(&mut session, &mut store, &Request::Open(0))
        else {
            panic!("EXPECTED_PAGE: opening library should list playable items");
        };
        assert_eq!(listed[0].detail, "2016");
        assert_eq!(listed[1].detail, "Pink Floyd · Animals");
        for row in &listed {
            assert!(row.playable);
            assert!(!row.title.contains("play-secret") && !row.detail.contains("media.invalid"));
        }

        // Open video stream with resume position and Authorization header.
        harness.playback.borrow_mut().push_back(Ok(direct(
            "https://media.invalid/jf/Videos/film-1/stream?Static=true&MediaSourceId=src1",
            "mkv",
        )));
        let Reply::Play(video_stream) = send(&mut session, &mut store, &Request::Open(0)) else {
            panic!("EXPECTED_PLAY: opening playable movie should return Stream");
        };
        assert_eq!(video_stream.title, "Arrival");
        assert_eq!(video_stream.release_year, Some(2016));
        let logo = video_stream.title_artwork().expect("movie logo");
        assert_eq!(logo["origin"], "https://media.invalid/jf/");
        assert_eq!(
            logo["logo"],
            "https://media.invalid/jf/Items/film-1/Images/Logo"
        );
        assert_eq!(logo["header"], video_stream.header);
        assert_eq!(logo["value"], video_stream.value);
        assert_eq!(
            video_stream.url,
            "https://media.invalid/jf/Videos/film-1/stream?Static=true&MediaSourceId=src1"
        );
        assert_eq!(video_stream.header, "Authorization");
        assert!(video_stream.value.ends_with(r#"Token="play-secret""#));
        assert_eq!(video_stream.position, 45_250);
        assert!(!video_stream.music);
        assert_eq!(
            session.active_media(),
            Some(&ActiveMedia {
                id: "film-1".parse().expect("id"),
                music: false,
                audio: Box::default(),
                subtitles: Box::default(),
                duration: Some(Duration::from_mins(116)),
            })
        );

        // Unavailable playback error retains collection and previous active media handle.
        harness
            .playback
            .borrow_mut()
            .push_back(Err(SourceError::Unavailable));
        assert!(matches!(
            send(&mut session, &mut store, &Request::Open(1)),
            Reply::Failed
        ));
        assert_eq!(
            session.active_media().map(ActiveMedia::id),
            Some(&"film-1".parse::<ItemId>().expect("id"))
        );

        // Open audio stream switches music transport flag and updates typed active handle.
        harness.playback.borrow_mut().push_back(Ok(direct(
            "https://media.invalid/jf/Audio/song-1/stream?Static=true&MediaSourceId=src2",
            "flac",
        )));
        let Reply::Play(audio_stream) = send(&mut session, &mut store, &Request::Open(1)) else {
            panic!("EXPECTED_PLAY: opening playable track should return music Stream");
        };
        assert_eq!(audio_stream.title, "Dogs");
        assert_eq!(audio_stream.release_year, None);
        assert!(audio_stream.title_artwork().is_none());
        assert_eq!(audio_stream.position, 0);
        assert!(audio_stream.music);
        assert_eq!(
            session.active_media(),
            Some(&ActiveMedia {
                id: "song-1".parse().expect("id"),
                music: true,
                audio: Box::default(),
                subtitles: Box::default(),
                duration: Some(Duration::from_secs(1024)),
            })
        );
        assert_eq!(harness.remaining(), 0);
    }

    /// spec: docs/specs/tv-library.spec.md#timeline
    /// spec: docs/specs/jellyfin-source.spec.md#playback-reports
    #[test]
    fn reports_reach_only_the_active_title_and_stop_clears_it_even_on_failure() {
        let (_dir, mut store, mut session, harness) = connected_session(
            "report",
            "device-r",
            "report-secret",
            vec![
                item("film-1", "Arrival", Kind::Movie),
                item("song-1", "Dogs", Kind::Audio),
            ],
        );
        assert!(!session.report(PlaybackState::Playing, 1, 2, "s1"));
        assert_eq!(harness.calls().len(), 2);

        let open = |session: &mut Core<FakeBackend>, store: &mut ProfileStore, index| {
            harness
                .playback
                .borrow_mut()
                .push_back(Ok(direct("https://media.invalid/jf/stream", "mkv")));
            assert!(matches!(
                send(session, store, &Request::Open(index)),
                Reply::Play(_)
            ));
        };
        open(&mut session, &mut store, 0);
        harness.report.borrow_mut().extend([
            Ok(()),
            Err(SourceError::Transport),
            Err(SourceError::Http(503)),
        ]);
        assert!(session.report(PlaybackState::Playing, 1_500, 8_000, "s1"));
        assert!(!session.report(PlaybackState::Paused, 2_000, 8_000, "s1"));
        assert!(session.active_media().is_some());
        assert!(!session.report(PlaybackState::Stopped, 2_500, 8_000, "s1"));
        assert_eq!(session.active_media(), None);
        assert!(!session.report(PlaybackState::Playing, 3_000, 8_000, "s1"));

        open(&mut session, &mut store, 1);
        harness.report.borrow_mut().push_back(Ok(()));
        assert!(session.report(PlaybackState::Playing, 10, 0, "s2"));
        assert_eq!(
            session.active_media().map(ActiveMedia::id),
            Some(&"song-1".parse::<ItemId>().expect("id"))
        );

        let reports: Vec<_> = harness
            .calls()
            .into_iter()
            .filter_map(|call| match call {
                Call::Report(timeline, state, position, duration, id) => {
                    Some((timeline, state, position, duration, id))
                }
                Call::Initiate(..)
                | Call::Poll(_)
                | Call::Restore(..)
                | Call::Libraries
                | Call::Children(..)
                | Call::Search(..)
                | Call::Shelf(..)
                | Call::Playback(_) => None,
            })
            .collect();
        assert_eq!(reports.len(), 4);
        assert!(reports[..3].iter().all(|r| r.0.contains("film-1")));
        assert!(reports[3].0.contains("song-1"));
        assert_eq!(
            (
                reports[0].1,
                reports[0].2,
                reports[0].3,
                reports[0].4.as_str()
            ),
            (
                PlaybackState::Playing,
                Duration::from_millis(1_500),
                Duration::from_secs(8),
                "s1"
            )
        );
        assert_eq!(reports[2].1, PlaybackState::Stopped);
        assert!(!format!("{session:?}{reports:?}").contains("report-secret"));
        assert_eq!(harness.remaining(), 0);
    }

    /// spec: docs/specs/tv-library.spec.md#sessions
    /// spec: docs/specs/profile-store.spec.md#provider-grants
    #[test]
    fn forget_removes_only_active_profile_jellyfin_grant_and_clears_active_media() {
        let dir = TempDir::new("forget-isolation");
        let mut store = ProfileStore::open(dir.path()).expect("open store");
        let profile_a = store.create("Profile A").expect("profile A").id;
        let profile_b = store.create("Profile B").expect("profile B").id;

        let jf_a = jf_grant("https://a.invalid", "user-a", "tok-a");
        let jf_b = jf_grant("https://b.invalid", "user-b", "tok-b");
        let plex_a = Grant::Plex {
            account_token: Secret("plex-a".to_owned()),
            machine_id: Some(MachineId("machine-a".to_owned())),
        };
        store.save_grant(profile_a, &jf_a).expect("save jf A");
        store.save_grant(profile_a, &plex_a).expect("save plex A");
        store.save_grant(profile_b, &jf_b).expect("save jf B");

        let (mut session_a, harness_a) = fake_session(profile_a, "dev-a");
        harness_a
            .restore
            .borrow_mut()
            .push_back(Ok(FakeClient::new(&harness_a, "user-a", "tok-a")));
        harness_a
            .libraries
            .borrow_mut()
            .push_back(Ok(vec![item("m1", "Movie A", Kind::Movie)]));
        harness_a.playback.borrow_mut().push_back(Ok(direct(
            "https://a.invalid/Videos/m1/stream?Static=true&MediaSourceId=s1",
            "mp4",
        )));
        assert!(matches!(
            send(&mut session_a, &mut store, &Request::Restore),
            Reply::Page(_, false, 0)
        ));
        assert!(matches!(
            send(&mut session_a, &mut store, &Request::Open(0)),
            Reply::Play(_)
        ));
        assert!(session_a.active_media().is_some());

        assert!(matches!(
            send(&mut session_a, &mut store, &Request::Forget),
            Reply::Connect
        ));
        assert_eq!(session_a.active_media(), None);
        assert_eq!(
            store.load_grant(profile_a, Provider::Jellyfin).expect("A"),
            None
        );
        assert_eq!(
            store.load_grant(profile_a, Provider::Plex).expect("A plex"),
            Some(plex_a)
        );
        assert_eq!(
            store
                .load_grant(profile_b, Provider::Jellyfin)
                .expect("B jf"),
            Some(jf_b)
        );
        assert_eq!(harness_a.remaining(), 0);
    }

    /// spec: docs/specs/tv-library.spec.md#sessions
    /// spec: docs/specs/profile-store.spec.md#provider-grants
    #[test]
    fn revocation_removes_only_jellyfin_while_transient_errors_retain_grant() {
        let dir = TempDir::new("revocation-isolation");
        let mut store = ProfileStore::open(dir.path()).expect("open store");
        let profile_b = store.create("Profile B").expect("profile B").id;

        let jf_b = jf_grant("https://b.invalid", "user-b", "tok-b");
        let plex_b = Grant::Plex {
            account_token: Secret("plex-b".to_owned()),
            machine_id: None,
        };
        store.save_grant(profile_b, &jf_b).expect("save jf B");
        store.save_grant(profile_b, &plex_b).expect("save plex B");

        let (mut session_b, harness_b) = fake_session(profile_b, "dev-b");
        harness_b
            .restore
            .borrow_mut()
            .push_back(Ok(FakeClient::new(&harness_b, "user-b", "tok-b")));
        harness_b
            .libraries
            .borrow_mut()
            .push_back(Err(SourceError::Transport));
        harness_b
            .libraries
            .borrow_mut()
            .push_back(Err(SourceError::Unauthorized));

        assert!(matches!(
            send(&mut session_b, &mut store, &Request::Restore),
            Reply::Failed
        ));
        assert_eq!(
            store
                .load_grant(profile_b, Provider::Jellyfin)
                .expect("retained"),
            Some(jf_b)
        );
        assert!(matches!(
            send(&mut session_b, &mut store, &Request::Root),
            Reply::Connect
        ));
        assert_eq!(
            store
                .load_grant(profile_b, Provider::Jellyfin)
                .expect("revoked"),
            None
        );
        assert_eq!(
            store
                .load_grant(profile_b, Provider::Plex)
                .expect("B plex untouched"),
            Some(plex_b)
        );
        assert_eq!(harness_b.remaining(), 0);
    }

    /// spec: docs/specs/tv-library.spec.md#sessions
    /// spec: docs/specs/jellyfin-source.spec.md#session
    #[test]
    fn public_session_validates_origins_and_isolates_store_without_network() {
        let (_dir, mut store, owner) = store_with_profile("live-surface", "Guest");
        let mut session = Jellyfin::new(owner, "device-guest".to_owned());

        assert_eq!(session.active_media(), None);
        assert!(matches!(
            session.request(&mut store, Request::Restore),
            Reply::Connect
        ));
        for bad_origin in [
            "ftp://media.invalid",
            "https://user:pass@media.invalid",
            "https://media.invalid?query=1",
            "https://media.invalid\\path",
            "https://media.invalid\r\n",
        ] {
            assert!(matches!(
                session.request(&mut store, Request::Pair(bad_origin)),
                Reply::Failed
            ));
        }
        assert!(matches!(
            session.request(&mut store, Request::Server(0)),
            Reply::Connect
        ));
        assert!(matches!(
            session.request(&mut store, Request::Cancel),
            Reply::Connect
        ));
        assert!(matches!(
            session.request(&mut store, Request::Back),
            Reply::Exit
        ));
        assert!(matches!(
            session.request(&mut store, Request::Forget),
            Reply::Connect
        ));
        assert_eq!(format!("{session:?}"), "Jellyfin { .. }");
    }
}
