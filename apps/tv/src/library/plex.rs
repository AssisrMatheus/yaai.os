//! One profile's blocking Plex worker. Only a persisted grant can enter discovery.
//! A failed fetch leaves the current collection and its next offset available for retry.
//! spec: docs/specs/tv-library.spec.md

#[cfg(any(target_os = "android", test))]
use super::catalog::{self, Info, Target};
use super::{Reply, Request, Row, Session, Shelf, Stream};
use yaai_plex_source::{
    AccountToken, ClientIdentity, DirectPlay, HttpTransport, Item, ItemKey, ItemKind, Library,
    LibraryKey, LibraryKind, Page, PinCode, PinOutcome, PlexAccount, PlexError, PlexServer,
    PlexServerClient, Transport,
};
use yaai_profile_store::{
    ProfileStore,
    grants::{Grant, MachineId, Provider, Secret},
};
use yaai_services::queue::ProfileId;

/// Keep search to one full Plex page per hub.
const SEARCH_LIMIT: u32 = 50;

/// A worker-bound Plex session. Its diagnostics never expose account or player data.
// spec: docs/specs/tv-library.spec.md#sessions
pub struct Plex {
    /// Verified section handles belonging to the current viewer.
    #[cfg(any(target_os = "android", test))]
    roots: Vec<(String, Target)>,
    /// Immutable owner, also needed to forget an account if initialization fails.
    owner: ProfileId,
    /// The identity or TLS client may fail to initialize.
    worker: Result<Worker<HttpTransport>, PlexError>,
}

impl std::fmt::Debug for Plex {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Plex([redacted])")
    }
}

impl Plex {
    /// spec: docs/specs/tv-library.spec.md#browse
    #[cfg(target_os = "android")]
    pub(super) fn heading(&self) -> Option<&str> {
        self.worker
            .as_ref()
            .ok()?
            .browser()?
            .pages
            .last()?
            .heading
            .as_deref()
    }

    /// Resolve the current item on its authenticated server only.
    /// spec: docs/specs/tv-library.spec.md#browse
    #[cfg(target_os = "android")]
    pub(super) fn artwork(&self, index: usize, primary: bool) -> Option<serde_json::Value> {
        let browser = self.worker.as_ref().ok()?.browser()?;
        let page = browser.pages.last()?;
        let Entry::Media(item) = page.entries.get(index)? else {
            return None;
        };
        if page.folder(index).is_some() {
            let origin = browser.client.connection().as_str();
            let images = item.playback_group.as_ref().map(|id| {
                let base = format!(
                    "{}/library/metadata/{}",
                    origin.trim_end_matches('/'),
                    id.as_str()
                );
                (format!("{base}/art"), format!("{base}/thumb"))
            });
            return Some(super::mixed::show_artwork(
                origin,
                browser.client.token().header(),
                images,
            ));
        }
        let details = super::description(
            item.summary.as_deref(),
            item.duration,
            item.resume,
            playable(item.kind),
        );
        let landscape = !primary
            && matches!(
                item.kind,
                ItemKind::Movie | ItemKind::Show | ItemKind::Other
            );
        let (first, fallback) = if landscape {
            (item.art.as_ref(), item.thumb.as_ref())
        } else {
            (item.thumb.as_ref(), item.art.as_ref())
        };
        let image = first.or(fallback);
        Some(super::artwork_plan(
            &details,
            browser.client.connection().as_str(),
            browser.client.token().header(),
            image.map(AsRef::as_ref),
            fallback.map(AsRef::as_ref),
            item.logo.as_ref().map(AsRef::as_ref),
        ))
    }

    /// Resolve timed lines only on the current music session and its verified server.
    /// spec: docs/specs/tv-library.spec.md#lyrics
    #[cfg(target_os = "android")]
    pub(super) fn timed_lyrics(&self) -> Option<yaai_player::lyrics::Lyrics> {
        use yaai_player::lyrics::{Lyrics, TimedLine};
        let browser = self.worker.as_ref().ok()?.browser()?;
        if browser.video {
            return None;
        }
        let lines = browser.client.timed_lyrics(browser.active.as_ref()?).ok()?;
        Lyrics::from_timed(lines.into_iter().map(|(ms, text)| TimedLine {
            start: std::time::Duration::from_millis(ms),
            text,
            words: Vec::new(),
        }))
        .ok()
    }

    /// The opaque title key, display title and music flag of a playable row in the current collection.
    // spec: docs/specs/tv-library.spec.md#queue
    #[must_use]
    pub fn queue_item(&self, index: usize) -> Option<(String, String, bool)> {
        self.worker.as_ref().ok()?.browser()?.queue_item(index)
    }

    /// spec: docs/specs/tv-library.spec.md#unified-library
    #[cfg(target_os = "android")]
    pub(super) fn set_watched(&self, index: usize, watched: bool) -> Option<()> {
        let browser = self.worker.as_ref().ok()?.browser()?;
        let page = browser.pages.last()?;
        if page.folder(index).is_some() {
            return None;
        }
        let Entry::Media(item) = page.entries.get(index)? else {
            return None;
        };
        browser.client.set_watched(item, watched).ok()
    }

    /// Exact playing title for matching a direct start to a saved occurrence.
    /// spec: docs/specs/tv-library.spec.md#queue
    #[cfg(target_os = "android")]
    pub(super) fn playing_key(&self) -> Option<&str> {
        Some(
            self.worker
                .as_ref()
                .ok()?
                .browser()?
                .active
                .as_ref()?
                .as_str(),
        )
    }

    /// spec: docs/specs/tv-library.spec.md#queue
    #[cfg(target_os = "android")]
    pub(super) fn neighbors(&self) -> Option<super::siblings::Neighbors> {
        let browser = self.worker.as_ref().ok()?.browser()?;
        let key = browser.active.as_ref()?;
        let (item, _) = browser.client.play_item(key).ok()?;
        let items = browser
            .client
            .playback_order(&item)
            .ok()?
            .into_iter()
            .map(|row| super::siblings::Sibling {
                key: row.key.as_str().to_owned(),
                title: row.title,
                kind: yaai_services::queue::MediaKind::Video,
            })
            .collect();
        super::siblings::Neighbors::new(items, key.as_str())
    }

    /// Read siblings from the active account without replacing its navigation stack.
    /// spec: docs/specs/tv-library.spec.md#queue
    #[cfg(target_os = "android")]
    pub(super) fn siblings(&self) -> Option<Vec<super::siblings::Sibling>> {
        use yaai_services::queue::MediaKind;
        let browser = self.worker.as_ref().ok()?.browser()?;
        let key = browser.active.as_ref()?;
        let (item, _) = browser.client.play_item(key).ok()?;
        let Some(parent) = item.playback_parent else {
            return Some(Vec::new());
        };
        let page = browser.client.children(&parent, 0).ok()?;
        let rows = page
            .items
            .into_iter()
            .filter(|row| {
                row.kind == item.kind && row.playback_parent.as_ref().is_none_or(|id| id == &parent)
            })
            .map(|row| super::siblings::Sibling {
                key: row.key.as_str().to_owned(),
                title: row.title,
                kind: if row.kind == ItemKind::Track {
                    MediaKind::Music
                } else {
                    MediaKind::Video
                },
            })
            .collect();
        Some(super::siblings::ordered(key.as_str(), rows))
    }

    /// Resolve a thumbnail from the connected machine without restoring or changing the session.
    /// spec: docs/specs/tv-library.spec.md#queue
    #[cfg(target_os = "android")]
    pub(super) fn queue_artwork(
        &self,
        key: &str,
        kind: yaai_services::queue::MediaKind,
    ) -> Option<serde_json::Value> {
        self.worker
            .as_ref()
            .ok()?
            .browser()?
            .queue_artwork(key, kind)
    }

    /// Open a saved title by key on the connected server, leaving the browse stack unchanged.
    // spec: docs/specs/tv-library.spec.md#queue
    pub fn queue_play(&mut self, key: &str) -> Reply {
        self.worker
            .as_mut()
            .ok()
            .and_then(Worker::browser_mut)
            .map_or(Reply::Failed, |browser| browser.queue_play(key))
    }

    /// spec: docs/specs/tv-library.spec.md#queue
    #[cfg(target_os = "android")]
    pub(super) fn step(&mut self, key: &str, clock: Option<super::FinalClock>) -> Reply {
        self.worker
            .as_mut()
            .ok()
            .and_then(Worker::browser_mut)
            .map_or(Reply::Failed, |browser| browser.step(key, clock))
    }

    /// Resolve on the same verified server as the active stream.
    /// spec: docs/specs/tv-library.spec.md#plex-video-compatibility
    #[cfg(target_os = "android")]
    pub(super) fn delivery(
        &mut self,
        mode: &str,
        job: &str,
        file: Option<&str>,
    ) -> Option<serde_json::Value> {
        let browser = self.worker.as_mut().ok()?.browser_mut()?;
        match browser.delivery(mode, job, file) {
            Ok(url) => Some(serde_json::json!({"kind":"delivery","video":url})),
            Err(PlexError::NoAlternative) => Some(serde_json::json!({"kind":"incompatible"})),
            Err(_) => None,
        }
    }

    /// Cancel even an attempt that never started reporting progress.
    /// spec: docs/specs/tv-library.spec.md#plex-video-compatibility
    #[cfg(target_os = "android")]
    pub(super) fn cancel_job(&mut self) {
        if let Some(browser) = self.worker.as_mut().ok().and_then(Worker::browser_mut) {
            browser.retire();
        }
    }

    /// Only a successful direct open sets the active server key.
    // spec: docs/specs/tv-library.spec.md#timeline
    #[cfg(target_os = "android")]
    pub(super) fn report(
        &mut self,
        state: yaai_plex_source::PlaybackState,
        position: u64,
        duration: u64,
        session: &str,
    ) -> bool {
        self.worker
            .as_mut()
            .is_ok_and(|worker| worker.report(state, position, duration, session))
    }
}

#[cfg(any(test, target_os = "android"))]
impl<T: Transport + Clone> Worker<T> {
    /// Stop invalidates the active key even if the server misses the final write.
    fn report(
        &mut self,
        state: yaai_plex_source::PlaybackState,
        position: u64,
        duration: u64,
        session: &str,
    ) -> bool {
        use std::time::Duration;
        let State::Ready(browser) = &mut self.state else {
            return false;
        };
        let Some(item) = &browser.active else {
            return false;
        };
        let sent = browser
            .client
            .report_progress(
                item,
                state,
                Duration::from_millis(position),
                Duration::from_millis(duration),
                browser.job.as_deref().unwrap_or(session),
            )
            .is_ok();
        if state == yaai_plex_source::PlaybackState::Stopped {
            browser.retire();
        }
        sent
    }
}

/// spec: docs/specs/tv-library.spec.md#unified-library
#[cfg(any(target_os = "android", test))]
impl catalog::Source for Plex {
    fn roots(&self) -> &[(String, Target)] {
        &self.roots
    }

    fn refresh(&mut self, rows: Vec<Row>) {
        let collections = self
            .worker
            .as_ref()
            .ok()
            .and_then(Worker::browser)
            .is_some_and(|browser| {
                browser
                    .client
                    .collections(0)
                    .is_ok_and(|page| !page.items.is_empty())
            });
        self.roots = catalog::roots(rows, collections);
    }

    fn folder(
        &mut self,
        _store: &mut ProfileStore,
        target: Target,
        shuffle: Option<&std::sync::atomic::AtomicBool>,
    ) -> Reply {
        let Some(browser) = self.worker.as_mut().ok().and_then(Worker::browser_mut) else {
            return Reply::Connect;
        };
        let folder = match target {
            Target::Section(key) => Folder::Section(key),
            Target::Media(key) => Folder::Children(key),
            Target::Members(key) => Folder::Members(key),
            Target::Collections => Folder::Collections,
            Target::PlexEpisodes(key) => {
                let Ok(items) = browser.client.series_episodes(&key) else {
                    return Reply::Failed;
                };
                browser.pages = vec![Collection::items(items)];
                return browser.current();
            }
            Target::Children(_) | Target::JellyfinEpisodes(_) => return Reply::Failed,
        };
        if let Some(stop) = shuffle {
            let result = folder.shuffle_members(&browser.client, stop);
            let items = match result {
                Ok(Some(items)) => items,
                Ok(None) => return Reply::Exit,
                Err(_) => return Reply::Failed,
            };
            browser.pages = vec![Collection::items(items)];
            return browser.current();
        }
        let Ok(page) = folder.fetch(&browser.client, 0) else {
            return Reply::Failed;
        };
        let mut view = Collection::items(page.items);
        view.next = page.next_offset.map(|offset| (folder, offset));
        browser.pages = vec![view];
        browser.current()
    }
}

impl Session for Plex {
    fn library_key(&self, index: usize) -> Option<&str> {
        let browser = self.worker.as_ref().ok()?.browser()?;
        let Entry::Section(section) = browser.pages.last()?.entries.get(index)? else {
            return None;
        };
        Some(section.key.as_str())
    }

    fn retain_current(&mut self) {
        if let Ok(worker) = &mut self.worker
            && let Some(browser) = worker.browser_mut()
            && let Some(page) = browser.pages.pop()
        {
            browser.pages.clear();
            browser.pages.push(page);
        }
    }

    fn connected(&self) -> bool {
        self.worker
            .as_ref()
            .is_ok_and(|worker| matches!(worker.state, State::Ready(_)))
    }
    fn new(owner: ProfileId, device: String) -> Self {
        let worker = HttpTransport::new()
            .map_err(PlexError::from)
            .and_then(|transport| Worker::new(&device, transport));
        Self {
            #[cfg(any(target_os = "android", test))]
            roots: Vec::new(),
            owner,
            worker,
        }
    }

    fn request(&mut self, store: &mut ProfileStore, request: Request<'_>) -> Reply {
        #[cfg(any(target_os = "android", test))]
        if matches!(
            request,
            Request::Forget | Request::Restore | Request::Pair(_) | Request::Server(_)
        ) {
            self.roots.clear();
        }
        match &mut self.worker {
            Ok(worker) => worker.request(store, self.owner, &request),
            Err(_) if matches!(request, Request::Forget) => forget(store, self.owner),
            Err(_) => Reply::Failed,
        }
    }
}

/// Remove just the profile's Plex grant.
fn forget(store: &mut ProfileStore, owner: ProfileId) -> Reply {
    store
        .remove_grant(owner, Provider::Plex)
        .map_or(Reply::Failed, |()| Reply::Connect)
}

/// Protocol state for the lifetime of one device identity.
struct Worker<T> {
    /// Shared identity for the account and its servers.
    identity: ClientIdentity,
    /// Shared connection pool.
    transport: T,
    /// Current authentication stage.
    state: State<T>,
}

/// Only an authenticated server owns a navigation stack.
enum State<T> {
    /// No outstanding requests.
    Idle,
    /// Awaiting authorization.
    Pairing(PinCode),
    /// Retain the grant until saved or explicitly forgotten.
    Saving(Grant),
    /// Authorization succeeded, but discovery may need another attempt.
    Discovering,
    /// The server index is meaningful only within these results.
    Choosing(AccountToken, Vec<PlexServer>),
    /// Connected to the verified machine.
    Ready(Box<Browser<T>>),
}

impl<T: Transport + Clone> Worker<T> {
    /// Validate the device identity before starting any requests.
    fn new(device: &str, transport: T) -> Result<Self, PlexError> {
        Ok(Self {
            identity: ClientIdentity::new(
                "yaai.os",
                env!("CARGO_PKG_VERSION"),
                device,
                "TV",
                "Android",
            )?,
            transport,
            state: State::Idle,
        })
    }

    /// Dispatch only actions valid in the current authentication stage.
    // spec: docs/specs/tv-library.spec.md#sessions
    fn request(
        &mut self,
        store: &mut ProfileStore,
        owner: ProfileId,
        request: &Request<'_>,
    ) -> Reply {
        if matches!(
            request,
            Request::Forget | Request::Restore | Request::Pair(_)
        ) && let Some(browser) = self.browser_mut()
        {
            browser.retire();
        }
        if matches!(request, Request::Forget) {
            self.state = State::Idle;
            return forget(store, owner);
        }
        if matches!(request, Request::Cancel)
            && !matches!(self.state, State::Pairing(_) | State::Idle)
        {
            return Reply::Exit;
        }
        if let State::Saving(grant) = &self.state {
            if matches!(request, Request::Back) {
                return Reply::Exit;
            }
            if !matches!(
                request,
                Request::RetrySave | Request::Restore | Request::Pair(_)
            ) || store.save_grant(owner, grant).is_err()
            {
                return Reply::Storage;
            }
            self.state = State::Idle;
            return self.restore(store, owner);
        }
        match request {
            Request::Restore | Request::RetrySave => self.restore(store, owner),
            Request::Pair(_) => {
                self.state = State::Idle;
                let Ok(pin) = self.account().start_pin() else {
                    return Reply::Failed;
                };
                let code = pin.code.clone();
                self.state = State::Pairing(pin);
                Reply::Code(code)
            }
            Request::Cancel | Request::Forget => {
                self.state = State::Idle;
                Reply::Connect
            }
            Request::Poll(_) if matches!(self.state, State::Discovering) => {
                self.restore(store, owner)
            }
            Request::Poll(current) => self.poll(store, owner, *current),
            Request::Server(index) => self.choose(store, owner, *index),
            Request::Back
            | Request::Root
            | Request::Search(_)
            | Request::Collection(_)
            | Request::CatalogHome(_)
            | Request::More
            | Request::Open(_) => {
                let State::Ready(browser) = &mut self.state else {
                    return if matches!(request, Request::Back) {
                        Reply::Exit
                    } else {
                        Reply::Failed
                    };
                };
                match browser.browse(request) {
                    Err(PlexError::Unauthorized) if matches!(request, Request::More) => {
                        Reply::Connect
                    }
                    result => result.unwrap_or(Reply::Failed),
                }
            }
        }
    }

    /// The connected server's browser.
    fn browser(&self) -> Option<&Browser<T>> {
        let State::Ready(browser) = &self.state else {
            return None;
        };
        Some(browser)
    }

    /// The connected server's browser, for playback.
    fn browser_mut(&mut self) -> Option<&mut Browser<T>> {
        let State::Ready(browser) = &mut self.state else {
            return None;
        };
        Some(browser)
    }

    /// Keep account traffic separate from the selected server.
    fn account(&self) -> PlexAccount<&T> {
        PlexAccount::new(self.identity.clone(), &self.transport)
    }

    /// Poll once. A transport failure leaves the challenge retryable.
    fn poll(
        &mut self,
        store: &mut ProfileStore,
        owner: ProfileId,
        current: &dyn Fn() -> bool,
    ) -> Reply {
        let State::Pairing(pin) = &self.state else {
            return Reply::Failed;
        };
        match self.account().poll_pin(pin) {
            Ok(PinOutcome::Pending) => Reply::Pending,
            Ok(PinOutcome::Expired) | Err(PlexError::Unauthorized) => {
                self.state = State::Idle;
                Reply::Expired
            }
            Err(_) => Reply::Failed,
            Ok(PinOutcome::Authorized(token)) => {
                if !current() {
                    self.state = State::Idle;
                    return Reply::Connect;
                }
                let grant = grant_for(&token, None);
                if store.save_grant(owner, &grant).is_err() {
                    self.state = State::Saving(grant);
                    return Reply::Storage;
                }
                self.state = State::Discovering;
                self.discover(store, owner, token, None)
            }
        }
    }

    /// Never reuse a server token or connection after restore.
    fn restore(&mut self, store: &mut ProfileStore, owner: ProfileId) -> Reply {
        match store.load_grant(owner, Provider::Plex) {
            Ok(None) => {
                self.state = State::Idle;
                Reply::Connect
            }
            Ok(Some(Grant::Plex {
                account_token,
                machine_id,
            })) => {
                let Ok(token) = AccountToken::new(&account_token.0) else {
                    return Reply::Failed;
                };
                self.discover(store, owner, token, machine_id.as_ref())
            }
            Ok(Some(Grant::YouTube { .. } | Grant::Twitch { .. } | Grant::Jellyfin { .. }))
            | Err(_) => Reply::Failed,
        }
    }

    /// Only account rejection invalidates a durable grant. A server may simply be offline.
    fn discover(
        &mut self,
        store: &mut ProfileStore,
        owner: ProfileId,
        token: AccountToken,
        machine: Option<&MachineId>,
    ) -> Reply {
        let servers = match self.account().servers(&token) {
            Ok(servers) => servers,
            Err(PlexError::Unauthorized) => {
                self.state = State::Idle;
                return forget(store, owner);
            }
            Err(_) => return Reply::Failed,
        };
        if let Some(id) = machine
            && let Some(server) = servers.iter().find(|s| s.machine_id == id.0)
        {
            match self.connect(server) {
                Ok(browser) => return self.enter(browser),
                Err(_) if matches!(self.state, State::Ready(_)) => return Reply::Failed,
                Err(_) => {}
            }
        }
        let names = servers.iter().map(|s| s.name.clone()).collect();
        self.state = State::Choosing(token, servers);
        Reply::Servers(names)
    }

    /// Verify the requested machine before persisting the selection.
    fn choose(&mut self, store: &mut ProfileStore, owner: ProfileId, index: usize) -> Reply {
        let State::Choosing(token, servers) = &self.state else {
            return Reply::Failed;
        };
        let Some(server) = servers.get(index) else {
            return Reply::Failed;
        };
        let Ok(browser) = self.connect(server) else {
            return Reply::Failed;
        };
        let grant = grant_for(token, Some(MachineId(server.machine_id.clone())));
        if store.save_grant(owner, &grant).is_err() {
            self.state = State::Saving(grant);
            return Reply::Storage;
        }
        self.enter(browser)
    }

    /// Build the new root separately, so children never outlive their server.
    fn connect(&self, server: &PlexServer) -> Result<Browser<T>, PlexError> {
        let client =
            PlexServerClient::select(self.identity.clone(), self.transport.clone(), server)?;
        let root = Collection::libraries(client.libraries()?);
        Ok(Browser {
            client,
            pages: vec![root],
            active: None,
            job: None,
            video: false,
        })
    }

    /// Publish the prepared root after the choice is durable.
    fn enter(&mut self, browser: Browser<T>) -> Reply {
        let reply = browser.current();
        self.state = State::Ready(Box::new(browser));
        reply
    }
}

/// Only the account credential and the chosen machine are durable.
fn grant_for(token: &AccountToken, machine_id: Option<MachineId>) -> Grant {
    Grant::Plex {
        account_token: Secret(token.expose().to_owned()),
        machine_id,
    }
}

/// An ordered collection retains its cursor and selected row across descent.
struct Collection {
    /// Default Home folder and shelf mappings for this collection.
    mixed: Option<super::mixed::Mixed<Item>>,
    /// Entered folder name, absent on independent top-level queries.
    heading: Option<String>,
    /// Typed source rows, never presentation indexes alone.
    entries: Vec<Entry>,
    /// Next source offset and the collection to which it belongs.
    next: Option<(Folder, u32)>,
    /// Selected row when restoring this collection.
    focus: usize,
}

/// A row is either a library section or a catalogue item.
enum Entry {
    /// A library root.
    Section(Library),
    /// A media item or collection.
    Media(Box<Item>),
}

/// Only these collections have a continuation.
enum Folder {
    /// All collections on this server.
    #[cfg(any(target_os = "android", test))]
    Collections,
    /// One collection's paged members.
    Members(ItemKey),
    /// Paged discovery, independent of the current section.
    Discovery(Shelf),
    /// All titles in one section.
    Section(LibraryKey),
    /// Children of one item.
    Children(ItemKey),
}

impl Folder {
    /// Preserve the distinct Plex routes for collection members and ordinary children.
    /// spec: docs/specs/tv-library.spec.md#queue
    #[cfg(any(target_os = "android", test))]
    fn shuffle_members(
        &self,
        client: &PlexServerClient<impl Transport>,
        stop: &std::sync::atomic::AtomicBool,
    ) -> Result<Option<Vec<Item>>, PlexError> {
        catalog::shuffle_members(
            self,
            stop,
            |branch, offset| {
                let page = branch.fetch(client, offset.unwrap_or(0))?;
                Ok((page.items, page.next_offset))
            },
            |item| {
                let child = if playable(item.kind) {
                    None
                } else if item.collection {
                    Some(Self::Members(item.key.clone()))
                } else if item.kind == ItemKind::Other {
                    return None;
                } else {
                    Some(Self::Children(item.key.clone()))
                };
                Some((item.key.as_str().to_owned(), child))
            },
        )
    }

    /// Fetch one page using the adapter's raw offset.
    fn fetch(
        &self,
        client: &PlexServerClient<impl Transport>,
        offset: u32,
    ) -> Result<Page, PlexError> {
        match self {
            #[cfg(any(target_os = "android", test))]
            Self::Collections => client.collections(offset),
            Self::Members(key) => client.collection_members(key, offset),
            Self::Discovery(Shelf::Recent) => client.recent(offset),
            Self::Discovery(Shelf::Music) => client.music(offset),
            Self::Discovery(Shelf::Watched) => client.watched(offset),
            Self::Discovery(Shelf::Resume | Shelf::Mixed) => {
                Err(PlexError::Malformed("unpaged discovery"))
            }
            Self::Section(key) => client.library_page(key, offset),
            Self::Children(key) => client.children(key, offset),
        }
    }
}

impl Collection {
    /// A local recently added series, never a guessed provider identifier.
    fn folder(&self, index: usize) -> Option<&super::mixed::Series<Item>> {
        self.mixed.as_ref()?.folders.get(&index)
    }

    /// Libraries form a single page.
    fn libraries(libraries: Vec<Library>) -> Self {
        Self {
            mixed: None,
            heading: None,
            entries: libraries.into_iter().map(Entry::Section).collect(),
            next: None,
            focus: 0,
        }
    }

    /// Search and resume results have no cursor.
    fn items(items: Vec<Item>) -> Self {
        Self {
            mixed: None,
            heading: None,
            entries: items.into_iter().map(Entry::from).collect(),
            next: None,
            focus: 0,
        }
    }

    /// Project the entire collection without exposing keys, credentials or URLs.
    fn reply(&self) -> Reply {
        let mut rows: Vec<_> = self.entries.iter().map(Row::from).collect();
        if let Some(mixed) = &self.mixed {
            mixed.annotate(&mut rows);
        }
        Reply::Page(rows, self.next.is_some(), self.focus)
    }
}

impl From<Item> for Entry {
    fn from(item: Item) -> Self {
        Self::Media(Box::new(item))
    }
}

/// Only these kinds may open the native player.
fn playable(kind: ItemKind) -> bool {
    matches!(kind, ItemKind::Movie | ItemKind::Episode | ItemKind::Track)
}

/// Keep item-level release evidence separate from server-local playback keys.
/// spec: docs/specs/tv-library.spec.md#search
fn candidate(item: &Item) -> Option<yaai_services::identity::Candidate> {
    use yaai_services::{
        identity::{Candidate, ExternalIds, ImdbId, Kind as Scope, TmdbId, TvdbId},
        queue::SourceId,
    };
    let kind = match item.kind {
        ItemKind::Movie => Scope::Movie,
        ItemKind::Show => Scope::Series,
        ItemKind::Episode => super::search::episode(item.parent_index, item.index, item.index_end),
        ItemKind::Season
        | ItemKind::Artist
        | ItemKind::Album
        | ItemKind::Track
        | ItemKind::Other => return None,
    };
    Some(Candidate {
        source: SourceId(1),
        title: yaai_repositories::TitleId::new(item.key.as_str()).ok()?,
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

/// Include the episode number independently of any series title.
/// spec: docs/specs/tv-library.spec.md#browse
fn detail(item: &Item) -> String {
    let mut fields = Vec::new();
    if item.kind == ItemKind::Episode
        && let Some(label) = super::episode_label(item.parent_index, item.index, item.index_end)
    {
        fields.push(label);
    }
    if let Some(parent) = item
        .grandparent_title
        .as_ref()
        .or(item.parent_title.as_ref())
    {
        fields.push(parent.clone());
    } else if let Some(year) = item.year {
        fields.push(year.to_string());
    }
    fields.join(" · ")
}

impl From<&Entry> for Row {
    fn from(entry: &Entry) -> Self {
        match entry {
            Entry::Section(section) => Self {
                #[cfg(any(target_os = "android", test))]
                info: Info {
                    target: Some(Target::Section(section.key.clone())),
                    ..Info::default()
                },
                shelf: None,
                candidate: None,
                section: Some(match section.kind {
                    LibraryKind::Movie => "movie",
                    LibraryKind::Show => "show",
                    LibraryKind::Artist => "music",
                    LibraryKind::Photo | LibraryKind::Other => "library",
                }),
                title: section.title.clone(),
                detail: String::new(),
                playable: false,
                kind: super::MediaKind::Other,
            },
            Entry::Media(item) => Self {
                #[cfg(any(target_os = "android", test))]
                info: Info {
                    collection: item.collection,
                    target: (!playable(item.kind)).then(|| {
                        if item.collection {
                            Target::Members(item.key.clone())
                        } else {
                            Target::Media(item.key.clone())
                        }
                    }),
                    series: if item.kind == ItemKind::Show {
                        Some((item.title.clone(), Target::Media(item.key.clone())))
                    } else if item.kind == ItemKind::Episode {
                        item.grandparent_title
                            .clone()
                            .zip(item.playback_group.clone().map(Target::Media))
                    } else {
                        None
                    },
                    watchable: matches!(
                        item.kind,
                        ItemKind::Movie | ItemKind::Episode | ItemKind::Season
                    ),
                    episode: item.parent_index.zip(item.index),
                    watched: item.watched,
                    season: item.index.filter(|_| item.kind == ItemKind::Season),
                    preference: catalog::preference(item.resume, item.duration, item.height),
                    summary: catalog::synopsis(item.summary.as_deref()),
                },
                shelf: None,
                section: None,
                candidate: candidate(item),
                title: item.title.clone(),
                detail: detail(item),
                playable: playable(item.kind),
                kind: match item.kind {
                    ItemKind::Movie | ItemKind::Show | ItemKind::Season => super::MediaKind::Title,
                    ItemKind::Artist | ItemKind::Album => super::MediaKind::Music,
                    ItemKind::Track => super::MediaKind::Track,
                    ItemKind::Episode | ItemKind::Other => super::MediaKind::Other,
                },
            },
        }
    }
}

/// Browsing and playback handles are scoped to one verified server.
struct Browser<T> {
    /// The selected machine and its server token.
    client: PlexServerClient<T>,
    /// Root first, current collection last.
    pages: Vec<Collection>,
    /// Last successfully resolved title for timeline reporting.
    active: Option<ItemKey>,
    /// Server job for the active delivery, never a global device selection.
    job: Option<String>,
    /// Only movie and episode opens may request video conversion.
    video: bool,
}

impl<T: Transport> Browser<T> {
    /// spec: docs/specs/tv-library.spec.md#plex-video-compatibility
    fn stop_encoding(&mut self) {
        if let Some(job) = self.job.take() {
            // * A failed stop must not let a late clock write reach the next session.
            let _ = self.client.stop_encoding(&job);
        }
    }

    /// Forget the item only when its playback session ends.
    fn retire(&mut self) {
        self.stop_encoding();
        self.active = None;
        self.video = false;
    }

    /// A rejected alternative cannot replace a working server session.
    /// spec: docs/specs/tv-library.spec.md#plex-video-compatibility
    #[cfg(any(test, target_os = "android"))]
    fn delivery(
        &mut self,
        mode: &str,
        job: &str,
        file: Option<&str>,
    ) -> Result<Option<String>, PlexError> {
        use yaai_plex_source::Delivery;
        let item = self
            .active
            .as_ref()
            .filter(|_| self.video)
            .ok_or(PlexError::NoAlternative)?;
        if self
            .job
            .as_deref()
            .is_some_and(|old| old.eq_ignore_ascii_case(job))
        {
            return Err(PlexError::InvalidInput("session"));
        }
        let mode = match mode {
            "direct" => {
                self.stop_encoding();
                return Ok(None);
            }
            "remux" => Delivery::Remux,
            "audio" => Delivery::ConvertAudio,
            "video" => Delivery::ConvertVideo,
            _ => return Err(PlexError::InvalidInput("mode")),
        };
        let url = match file {
            Some(file) => self.client.alternative_for_file(item, job, mode, file)?,
            None => self.client.alternative(item, job, mode)?,
        };
        self.stop_encoding();
        self.job = Some(job.to_owned());
        Ok(Some(url))
    }

    /// Restore the focused row or leave the source.
    fn current(&self) -> Reply {
        self.pages.last().map_or(Reply::Exit, Collection::reply)
    }

    /// Commit navigation only after all I/O for an action succeeds.
    // spec: docs/specs/tv-library.spec.md#browse
    fn browse(&mut self, request: &Request<'_>) -> Result<Reply, PlexError> {
        match request {
            Request::Root => {
                let root = Collection::libraries(self.client.libraries()?);
                self.pages = vec![root];
            }
            Request::Search(query) => self
                .pages
                .push(Collection::items(self.client.search(query, SEARCH_LIMIT)?)),
            Request::Collection(Shelf::Resume) => self
                .pages
                .push(Collection::items(self.client.continue_watching()?)),
            Request::Collection(Shelf::Mixed) | Request::CatalogHome(_) => {
                let (items, mixed) = super::mixed::load(
                    |shelf| match shelf {
                        _ if matches!(request, Request::CatalogHome(flag) if flag.load(std::sync::atomic::Ordering::Relaxed)) => {
                            Ok(Vec::new())
                        }
                        Shelf::Resume => self.client.continue_watching().map(|rows| {
                            rows.into_iter()
                                .filter(|item| playable(item.kind))
                                .collect()
                        }),
                        Shelf::Recent | Shelf::Watched | Shelf::Mixed | Shelf::Music => {
                            Folder::Discovery(shelf)
                                .fetch(&self.client, 0)
                                .map(|page| page.items)
                        }
                    },
                    |error| matches!(error, PlexError::Unauthorized),
                    |item| item.key.as_str(),
                    |item| {
                        item.grandparent_title.as_deref().filter(|title| {
                            item.kind == ItemKind::Episode && !title.trim().is_empty()
                        })
                    },
                    |item| item.playback_group.as_ref().map(ItemKey::as_str),
                    |item| (item.parent_index, item.index),
                )?;
                let mut view = Collection::items(items);
                view.mixed = Some(mixed);
                self.pages.push(view);
            }
            Request::Collection(collection) => {
                let folder = Folder::Discovery(*collection);
                let page = folder.fetch(&self.client, 0)?;
                let mut view = Collection::items(page.items);
                view.next = page.next_offset.map(|offset| (folder, offset));
                self.pages.push(view);
            }
            Request::Open(index) => return self.open(*index),
            Request::More => {
                let Some(page) = self.pages.last_mut() else {
                    return Ok(Reply::Failed);
                };
                let Some((folder, offset)) = &page.next else {
                    return Ok(Reply::Failed);
                };
                let more = folder.fetch(&self.client, *offset)?;
                page.focus = page.entries.len();
                page.entries.extend(more.items.into_iter().map(Entry::from));
                page.next = page
                    .next
                    .take()
                    .and_then(|(folder, _)| more.next_offset.map(|offset| (folder, offset)));
                if page.focus == page.entries.len() {
                    // * A raw page can contain only rejected rows. Keep focus on a visible row.
                    page.focus = page.entries.len().saturating_sub(1);
                }
            }
            Request::Back => {
                if self.pages.len() <= 1 {
                    return Ok(Reply::Exit);
                }
                drop(self.pages.pop());
            }
            Request::Restore
            | Request::Pair(_)
            | Request::Poll(_)
            | Request::Cancel
            | Request::RetrySave
            | Request::Forget
            | Request::Server(_) => return Ok(Reply::Failed),
        }
        Ok(self.current())
    }

    /// Resolve an action against the currently displayed rows only.
    fn open(&mut self, index: usize) -> Result<Reply, PlexError> {
        let Some(page) = self.pages.last_mut() else {
            return Ok(Reply::Failed);
        };
        if let Some(folder) = page.folder(index) {
            let mut child = Collection::items(folder.episodes.clone());
            child.focus = super::mixed::episode_focus(folder.episodes.iter().map(|item| {
                (
                    item.resume
                        .is_some_and(|p| !p.is_zero() && item.duration.is_none_or(|d| p < d)),
                    item.watched,
                )
            }));
            child.heading = Some(super::folder_heading(&folder.title, None));
            page.focus = index;
            self.pages.push(child);
            return Ok(self.current());
        }
        let Some(entry) = page.entries.get(index) else {
            return Ok(Reply::Failed);
        };
        let folder = match entry {
            Entry::Section(section) => Folder::Section(section.key.clone()),
            Entry::Media(item) if playable(item.kind) => {
                let stream = if item.kind == ItemKind::Track {
                    stream(&self.client, item, self.client.direct_play(&item.key)?)?
                } else {
                    let (mut fresh, plans) = self.client.play_versions(&item.key)?;
                    if fresh.kind != item.kind {
                        return Ok(Reply::Failed);
                    }
                    fresh.year = fresh.year.or(item.year);
                    fresh.logo = fresh.logo.or_else(|| item.logo.clone());
                    video_stream(&self.client, &fresh, plans)?
                };
                let key = item.key.clone();
                page.focus = index;
                self.stop_encoding();
                self.active = Some(key);
                self.video = !stream.music;
                return Ok(Reply::Play(Box::new(stream)));
            }
            Entry::Media(item) if item.collection => Folder::Members(item.key.clone()),
            Entry::Media(item) => Folder::Children(item.key.clone()),
        };
        let result = folder.fetch(&self.client, 0)?;
        page.focus = index;
        let mut child = Collection::items(result.items);
        child.heading = Some(match entry {
            Entry::Section(section) => super::folder_heading(&section.title, None),
            Entry::Media(item) => {
                let parent = match item.kind {
                    ItemKind::Season | ItemKind::Album => {
                        item.parent_title.as_deref().or(page.heading.as_deref())
                    }
                    ItemKind::Movie
                    | ItemKind::Show
                    | ItemKind::Episode
                    | ItemKind::Artist
                    | ItemKind::Track
                    | ItemKind::Other => None,
                };
                super::folder_heading(&item.title, parent)
            }
        });
        child.next = result.next_offset.map(|offset| (folder, offset));
        self.pages.push(child);
        Ok(self.current())
    }

    /// A playable row of the current collection, by position.
    fn queue_item(&self, index: usize) -> Option<(String, String, bool)> {
        let page = self.pages.last()?;
        if page.folder(index).is_some() {
            return None;
        }
        match page.entries.get(index)? {
            Entry::Media(item) if playable(item.kind) => Some((
                item.key.as_str().to_owned(),
                item.title.clone(),
                item.kind == ItemKind::Track,
            )),
            Entry::Section(_) | Entry::Media(_) => None,
        }
    }

    /// Prefer video stills or known music covers. Generate only canonical same-machine paths.
    /// spec: docs/specs/tv-library.spec.md#queue
    #[cfg(any(target_os = "android", test))]
    fn queue_artwork(
        &self,
        key: &str,
        kind: yaai_services::queue::MediaKind,
    ) -> Option<serde_json::Value> {
        let key = ItemKey::new(key).ok()?;
        let origin = self.client.connection();
        let thumb = origin
            .join(&format!("/library/metadata/{}/thumb", key.as_str()))
            .ok()?;
        let art = origin
            .join(&format!("/library/metadata/{}/art", key.as_str()))
            .ok()?;
        let known = self
            .pages
            .iter()
            .rev()
            .flat_map(|page| &page.entries)
            .find_map(|entry| match entry {
                Entry::Media(item) if item.key == key && playable(item.kind) => {
                    item.thumb.as_ref().or(item.art.as_ref()).map(AsRef::as_ref)
                }
                Entry::Section(_) | Entry::Media(_) => None,
            });
        if kind == yaai_services::queue::MediaKind::Video {
            return Some(super::artwork_plan(
                &serde_json::Value::Null,
                origin.as_str(),
                self.client.token().header(),
                Some(art.as_str()),
                known.or(Some(thumb.as_str())),
                None,
            ));
        }
        Some(super::artwork_plan(
            &serde_json::Value::Null,
            origin.as_str(),
            self.client.token().header(),
            known.or(Some(thumb.as_str())),
            Some(if known.is_some() {
                thumb.as_str()
            } else {
                art.as_str()
            }),
            None,
        ))
    }

    /// Fresh metadata decides the stream. Only a verified playable title becomes the timeline key.
    fn queue_play(&mut self, key: &str) -> Reply {
        self.step(key, None)
    }

    /// spec: docs/specs/tv-library.spec.md#timeline
    fn step(&mut self, key: &str, clock: Option<super::FinalClock>) -> Reply {
        let Ok(key) = ItemKey::new(key) else {
            return Reply::Failed;
        };
        let Ok((item, plans)) = self.client.play_versions(&key) else {
            return Reply::Failed;
        };
        if !playable(item.kind) {
            return Reply::Failed;
        }
        let Ok(stream) = video_stream(&self.client, &item, plans) else {
            return Reply::Failed;
        };
        if let (Some(previous), Some(clock)) = (&self.active, clock) {
            let _ = self.client.report_progress(
                previous,
                yaai_plex_source::PlaybackState::Stopped,
                clock.position,
                clock.duration,
                self.job.as_deref().unwrap_or(&clock.session),
            );
        }
        self.stop_encoding();
        self.video = !stream.music;
        self.active = Some(item.key);
        Reply::Play(Box::new(stream))
    }
}

/// Keep each original part's subtitle URLs and audio requirements separate.
/// spec: docs/specs/tv-library.spec.md#direct-versions
fn video_stream<T: Transport>(
    client: &PlexServerClient<T>,
    item: &Item,
    plans: Vec<(Option<u32>, DirectPlay)>,
) -> Result<Stream, PlexError> {
    use super::versions::{Version, detail};
    use yaai_plex_source::DynamicRange;
    let mut plans = plans.into_iter();
    let (height, first) = plans.next().ok_or(PlexError::NoDirectPlay)?;
    if plans.len() == 0 || item.kind == ItemKind::Track {
        return stream(client, item, first);
    }
    let describe = |height, direct: &DirectPlay| {
        let range = direct.dynamic_range.map(|value| match value {
            DynamicRange::Sdr => "SDR",
            DynamicRange::Hdr10 => "HDR10",
            DynamicRange::Hlg => "HLG",
            DynamicRange::DolbyVision => "DV",
        });
        detail(
            height,
            direct.video_codec.as_deref(),
            range,
            direct.audio.iter().filter_map(|a| a.language.as_deref()),
        )
    };
    let label = describe(height, &first);
    let mut output = stream(client, item, first)?;
    output
        .versions
        .push(Version::from_stream(&output, height, label, None));
    for (height, direct) in plans {
        let label = describe(height, &direct);
        let other = stream(client, item, direct)?;
        output
            .versions
            .push(Version::from_stream(&other, height, label, None));
    }
    Ok(output)
}

/// The player handoff for a resolved title. The token travels apart from the URL.
fn stream<T: Transport>(
    client: &PlexServerClient<T>,
    item: &Item,
    direct: DirectPlay,
) -> Result<Stream, PlexError> {
    let (header, value) = client.token().header();
    let position = u64::try_from(direct.resume.unwrap_or_default().as_millis())
        .map_err(|_| PlexError::Malformed("resume position"))?;
    Ok(Stream {
        playback_group: match (&item.playback_group, item.kind) {
            (Some(key), ItemKind::Episode) => format!("show:{}", key.as_str()),
            (Some(key), ItemKind::Movie) => format!("collection:{}", key.as_str()),
            _ => format!("item:{}", item.key.as_str()),
        },
        versions: Vec::new(),
        title: item.title.clone(),
        release_year: item.year,
        #[cfg(any(target_os = "android", test))]
        logo: item.logo.as_ref().map(|image| {
            Box::new(super::TitleLogo {
                origin: client.connection().as_str().to_owned(),
                image: image.to_string(),
            })
        }),
        url: direct.url.into(),
        header,
        value: value.to_owned(),
        position,
        expects_audio: !direct.audio.is_empty(),
        files: direct
            .subtitles
            .into_iter()
            .filter(|_| item.kind != ItemKind::Track)
            .filter_map(|track| {
                let format = match track.codec.as_str() {
                    "srt" | "subrip" => "srt",
                    "vtt" | "webvtt" => "vtt",
                    "ass" | "ssa" => "ass",
                    "ttml" => "ttml",
                    _ => return None,
                };
                Some(super::TextFile {
                    forced: track.forced,
                    hearing_impaired: false,
                    url: track.external?.into(),
                    format,
                    language: track.language,
                    name: track.title,
                })
            })
            .collect(),
        music: item.kind == ItemKind::Track,
        artist: item.grandparent_title.clone(),
        album: item.parent_title.clone(),
        cover: item.thumb.as_ref().map(ToString::to_string),
    })
}

#[cfg(test)]
mod tests {
    //! Use the real protocol adapter and a private disposable database.
    use super::{
        Grant, MachineId, ProfileId, ProfileStore, Provider, Reply, Request, Secret, Transport,
        Worker,
    };
    use std::{cell::RefCell, collections::VecDeque};
    use yaai_plex_source::{
        PlaybackState, Request as HttpRequest, Response, TOKEN_HEADER, TransportError,
    };

    /// The fake and both clients share one ordered script on the test thread.
    struct Script(RefCell<VecDeque<(&'static str, u16, &'static str)>>);

    impl Transport for Script {
        fn send(&self, request: &HttpRequest) -> Result<Response, TransportError> {
            Ok(self.respond(request))
        }
    }

    impl Script {
        /// Reject unexpected requests before returning the ordered response.
        fn respond(&self, request: &HttpRequest) -> Response {
            let Some((path, status, body)) = self.0.borrow_mut().pop_front() else {
                panic!("unexpected Plex request")
            };
            assert_eq!(request.url.path(), path);
            let header = |name| {
                request
                    .headers
                    .iter()
                    .find(|(key, _)| *key == name)
                    .map(|(_, v)| v.as_str())
            };
            assert_eq!(header("X-Plex-Client-Identifier"), Some("tv-test"));
            let token = match path {
                "/api/v2/resources" => Some("account"),
                "/identity" | "/api/v2/pins" | "/api/v2/pins/7" => None,
                _ => Some("server"),
            };
            assert!(header(TOKEN_HEADER).eq(&token), "wrong credential scope");
            if path == "/:/timeline" {
                // * The scripted body names the title key the report must carry.
                let key = request
                    .url
                    .query_pairs()
                    .find(|(name, _)| name == "ratingKey");
                assert_eq!(key.map(|(_, v)| v.into_owned()).as_deref(), Some(body));
            }
            if path == "/library/sections/2/all" {
                let offset = if body.contains("\"offset\":0") {
                    "0"
                } else {
                    "2"
                };
                assert_eq!(header("X-Plex-Container-Start"), Some(offset));
            }
            Response {
                status,
                body: body.as_bytes().to_vec(),
            }
        }
    }

    /// A disposable challenge for all PIN scenarios.
    const PIN: &str = r#"{"id":7,"code":"TEST","expiresIn":60}"#;
    /// A successful poll returns only an account credential.
    const AUTH: &str = r#"{"id":7,"code":"TEST","authToken":"account"}"#;
    /// The selected server is second and has its own credential.
    const RESOURCES: &str = r#"[
        {"name":"Other","clientIdentifier":"other","provides":"server","owned":true,"accessToken":"other","connections":[{"uri":"https://other.invalid"}]},
        {"name":"Home","clientIdentifier":"home","provides":"server","owned":true,"accessToken":"server","connections":[{"uri":"https://home.invalid"}]}]"#;
    /// Identity response for the selected server.
    const HOME: &str = r#"{"MediaContainer":{"machineIdentifier":"home"}}"#;
    /// One section to navigate.
    const ROOT: &str =
        r#"{"MediaContainer":{"Directory":[{"key":"2","title":"Music","type":"artist"}]}}"#;

    /// The saved selection must contain the account credential, never the server credential.
    fn saved() -> Grant {
        Grant::Plex {
            account_token: Secret("account".into()),
            machine_id: Some(MachineId("home".into())),
        }
    }

    /// spec: docs/specs/tv-library.spec.md#sessions
    #[test]
    fn a_late_pin_approval_cannot_connect_a_cancelled_viewer() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = ProfileStore::open(dir.path()).unwrap();
        let owner = store.create("One").unwrap().id;
        let script = Script(RefCell::new(VecDeque::from([
            ("/api/v2/pins", 200, PIN),
            ("/api/v2/pins/7", 200, AUTH),
        ])));
        let mut worker = Worker::new("tv-test", &script).unwrap();
        assert!(matches!(
            worker.request(&mut store, owner, &Request::Pair("")),
            Reply::Code(_)
        ));
        let current = || !script.0.borrow().is_empty();
        assert!(matches!(
            worker.request(&mut store, owner, &Request::Poll(&current)),
            Reply::Connect
        ));
        assert!(store.load_grant(owner, Provider::Plex).unwrap().is_none());
    }

    /// Pending, expired, denied and cancelled challenges cannot issue stale grants.
    #[test]
    fn cancellation_expiry_and_denial_stop_polling() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = ProfileStore::open(dir.path()).unwrap();
        let owner = store.create("One").unwrap().id;
        let script = Script(RefCell::new(VecDeque::from([
            ("/api/v2/pins", 200, PIN),
            ("/api/v2/pins/7", 200, PIN),
            ("/api/v2/pins", 200, PIN),
            ("/api/v2/pins/7", 404, ""),
            ("/api/v2/pins", 200, PIN),
            ("/api/v2/pins/7", 403, ""),
        ])));
        let mut worker = Worker::new("tv-test", &script).unwrap();
        let mut run = |action| worker.request(&mut store, owner, action);
        assert!(matches!(run(&Request::Restore), Reply::Connect));
        assert!(matches!(run(&Request::Pair("")),Reply::Code(code) if code=="TEST"));
        assert!(matches!(run(&Request::Poll(&|| true)), Reply::Pending));
        assert!(matches!(run(&Request::Cancel), Reply::Connect));
        assert!(matches!(run(&Request::Poll(&|| true)), Reply::Failed));
        for _ in 0..2 {
            assert!(matches!(run(&Request::Pair("")), Reply::Code(_)));
            assert!(matches!(run(&Request::Poll(&|| true)), Reply::Expired));
            assert!(matches!(run(&Request::Poll(&|| true)), Reply::Failed));
        }
        assert!(script.0.borrow().is_empty());
        assert!(store.load_grant(owner, Provider::Plex).unwrap().is_none());
    }

    /// A failed write keeps the issued token and blocks discovery until it is durable.
    #[test]
    fn retry_saves_before_selection_and_forget_is_isolated() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = ProfileStore::open(dir.path()).unwrap();
        let other = store.create("Other").unwrap().id;
        store.save_grant(other, &saved()).unwrap();
        let owner = ProfileId(2);
        let script = Script(RefCell::new(VecDeque::from([
            ("/api/v2/pins", 200, PIN),
            ("/api/v2/pins/7", 200, AUTH),
            ("/api/v2/resources", 200, RESOURCES),
            ("/identity", 200, HOME),
            ("/library/sections", 200, ROOT),
        ])));
        let mut worker = Worker::new("tv-test", &script).unwrap();
        assert!(matches!(
            worker.request(&mut store, owner, &Request::Pair("")),
            Reply::Code(_)
        ));
        assert!(matches!(
            worker.request(&mut store, owner, &Request::Poll(&|| true)),
            Reply::Storage
        ));
        assert!(matches!(
            worker.request(&mut store, owner, &Request::Back),
            Reply::Exit
        ));
        assert_eq!(store.create("New").unwrap().id, owner);
        assert!(
            matches!(worker.request(&mut store,owner,&Request::RetrySave),Reply::Servers(names) if names==["Other","Home"])
        );
        assert!(matches!(
            store.load_grant(owner, Provider::Plex).unwrap(),
            Some(Grant::Plex {
                machine_id: None,
                ..
            })
        ));
        assert!(matches!(
            worker.request(&mut store, owner, &Request::Server(2)),
            Reply::Failed
        ));
        assert!(matches!(
            worker.request(&mut store, owner, &Request::Server(1)),
            Reply::Page(_, false, 0)
        ));
        assert_eq!(
            store.load_grant(owner, Provider::Plex).unwrap(),
            Some(saved())
        );
        assert!(matches!(
            worker.request(&mut store, owner, &Request::Forget),
            Reply::Connect
        ));
        assert!(store.load_grant(owner, Provider::Plex).unwrap().is_none());
        assert_eq!(
            store.load_grant(other, Provider::Plex).unwrap(),
            Some(saved())
        );
        assert!(matches!(
            worker.request(&mut store, owner, &Request::Open(0)),
            Reply::Failed
        ));
        assert!(script.0.borrow().is_empty());
    }

    /// spec: docs/specs/tv-library.spec.md#queue
    #[test]
    fn plex_collection_shuffle_includes_movies_and_episodes_but_season_stays_local() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = ProfileStore::open(dir.path()).unwrap();
        let owner = store.create("One").unwrap().id;
        store.save_grant(owner, &saved()).unwrap();
        let season = (
            "/library/metadata/3/children",
            200,
            r#"{"MediaContainer":{"totalSize":1,"Metadata":[{"ratingKey":"4","title":"Episode","type":"episode"}]}}"#,
        );
        let script = Script(RefCell::new(VecDeque::from([
            ("/api/v2/resources", 200, RESOURCES),
            ("/identity", 200, HOME),
            ("/library/sections", 200, ROOT),
            (
                "/library/collections/9/children",
                200,
                r#"{"MediaContainer":{"offset":0,"totalSize":2,"Metadata":[{"ratingKey":"1","title":"Film","type":"movie"}]}}"#,
            ),
            (
                "/library/collections/9/children",
                200,
                r#"{"MediaContainer":{"offset":1,"totalSize":2,"Metadata":[{"ratingKey":"2","title":"Show","type":"show"}]}}"#,
            ),
            (
                "/library/metadata/2/children",
                200,
                r#"{"MediaContainer":{"totalSize":1,"Metadata":[{"ratingKey":"3","title":"Season","type":"season"}]}}"#,
            ),
            season,
            season,
        ])));
        let mut worker = Worker::new("tv-test", &script).unwrap();
        assert!(matches!(
            worker.request(&mut store, owner, &Request::Restore),
            Reply::Page(..)
        ));
        let titles = |folder: super::Folder| {
            folder
                .shuffle_members(
                    &worker.browser().unwrap().client,
                    &std::sync::atomic::AtomicBool::new(false),
                )
                .unwrap()
                .unwrap()
                .into_iter()
                .map(|item| item.title)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            titles(super::Folder::Members(super::ItemKey::new("9").unwrap())),
            ["Film", "Episode"]
        );
        assert_eq!(
            titles(super::Folder::Children(super::ItemKey::new("3").unwrap())),
            ["Episode"]
        );
        assert!(script.0.borrow().is_empty());
    }

    /// Restore by machine, append by raw offset, and retain selection through errors and descent.
    #[test]
    fn restore_browse_and_play_use_only_the_verified_server() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = ProfileStore::open(dir.path()).unwrap();
        let owner = store.create("One").unwrap().id;
        store.save_grant(owner, &saved()).unwrap();
        let script = Script(RefCell::new(VecDeque::from([
            ("/api/v2/resources", 200, RESOURCES),
            ("/identity", 200, HOME),
            ("/library/sections", 200, ROOT),
            (
                "/library/sections/2/all",
                200,
                r#"{"MediaContainer":{"offset":0,"totalSize":3,"Metadata":[{},{"ratingKey":"4","title":"First","type":"artist"}]}}"#,
            ),
            ("/library/sections/2/all", 503, ""),
            (
                "/library/sections/2/all",
                200,
                r#"{"MediaContainer":{"offset":2,"totalSize":3,"Metadata":[{"ratingKey":"5","title":"Second","type":"artist"}]}}"#,
            ),
            (
                "/library/metadata/5/children",
                200,
                r#"{"MediaContainer":{"offset":0,"totalSize":1,"Metadata":[{"ratingKey":"6","title":"Song","type":"track","viewOffset":1200}]}}"#,
            ),
            (
                "/library/metadata/6",
                200,
                r#"{"MediaContainer":{"Metadata":[{"viewOffset":5200,"Media":[{"Part":[{"key":"/library/parts/6/song"}]}]}]}}"#,
            ),
            ("/:/timeline", 200, "6"),
            ("/:/timeline", 503, "6"),
            (
                "/hubs/search",
                200,
                r#"{"MediaContainer":{"Hub":[{"Metadata":[{"ratingKey":"7","title":"Movie","type":"movie"}]}]}}"#,
            ),
            (
                "/hubs/continueWatching/items",
                200,
                r#"{"MediaContainer":{"Metadata":[{"ratingKey":"8","title":"Pilot","type":"episode","grandparentTitle":"Delta","index":4,"parentIndex":1}]}}"#,
            ),
            ("/library/sections", 200, ROOT),
        ])));
        let mut worker = Worker::new("tv-test", &script).unwrap();
        let mut run = |action| worker.request(&mut store, owner, action);
        assert!(
            matches!(run(&Request::Restore),Reply::Page(rows,false,0) if rows.first().is_some_and(|r|r.title=="Music" && r.section==Some("music")))
        );
        assert!(matches!(run(&Request::Open(0)),Reply::Page(rows,true,0) if rows.len()==1));
        assert!(matches!(run(&Request::More), Reply::Failed));
        assert!(
            matches!(run(&Request::More),Reply::Page(rows,false,1) if rows.iter().map(|r|r.title.as_str()).eq(["First","Second"]))
        );
        assert!(matches!(run(&Request::More), Reply::Failed));
        assert!(
            matches!(run(&Request::Open(1)),Reply::Page(rows,false,0) if rows.first().is_some_and(|r|r.playable))
        );
        assert!(
            matches!(run(&Request::Open(0)),Reply::Play(stream) if stream.music && stream.title=="Song" && stream.position==5200 && stream.url=="https://home.invalid/library/parts/6/song" && stream.header==TOKEN_HEADER && stream.value=="server")
        );
        assert_eq!(
            worker
                .browser()
                .and_then(|b| b.pages.last())
                .and_then(|p| p.heading.as_deref()),
            Some("Second")
        );
        assert!(worker.report(PlaybackState::Playing, 5200, 8000, "session"));
        assert!(!worker.report(PlaybackState::Stopped, 5300, 8000, "session"));
        assert!(!worker.report(PlaybackState::Playing, 5400, 8000, "session"));
        let mut run = |action| worker.request(&mut store, owner, action);
        assert!(matches!(run(&Request::Cancel), Reply::Exit));
        assert!(matches!(run(&Request::Back),Reply::Page(rows,false,1) if rows.len()==2));
        assert!(matches!(run(&Request::Back), Reply::Page(_, false, 0)));
        assert!(matches!(run(&Request::Back), Reply::Exit));
        assert!(
            matches!(run(&Request::Search("Movie")),Reply::Page(rows,false,0) if rows.first().is_some_and(|r|r.title=="Movie" && r.playable))
        );
        assert!(
            matches!(run(&Request::Collection(super::Shelf::Resume)),Reply::Page(rows,false,0) if rows.first().is_some_and(|r|r.title=="Pilot" && r.playable && r.detail=="S1E4 · Delta"))
        );
        assert!(
            matches!(run(&Request::Root),Reply::Page(rows,false,0) if rows.first().is_some_and(|r|r.title=="Music" && r.section==Some("music")))
        );
        assert!(matches!(run(&Request::Back), Reply::Exit));
        assert!(script.0.borrow().is_empty());
    }

    /// Queued playback reads current rows, then resolves fresh metadata by key without moving the stack.
    #[test]
    fn queue_reads_current_rows_and_plays_verified_fresh_metadata() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = ProfileStore::open(dir.path()).unwrap();
        let owner = store.create("One").unwrap().id;
        store.save_grant(owner, &saved()).unwrap();
        let script = Script(RefCell::new(VecDeque::from([
            ("/api/v2/resources", 200, RESOURCES),
            ("/identity", 200, HOME),
            ("/library/sections", 200, ROOT),
            (
                "/library/sections/2/all",
                200,
                r#"{"MediaContainer":{"offset":0,"totalSize":2,"Metadata":[{"ratingKey":"6","title":"Song","type":"track"},{"ratingKey":"5","title":"Album","type":"album"}]}}"#,
            ),
            (
                "/library/metadata/9",
                200,
                r#"{"MediaContainer":{"Metadata":[{"ratingKey":"9","title":"Fresh","type":"track","grandparentTitle":"Artist","parentTitle":"Record","thumb":"/library/metadata/9/thumb/1","viewOffset":900,"Media":[{"Part":[{"key":"/library/parts/9/song"}]}]}]}}"#,
            ),
            ("/:/timeline", 200, "9"),
            (
                "/library/metadata/7",
                200,
                r#"{"MediaContainer":{"Metadata":[{"ratingKey":"8","title":"Stale","type":"movie","Media":[{"Part":[{"key":"/library/parts/8/film"}]}]}]}}"#,
            ),
            (
                "/library/metadata/5",
                200,
                r#"{"MediaContainer":{"Metadata":[{"ratingKey":"5","title":"Album","type":"album","Media":[{"Part":[{"key":"/library/parts/5/all"}]}]}]}}"#,
            ),
            ("/library/metadata/4", 404, ""),
            ("/library/metadata/3", 401, ""),
            ("/:/timeline", 200, "9"),
        ])));
        let mut worker = Worker::new("tv-test", &script).unwrap();
        assert!(worker.browser().is_none());
        assert!(worker.browser_mut().is_none());
        let mut run = |action| worker.request(&mut store, owner, action);
        assert!(matches!(run(&Request::Restore), Reply::Page(_, false, 0)));
        assert!(matches!(run(&Request::Open(0)), Reply::Page(rows, false, 0) if rows.len() == 2));
        let Some(browser) = worker.browser_mut() else {
            panic!("not connected")
        };
        assert_eq!(
            browser.queue_item(0),
            Some(("6".to_owned(), "Song".to_owned(), true))
        );
        assert_eq!(browser.queue_item(1), None);
        assert_eq!(browser.queue_item(2), None);
        for invalid in ["", "../9", "9?x", "123456789012345678901"] {
            assert!(
                browser
                    .queue_artwork(invalid, yaai_services::queue::MediaKind::Music)
                    .is_none()
            );
            assert!(matches!(browser.queue_play(invalid), Reply::Failed));
        }
        assert!(
            matches!(browser.queue_play("9"), Reply::Play(stream) if stream.title == "Fresh" && stream.music && stream.position == 900 && stream.artist.as_deref() == Some("Artist") && stream.album.as_deref() == Some("Record") && stream.cover.as_deref() == Some("https://home.invalid/library/metadata/9/thumb/1") && stream.url == "https://home.invalid/library/parts/9/song" && stream.header == TOKEN_HEADER && stream.value == "server")
        );
        assert!(worker.report(PlaybackState::Playing, 900, 8000, "session"));
        let Some(browser) = worker.browser_mut() else {
            panic!("not connected")
        };
        let video = browser
            .queue_artwork("8", yaai_services::queue::MediaKind::Video)
            .expect("video still");
        assert_eq!(
            video["cover"],
            "https://home.invalid/library/metadata/8/art"
        );
        assert_eq!(
            video["fallback"],
            "https://home.invalid/library/metadata/8/thumb"
        );
        let art = browser
            .queue_artwork("8", yaai_services::queue::MediaKind::Music)
            .expect("different queued item");
        assert_eq!(
            art["cover"],
            "https://home.invalid/library/metadata/8/thumb"
        );
        assert_eq!(
            art["fallback"],
            "https://home.invalid/library/metadata/8/art"
        );
        assert_eq!(art["header"], TOKEN_HEADER);
        assert_eq!(art["value"], "server");
        for key in ["7", "5", "4", "3"] {
            assert!(matches!(browser.queue_play(key), Reply::Failed), "{key}");
        }
        assert_eq!(
            browser.queue_item(0),
            Some(("6".to_owned(), "Song".to_owned(), true))
        );
        assert!(worker.report(PlaybackState::Stopped, 1000, 8000, "session"));
        let mut run = |action| worker.request(&mut store, owner, action);
        assert!(matches!(run(&Request::Back), Reply::Page(rows, false, 0) if rows.len() == 1));
        assert!(matches!(run(&Request::Forget), Reply::Connect));
        assert!(worker.browser().is_none());
        assert!(script.0.borrow().is_empty());
    }

    /// An offline machine remains preferred until a new choice has reached storage.
    #[test]
    fn offline_restore_and_failed_machine_save_are_retryable() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = ProfileStore::open(dir.path()).unwrap();
        let owner = store.create("One").unwrap().id;
        store.save_grant(owner, &saved()).unwrap();
        let script = Script(RefCell::new(VecDeque::from([
            ("/api/v2/resources", 200, RESOURCES),
            ("/identity", 503, ""),
            ("/identity", 200, HOME),
            ("/library/sections", 200, ROOT),
            ("/api/v2/resources", 200, RESOURCES),
            ("/identity", 200, HOME),
            ("/library/sections", 200, ROOT),
        ])));
        let mut worker = Worker::new("tv-test", &script).unwrap();
        assert!(matches!(
            worker.request(&mut store, owner, &Request::Restore),
            Reply::Servers(_)
        ));
        assert_eq!(
            store.load_grant(owner, Provider::Plex).unwrap(),
            Some(saved())
        );
        assert!(matches!(
            worker.request(&mut store, owner, &Request::Cancel),
            Reply::Exit
        ));
        let empty = tempfile::tempdir().unwrap();
        let mut unavailable = ProfileStore::open(empty.path()).unwrap();
        assert!(matches!(
            worker.request(&mut unavailable, owner, &Request::Server(1)),
            Reply::Storage
        ));
        assert!(matches!(
            worker.request(&mut store, owner, &Request::RetrySave),
            Reply::Page(_, false, 0)
        ));
        assert!(script.0.borrow().is_empty());
    }

    /// A failed server list after PIN authorization retries discovery without reusing the PIN.
    #[test]
    fn poll_retry_after_authorization_uses_the_saved_grant() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = ProfileStore::open(dir.path()).unwrap();
        let owner = store.create("One").unwrap().id;
        let script = Script(RefCell::new(VecDeque::from([
            ("/api/v2/pins", 200, PIN),
            ("/api/v2/pins/7", 200, AUTH),
            ("/api/v2/resources", 503, ""),
            ("/api/v2/resources", 200, RESOURCES),
        ])));
        let mut worker = Worker::new("tv-test", &script).unwrap();
        let mut run = |action| worker.request(&mut store, owner, action);
        assert!(matches!(run(&Request::Pair("")), Reply::Code(_)));
        assert!(matches!(run(&Request::Poll(&|| true)), Reply::Failed));
        assert!(matches!(run(&Request::Poll(&|| true)), Reply::Servers(_)));
        assert!(script.0.borrow().is_empty());
    }

    /// Only definitive account revocation removes the grant, leaving other providers intact.
    #[test]
    fn transient_failure_retains_grant_and_revocation_is_scoped() {
        use yaai_profile_store::grants::UserId;
        let dir = tempfile::tempdir().unwrap();
        let mut store = ProfileStore::open(dir.path()).unwrap();
        let owner = store.create("One").unwrap().id;
        let jellyfin = Grant::Jellyfin {
            server: "https://media.invalid".into(),
            user_id: UserId("one".into()),
            session_token: Secret("unrelated".into()),
        };
        store.save_grant(owner, &saved()).unwrap();
        store.save_grant(owner, &jellyfin).unwrap();
        let script = Script(RefCell::new(VecDeque::from([
            ("/api/v2/resources", 503, ""),
            ("/api/v2/resources", 401, ""),
        ])));
        let mut worker = Worker::new("tv-test", &script).unwrap();
        assert!(matches!(
            worker.request(&mut store, owner, &Request::Restore),
            Reply::Failed
        ));
        assert_eq!(
            store.load_grant(owner, Provider::Plex).unwrap(),
            Some(saved())
        );
        assert!(matches!(
            worker.request(&mut store, owner, &Request::Restore),
            Reply::Connect
        ));
        assert!(store.load_grant(owner, Provider::Plex).unwrap().is_none());
        assert_eq!(
            store.load_grant(owner, Provider::Jellyfin).unwrap(),
            Some(jellyfin)
        );
        assert!(script.0.borrow().is_empty());
    }
    /// spec: docs/specs/tv-library.spec.md#discovery
    #[test]
    fn mixed_home_keeps_show_folders_out_of_the_queue_and_playable_rows_in_order() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = ProfileStore::open(dir.path()).unwrap();
        let owner = store.create("One").unwrap().id;
        store.save_grant(owner, &saved()).unwrap();
        let script = Script(RefCell::new(VecDeque::from([
            ("/api/v2/resources", 200, RESOURCES),
            ("/identity", 200, HOME),
            ("/library/sections", 200, ROOT),
            (
                "/hubs/continueWatching/items",
                200,
                r#"{"MediaContainer":{"Metadata":[{"ratingKey":"1","title":"Pilot","type":"episode","grandparentTitle":"Alpha"}]}}"#,
            ),
            (
                "/library/all",
                200,
                r#"{"MediaContainer":{"offset":0,"totalSize":2,"Metadata":[{"ratingKey":"2","title":"Second","type":"episode","grandparentTitle":"Alpha"},{"ratingKey":"3","title":"Movie","type":"movie"}]}}"#,
            ),
            ("/library/all", 503, ""),
        ])));
        let mut worker = Worker::new("tv-test", &script).unwrap();
        assert!(matches!(
            worker.request(&mut store, owner, &Request::Restore),
            Reply::Page(..)
        ));
        let browser = worker.browser_mut().unwrap();
        let Reply::Page(rows, false, 0) = browser
            .browse(&Request::Collection(super::Shelf::Mixed))
            .unwrap()
        else {
            panic!("mixed page")
        };
        assert!(
            rows.iter()
                .map(|row| row.title.as_str())
                .eq(["Pilot", "Alpha", "Movie", "Second"])
        );
        assert!(browser.queue_item(1).is_none());
        assert!(browser.queue_item(2).is_some_and(|(id, _, _)| id == "3"));
        assert!(browser.queue_item(3).is_some_and(|(id, _, _)| id == "2"));
        assert!(matches!(browser.open(1), Ok(Reply::Page(rows, false, 0)) if rows.len() == 1));
        assert!(browser.queue_item(0).is_some_and(|(id, _, _)| id == "2"));
    }

    /// spec: docs/specs/tv-library.spec.md#plex-video-compatibility
    #[test]
    fn only_an_active_video_can_start_a_job_and_replacement_stops_it_once() {
        const VIDEO: &str = r#"{"MediaContainer":{"Metadata":[{"ratingKey":"9","type":"movie","title":"Film","year":2001,"Image":[{"type":"clearLogo","url":"/library/metadata/9/clearLogo/5"}],"Media":[{"Part":[{"key":"/library/parts/9/film","Stream":[{"id":1,"streamType":1,"codec":"hevc"},{"id":2,"streamType":3,"codec":"srt","forced":true,"key":"/library/streams/2"},{"id":3,"streamType":3,"codec":"ass"},{"id":4,"streamType":3,"codec":"pgs","key":"/library/streams/4"}]}]}]}]}}"#;
        const DECISION: &str = r#"{"MediaContainer":{"generalDecisionCode":1000,"Metadata":[{"ratingKey":"9","Media":[{"Part":[{"decision":"transcode","Stream":[{"streamType":1,"decision":"copy","codec":"hevc"}]}]}]}]}}"#;
        const JOB: &str = "abc11111-2222-3333-4444-555555555555";
        let dir = tempfile::tempdir().unwrap();
        let mut store = ProfileStore::open(dir.path()).unwrap();
        let owner = store.create("One").unwrap().id;
        store.save_grant(owner, &saved()).unwrap();
        let script = Script(RefCell::new(VecDeque::from([
            ("/api/v2/resources", 200, RESOURCES),
            ("/identity", 200, HOME),
            ("/library/sections", 200, ROOT),
            ("/library/metadata/9", 200, VIDEO),
            ("/library/metadata/9", 200, VIDEO),
            ("/video/:/transcode/universal/decision", 200, DECISION),
            ("/video/:/transcode/universal/stop", 503, ""),
        ])));
        let mut worker = Worker::new("tv-test", &script).unwrap();
        assert!(matches!(
            worker.request(&mut store, owner, &Request::Restore),
            Reply::Page(..)
        ));
        let browser = worker.browser_mut().unwrap();
        assert!(browser.delivery("remux", JOB, None).is_err());
        let Reply::Play(stream) = browser.queue_play("9") else {
            panic!("video")
        };
        assert_eq!(stream.release_year, Some(2001));
        let logo = stream.title_artwork().expect("queued logo");
        assert_eq!(
            logo["logo"],
            "https://home.invalid/library/metadata/9/clearLogo/5"
        );
        assert_eq!(logo["header"], TOKEN_HEADER);
        assert_eq!(logo["value"], stream.value);
        assert_eq!(stream.files.len(), 1);
        assert!(stream.files[0].forced);
        assert_eq!(
            stream.files[0].url,
            "https://home.invalid/library/streams/2"
        );
        assert_eq!(stream.files[0].format, "srt");
        assert!(
            browser
                .delivery("remux", JOB, None)
                .unwrap()
                .unwrap()
                .contains("/start.m3u8?")
        );
        assert!(
            browser
                .delivery("audio", &JOB.to_uppercase(), None)
                .is_err()
        );
        assert_eq!(browser.job.as_deref(), Some(JOB));
        assert!(browser.delivery("direct", "back", None).unwrap().is_none());
        assert!(browser.job.is_none());
        assert!(browser.active.is_some());
        browser.retire();
        assert!(browser.active.is_none());
        assert!(script.0.borrow().is_empty());
    }
}
