//! The Android library executor owns one connection and drops all providers on a profile change.
//! spec: docs/specs/tv-library.spec.md#sessions
mod queue;
use super::catalog::{self, Source};
use super::search::Slot;
use super::warm::{self, Sessions};
use super::{Reply, Request, Session, Shelf, jellyfin::Jellyfin, plex::Plex};
use super::{lineup::Origin, shortcuts};
use jni::{
    EnvUnowned,
    errors::ThrowRuntimeExAndDefault,
    objects::{JObject, JString},
};
use serde_json::{Value, json};
use std::{cell::RefCell, path::Path};
use yaai_profile_store::{Appearance, PickerProfile, ProfileStore};
use yaai_services::queue::{ProfileId, SourceId};

thread_local! {
    /// Owned by the one activity-scoped library thread. No cross-activity handles.
    static WORKER: RefCell<Option<Worker>> = const { RefCell::new(None) };
}

/// Only the selected viewer's state is reachable.
struct Worker {
    /// Private device database.
    store: ProfileStore,
    /// Directory for worker-local connections.
    directory: std::path::PathBuf,
    /// Stable application install ID.
    device: String,
    /// Selected viewer's live services.
    active: Option<Viewer>,
    /// Prefetch-only sessions of one profile. No screen action reaches them.
    /// spec: docs/specs/tv-prefetch.spec.md#library-worker
    spare: Option<Viewer>,
}

/// A queue detour may replace the transport, but never the original server binding.
/// spec: docs/specs/tv-library.spec.md#queue
struct Continuation {
    /// Original direct playback session.
    session: String,
    /// Grant that verified membership in the ordered group.
    source: SourceId,
    /// Next server item, resolved afresh only when the queue drains.
    key: String,
}

/// Both providers share the same immutable profile ID.
struct Viewer {
    /// Transport plans for this session only, invisible to the renderer.
    versions: Vec<super::versions::Version>,
    /// A secondary original must never use the primary part's conversion path.
    selected_version: usize,
    /// Require direct delivery for a file change.
    converted: bool,
    /// Current profile, verified against each host request.
    id: ProfileId,
    /// Drop before joining the workers to cancel outstanding discovery.
    catalog: catalog::Browser,
    /// Authenticated server or an in-flight pairing.
    plex: Slot<Plex>,
    /// Independent Jellyfin session.
    jellyfin: Slot<Jellyfin>,
    /// Current query generation and text.
    query: Option<(u64, String, Option<Shelf>)>,
    /// The current transport instance, distinct from the account identity.
    timeline: Option<(String, String)>,
    /// Siblings scoped to the live timeline. Never store across playback sessions.
    siblings: Option<Vec<super::siblings::Sibling>>,
    /// Non-wrapping order belongs to this session alone.
    neighbors: Option<super::siblings::Neighbors>,
    /// One return point for the entire queue, including mixed-provider playback.
    continuation: Option<Continuation>,
    /// A successful timed lyric lookup for this session only.
    lyrics: Option<yaai_player::lyrics::Lyrics>,
    /// Untaken prefetched read and the generation alias of a taken one.
    prefetch: warm::Prefetch,
}

/// Fresh viewer-scoped sessions. The caller has resolved `owner` from stored rows.
/// spec: docs/specs/tv-library.spec.md#sessions
fn new_viewer(device: &str, owner: ProfileId) -> Viewer {
    let device = format!("{device}-{}", owner.0);
    Viewer {
        versions: Vec::new(),
        selected_version: 0,
        converted: false,
        id: owner,
        plex: Slot::new(Plex::new(owner, device.clone())),
        jellyfin: Slot::new(Jellyfin::new(owner, device)),
        query: None,
        catalog: catalog::Browser::default(),
        timeline: None,
        siblings: None,
        neighbors: None,
        continuation: None,
        lyrics: None,
        prefetch: warm::Prefetch::default(),
    }
}

/// spec: docs/specs/tv-prefetch.spec.md#library-worker
impl Sessions for Viewer {
    fn owner(&self) -> ProfileId {
        self.id
    }

    fn prefetch(&self) -> &warm::Prefetch {
        &self.prefetch
    }

    fn prefetch_mut(&mut self) -> &mut warm::Prefetch {
        &mut self.prefetch
    }

    fn playing(&self) -> bool {
        self.timeline.is_some()
    }

    fn busy(&mut self) -> bool {
        let plex = self.plex.busy();
        self.jellyfin.busy() || plex
    }

    fn current(&self) -> Option<u64> {
        self.query.as_ref().map(|query| query.0)
    }

    fn failed(&self, generation: u64) -> bool {
        [self.plex.page(generation), self.jellyfin.page(generation)]
            .into_iter()
            .flatten()
            .any(|reply| !matches!(reply, Reply::Page(..) | Reply::Connect | Reply::Servers(_)))
    }

    fn adopt_categories(&mut self, from: &Self) -> bool {
        if from.catalog.categories.is_empty() {
            return false;
        }
        self.catalog.categories.clone_from(&from.catalog.categories);
        true
    }

    fn read(&mut self, directory: &Path, intent: &warm::Intent, generation: u64) -> bool {
        let (action, input, term) = intent.request(generation);
        discover(self, directory, &input, action, term).is_some()
    }

    fn retire(&mut self) {
        self.catalog
            .cancelled
            .store(true, std::sync::atomic::Ordering::Relaxed);
    }
}

/// Sample monotonic time at the library worker boundary.
#[expect(
    clippy::disallowed_methods,
    reason = "BP-RUST-075: the worker boundary dates prefetch requests for their 60-second expiry"
)]
fn worker_time() -> std::time::Instant {
    std::time::Instant::now()
}

/// Accept only the visible library-backed Home routes.
/// spec: docs/specs/tv-library.spec.md#discovery
fn home_collection(input: &Value) -> Option<Shelf> {
    match input.get("shelf")?.as_str()? {
        "mixed" => Some(Shelf::Mixed),
        "resume" => Some(Shelf::Resume),
        "recent" => Some(Shelf::Recent),
        "watched" => Some(Shelf::Watched),
        "music" => Some(Shelf::Music),
        _ => None,
    }
}

/// Mixed Home shelves the request turns off.
/// spec: docs/specs/tv-library.spec.md#discovery
fn hidden_groups(input: &Value) -> Vec<super::mixed::Group> {
    use super::mixed::Group;
    [Group::Resume, Group::Recent]
        .into_iter()
        .filter(|s| input.get(s.key()).and_then(Value::as_bool) == Some(false))
        .collect()
}

/// Restrict service requests to known commands and bounded row indices.
fn command<'a>(
    action: &str,
    term: &'a str,
    index: Option<usize>,
    current: &'a dyn Fn() -> bool,
) -> Option<Request<'a>> {
    Some(match action {
        "restore" => Request::Restore,
        "pair" => Request::Pair(term),
        "poll" => Request::Poll(current),
        "cancel" => Request::Cancel,
        "save" => Request::RetrySave,
        "forget" => Request::Forget,
        "server" => Request::Server(index?),
        "root" => Request::Root,
        "resume" => Request::Collection(Shelf::Resume),
        "added" => Request::Collection(Shelf::Recent),
        "watched" => Request::Collection(Shelf::Watched),
        "music" => Request::Collection(Shelf::Music),
        "search" => Request::Search(term),
        "open" => Request::Open(index?),
        "more" => Request::More,
        "back" => Request::Back,
        _ => return None,
    })
}

/// Wire response for the host. Never print the payload or include it in errors.
fn encode(message: Reply) -> Value {
    match message {
        Reply::Connect => json!({"kind":"connect"}),
        Reply::Code(code) => json!({"kind":"code","code":code}),
        Reply::Pending => json!({"kind":"pending"}),
        Reply::Expired => json!({"kind":"expired"}),
        Reply::Servers(servers) => json!({"kind":"servers","servers":servers}),
        Reply::Page(rows, more, focus) => json!({"kind":"page","more":more,"focus":focus,
            "rows":rows.into_iter().map(|row|json!({"title":row.title,"detail":row.detail,"playable":row.playable,"section":row.section,"media":match row.kind {
                super::MediaKind::Title => "title",
                super::MediaKind::Music => "music",
                super::MediaKind::Track => "track",
                super::MediaKind::Other => "other"
            }})).collect::<Vec<_>>()}),
        Reply::Play(stream) => json!({"kind":"play","title":stream.title,"video":stream.url,
            "releaseYear":stream.release_year.map(|year| year.to_string()),"artwork":stream.title_artwork(),
            "header":stream.header,"value":stream.value,"position":stream.position,"music":stream.music,"expectsAudio":stream.expects_audio,
            "files":files(&stream.files),
            "artist":stream.artist,"album":stream.album,"cover":stream.cover}),
        Reply::Exit => json!({"kind":"exit"}),
        Reply::Failed => json!({"kind":"failed"}),
        Reply::Storage => json!({"kind":"storage"}),
    }
}

/// Only the chosen file's validated text tracks cross the transport boundary.
/// spec: docs/specs/tv-library.spec.md#external-subtitles
fn files(tracks: &[super::TextFile]) -> Vec<Value> {
    tracks
        .iter()
        .map(|file| {
            json!({"url":file.url,"format":file.format,
        "forced":file.forced,"hearingImpaired":file.hearing_impaired,
        "name":file.name.as_deref().or(file.language.as_deref()).unwrap_or(file.format),
        "language":file.language.as_deref().unwrap_or("und"),"automatic":false})
        })
        .collect()
}

/// Bind plans once for both queue and discovery opens.
/// spec: docs/specs/tv-library.spec.md#direct-versions
/// spec: docs/specs/tv-library.spec.md#playback-identity
fn play(viewer: &mut Viewer, store: &mut ProfileStore, mut stream: Box<super::Stream>) -> Value {
    let scope = viewer.timeline.as_ref().and_then(|(provider, _)| {
        let origin = match provider.as_str() {
            "plex" => Origin::Plex,
            "jellyfin" => Origin::Jellyfin,
            _ => return None,
        };
        let source = origin.source(store, viewer.id)?;
        Some(super::lineup::playback_scope(
            source,
            &stream.playback_group,
        ))
    });
    viewer.siblings = None;
    viewer.neighbors = None;
    viewer.versions = std::mem::take(&mut stream.versions);
    viewer.selected_version = 0;
    viewer.converted = false;
    let mut value = encode(Reply::Play(stream));
    if let (Some(scope), Some(fields)) = (scope, value.as_object_mut()) {
        drop(fields.insert("playbackScope".into(), json!(scope)));
    }
    if !viewer.versions.is_empty()
        && let Some(fields) = value.as_object_mut()
    {
        let labels = viewer
            .versions
            .iter()
            .map(|v| json!({"height":v.height, "detail":v.detail}))
            .collect::<Vec<_>>();
        drop(fields.insert("versions".into(), json!(labels)));
    }
    value
}

impl Worker {
    /// Resolve IDs from stored rows rather than trusting the presentation.
    fn select(&mut self, owner: ProfileId) -> Option<Value> {
        let profiles = self.store.list().ok()?;
        let profile = profiles.iter().find(|profile| profile.id == owner)?;
        let preferences = self.store.preferences(owner).ok()?;
        if let Some(previous) = self
            .active
            .as_mut()
            .and_then(|viewer| viewer.jellyfin.transport())
        {
            previous.cancel_job();
        }
        if let Some(previous) = self
            .active
            .as_mut()
            .and_then(|viewer| viewer.plex.transport())
        {
            previous.cancel_job();
        }
        // spec: docs/specs/tv-prefetch.spec.md#library-worker
        let selected = match warm::promote(&mut self.spare, owner) {
            Some(spare) => spare,
            None => new_viewer(&self.device, owner),
        };
        warm::discard(self.active.replace(selected));
        Some(
            json!({"kind":"selected","id":owner.0,"name":profile.display_name,"preferences":preferences}),
        )
    }

    /// Start a route's read on the spare sessions. Never changes the selected viewer.
    /// spec: docs/specs/tv-prefetch.spec.md#library-worker
    fn warm(&mut self, input: &Value, owner: ProfileId, term: &str) -> Value {
        let started = warm::Intent::warm(input, term)
            .zip(input.get("query").and_then(Value::as_u64))
            .is_some_and(|(intent, generation)| {
                warm::warm(
                    self.active.as_ref(),
                    &mut self.spare,
                    owner,
                    intent,
                    (generation, worker_time()),
                    &self.directory,
                    || {
                        let stored = self.store.list().ok()?.iter().any(|p| p.id == owner);
                        stored.then(|| new_viewer(&self.device, owner))
                    },
                )
            });
        json!({"kind": if started {"warming"} else {"idle"}})
    }

    /// Answer a fresh route request from a matching prefetched read, exactly like a poll of it.
    /// Any other fresh route read retires the viewer's prefetch state and continues normally.
    /// spec: docs/specs/tv-prefetch.spec.md#library-worker
    fn hand_over(
        &mut self,
        input: &Value,
        action: &str,
        owner: ProfileId,
        term: &str,
    ) -> Option<Value> {
        if !matches!(action, "home" | "find" | "catalog")
            || input.get("more").and_then(Value::as_bool) == Some(true)
        {
            return None;
        }
        let claimed = warm::Intent::fresh(action, input, term)
            .zip(input.get("query").and_then(Value::as_u64))
            .and_then(|(intent, host)| {
                warm::claim(
                    &mut self.active,
                    &mut self.spare,
                    owner,
                    &intent,
                    (host, worker_time()),
                )
            });
        let viewer = self.active.as_mut().filter(|viewer| viewer.id == owner)?;
        let Some(generation) = claimed else {
            // A fresh route read supersedes the prefetched read and its alias.
            viewer.prefetch.forget();
            return None;
        };
        if action == "home" && home_collection(input) == Some(Shelf::Mixed) {
            viewer.catalog.hidden = hidden_groups(input);
        }
        discover(
            viewer,
            &self.directory,
            &json!({"query": generation}),
            "pollSearch",
            "",
        )
    }

    /// spec: docs/specs/tv-library.spec.md#sessions
    fn profiles(&mut self, term: &str) -> Option<Value> {
        let mut list = self.store.picker().ok()?;
        if list.is_empty() {
            list.push(PickerProfile {
                profile: self.store.create(term).ok()?,
                appearance: Ok(Appearance::default()),
            });
        }
        let rows = list
            .into_iter()
            .map(|row| {
                let appearance = row.appearance.ok();
                json!({
                    "id": row.profile.id.0,
                    "name": row.profile.display_name,
                    "avatar": appearance.map(|a| a.avatar),
                    "primary_color": appearance.map(|a| a.primary_color),
                })
            })
            .collect::<Vec<_>>();
        Some(json!({"kind":"profiles","rows":rows}))
    }

    /// Serialize profile changes, grant saves and catalogue requests.
    /// spec: docs/specs/tv-library.spec.md#sessions
    fn handle(&mut self, input: &Value, current: &dyn Fn() -> bool) -> Option<Value> {
        let action = input.get("action")?.as_str()?;
        let term = input.get("term")?.as_str()?;
        let owner = ProfileId(input.get("owner")?.as_u64()?);
        // Every later use of `query` and `previous` sees the prefetch generation.
        // spec: docs/specs/tv-prefetch.spec.md#library-worker
        let aliased = self
            .active
            .as_ref()
            .filter(|viewer| viewer.id == owner)
            .and_then(|viewer| viewer.prefetch.translate(input));
        let input = aliased.as_ref().unwrap_or(input);
        if action == "warm" {
            return Some(self.warm(input, owner, term));
        }
        if action == "setWatched" {
            // spec: docs/specs/tv-prefetch.spec.md#handover
            for viewer in [&mut self.active, &mut self.spare].into_iter().flatten() {
                if viewer.id == owner {
                    viewer.prefetch.expire();
                }
            }
        }
        if let Some(reply) = self.hand_over(input, action, owner, term) {
            return Some(reply);
        }
        self.route(input, action, term, owner, current)
    }

    /// Route one screen action for the selected viewer.
    /// spec: docs/specs/tv-library.spec.md#sessions
    fn route(
        &mut self,
        input: &Value,
        action: &str,
        term: &str,
        owner: ProfileId,
        current: &dyn Fn() -> bool,
    ) -> Option<Value> {
        match action {
            "profiles" => return self.profiles(term),
            "select" => return self.select(owner),
            "create" => {
                let id = self.store.create(term).ok()?.id;
                return self.select(id);
            }
            _ => {}
        }
        let viewer = self.active.as_mut().filter(|v| v.id == owner)?;
        match action {
            "services" => return services(&mut self.store, input, owner),
            "rename" => {
                self.store.rename(owner, term).ok()?;
                return Some(json!({"kind":"renamed","name":term.trim()}));
            }
            "preferences" => {
                let preferences = serde_json::from_value(input.get("preferences")?.clone()).ok()?;
                self.store.save_preferences(owner, &preferences).ok()?;
                return Some(json!({"kind":"saved","preferences":preferences}));
            }
            "shortcut" => return open_shortcut(viewer, &mut self.store, term),
            "queue" => return queue::handle(viewer, &mut self.store, input),
            "recent" | "clearRecent" => {
                if action == "clearRecent" {
                    self.store.clear_searches(owner).ok()?;
                }
                return Some(json!({"kind":"recent","terms":self.store.searches(owner).ok()?}));
            }
            "setWatched" => return set_watched(viewer, input),
            "cancelCatalog" => {
                if viewer.catalog.read.is_some()
                    && viewer.query.as_ref()?.0 == input.get("query")?.as_u64()?
                {
                    viewer
                        .catalog
                        .cancelled
                        .store(true, std::sync::atomic::Ordering::Relaxed);
                    viewer.query = None;
                }
                return Some(json!({"kind":"cancelled"}));
            }
            "home" | "find" | "catalog" | "pollSearch" => {
                if action == "find" {
                    self.store.remember_search(owner, term).ok()?;
                }
                return discover(viewer, &self.directory, input, action, term);
            }
            _ => {}
        }
        if action == "lyrics" || action == "cue" {
            return lyric_frame(viewer, input, action == "lyrics");
        }
        if action == "delivery" || action == "retire" {
            return delivery(viewer, input, action == "retire");
        }
        if action == "neighbors" {
            return neighbors(viewer, &mut self.store, input);
        }
        if action == "siblings" {
            return siblings(viewer, &mut self.store, input);
        }
        if action == "timeline" {
            return report(viewer, input);
        }
        let index = input
            .get("index")?
            .as_u64()
            .and_then(|n| usize::try_from(n).ok());
        let query = input.get("query").and_then(Value::as_u64);
        if action == "artwork" {
            return artwork(viewer, input.get("provider")?.as_str()?, index?, query);
        }
        if query.is_some() && (action != "open" || viewer.query.as_ref().map(|q| q.0) != query) {
            return None;
        }
        let request = command(action, term, index, current)?;
        let provider = input.get("provider")?.as_str()?;
        if matches!(
            request,
            Request::Forget | Request::Pair(_) | Request::Server(_)
        ) {
            viewer.catalog = catalog::Browser::default();
            viewer.query = None;
        }
        let reply = navigate(viewer, &mut self.store, provider, query, index, request)?;
        if let Reply::Play(stream) = reply {
            viewer.lyrics = None;
            viewer.timeline = input
                .get("session")
                .and_then(Value::as_str)
                .map(|id| (provider.to_owned(), id.to_owned()));
            return Some(play(viewer, &mut self.store, stream));
        }
        Some(encode_collection(viewer, &mut self.store, provider, reply))
    }
}

/// Report which grants the viewer holds, never the credentials.
/// screen: docs/screens/tv-settings.screen.md#behaviours
/// spec: docs/specs/youtube-source.spec.md#device-authorization
fn services(store: &mut ProfileStore, input: &Value, owner: ProfileId) -> Option<Value> {
    use yaai_profile_store::grants::{ClientId, Provider};
    let raw_youtube = input.get("youtube")?.as_str()?;
    let discover = input
        .get("youtubeDiscover")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let youtube = if raw_youtube.is_empty() && discover {
        #[cfg(target_os = "android")]
        {
            ClientId(crate::youtube::resolved_client_id(store, owner).unwrap_or_default())
        }
        #[cfg(not(target_os = "android"))]
        {
            ClientId(String::new())
        }
    } else {
        ClientId(raw_youtube.to_owned())
    };
    let twitch = ClientId(input.get("twitch")?.as_str()?.to_owned());
    let mut saved = |provider| {
        store
            .load_grant(owner, provider)
            .ok()
            .map(|grant| grant.is_some())
    };
    Some(json!({
        "plex": saved(Provider::Plex),
        "jellyfin": saved(Provider::Jellyfin),
        "youtube": if youtube.0.is_empty() { Some(false) } else { saved(Provider::YouTube(&youtube)) },
        "twitch": if twitch.0.is_empty() { Some(false) } else { saved(Provider::Twitch(&twitch)) }
    }))
}

/// Attempt every matched copy even if one server is unavailable.
/// spec: docs/specs/tv-library.spec.md#unified-library
fn set_watched(viewer: &mut Viewer, input: &Value) -> Option<Value> {
    use super::search::Choice;
    let generation = input.get("query")?.as_u64()?;
    if viewer.query.as_ref()?.0 != generation {
        return None;
    }
    let index = usize::try_from(input.get("index")?.as_u64()?).ok()?;
    let watched = input.get("watched")?.as_bool()?;
    let targets = viewer.catalog.watch_targets.get(index)?;
    let mut complete = !targets.is_empty();
    for target in targets {
        complete &= match *target {
            Choice::Plex(i) => viewer
                .plex
                .selection(generation, i)
                .and_then(|s| s.set_watched(i, watched)),
            Choice::Jellyfin(i) => viewer
                .jellyfin
                .selection(generation, i)
                .and_then(|s| s.set_watched(i, watched)),
        }
        .is_some();
    }
    Some(json!({"kind":"watchResult","complete":complete}))
}

/// Resolve direct playback only against the active session and its verified ordered group.
/// spec: docs/specs/tv-library.spec.md#queue
fn neighbors(viewer: &mut Viewer, store: &mut ProfileStore, input: &Value) -> Option<Value> {
    let verb = input.get("verb")?.as_str()?;
    if verb == "resume" {
        let next = input.get("next")?.as_str()?;
        let saved = viewer.continuation.as_ref()?;
        if input.get("session")? != &saved.session || next.is_empty() || next == saved.session {
            return None;
        }
        let origin = Origin::verified(store, viewer.id, saved.source)?;
        let saved = viewer.continuation.take()?;
        return play_member(viewer, store, origin.name(), &saved.key, next, None);
    }
    let (provider, session) = viewer.timeline.as_ref()?;
    if input.get("session")? != session {
        return None;
    }
    if verb == "list" {
        if viewer.neighbors.is_none() {
            viewer.neighbors = match provider.as_str() {
                "plex" => viewer.plex.transport()?.neighbors(),
                "jellyfin" => viewer.jellyfin.transport()?.neighbors(),
                _ => return None,
            };
        }
        let order = viewer.neighbors.as_ref()?;
        viewer.continuation = order.step(true).and_then(|key| {
            let origin = match provider.as_str() {
                "plex" => Origin::Plex,
                "jellyfin" => Origin::Jellyfin,
                _ => return None,
            };
            Some(Continuation {
                session: session.clone(),
                source: origin.source(store, viewer.id)?,
                key: key.to_owned(),
            })
        });
        return Some(json!({"previous":order.has_previous(),"next":order.has_next()}));
    }
    let forward = match verb {
        "next" => true,
        "previous" => false,
        _ => return None,
    };
    let next = input.get("next")?.as_str()?;
    if next.is_empty() || next == session {
        return None;
    }
    let order = viewer.neighbors.as_ref()?;
    let key = order.step(forward)?.to_owned();
    let source = provider.clone();
    let clock = input
        .get("duration")
        .and_then(Value::as_u64)
        .filter(|ms| *ms > 0)
        .and_then(|ms| {
            Some(super::FinalClock {
                session: session.clone(),
                position: std::time::Duration::from_millis(input.get("position")?.as_u64()?),
                duration: std::time::Duration::from_millis(ms),
            })
        });
    play_member(viewer, store, &source, &key, next, clock)
}

/// Resolve only a position returned for this exact playing session.
/// spec: docs/specs/tv-library.spec.md#queue
fn siblings(viewer: &mut Viewer, store: &mut ProfileStore, input: &Value) -> Option<Value> {
    let (provider, session) = viewer.timeline.as_ref()?;
    if input.get("session")? != session {
        return None;
    }
    let verb = input.get("verb")?.as_str()?;
    if verb == "list" {
        if viewer.siblings.is_none() {
            viewer.siblings = match provider.as_str() {
                "plex" => viewer.plex.transport()?.siblings(),
                "jellyfin" => viewer.jellyfin.transport()?.siblings(),
                _ => return None,
            };
        }
        let names = viewer
            .siblings
            .as_ref()?
            .iter()
            .map(|row| &row.title)
            .collect::<Vec<_>>();
        return Some(json!({"titles":names}));
    }
    let index = usize::try_from(input.get("index")?.as_u64()?).ok()?;
    let row = viewer.siblings.as_ref()?.get(index)?;
    if verb == "artwork" {
        return match provider.as_str() {
            "plex" => viewer.plex.transport()?.queue_artwork(&row.key, row.kind),
            "jellyfin" => viewer
                .jellyfin
                .transport()?
                .queue_artwork(&row.key, row.kind),
            _ => None,
        };
    }
    if verb != "play" {
        return None;
    }
    let next = input.get("next")?.as_str()?;
    if next.is_empty() || next == session {
        return None;
    }
    let key = row.key.clone();
    play_member(viewer, store, &provider.clone(), &key, next, None)
}

/// Bind a fresh transport for a server-owned key without editing the saved queue.
/// spec: docs/specs/tv-library.spec.md#queue
fn play_member(
    viewer: &mut Viewer,
    store: &mut ProfileStore,
    provider: &str,
    key: &str,
    next: &str,
    clock: Option<super::FinalClock>,
) -> Option<Value> {
    let reply = match provider {
        "plex" => viewer.plex.transport()?.step(key, clock),
        "jellyfin" => viewer.jellyfin.transport()?.step(key, clock),
        _ => return None,
    };
    let Reply::Play(stream) = reply else {
        return None;
    };
    let source = provider.to_owned();
    viewer.timeline = Some((source.clone(), next.to_owned()));
    viewer.lyrics = None;
    let mut response = play(viewer, store, stream);
    let fields = response.as_object_mut()?;
    drop(fields.insert("session".into(), json!(next)));
    drop(fields.insert("provider".into(), json!(source)));
    Some(response)
}

/// spec: docs/specs/tv-library.spec.md#discovery
fn open_shortcut(viewer: &mut Viewer, store: &mut ProfileStore, token: &str) -> Option<Value> {
    let (provider, _) = token.split_once(':')?;
    viewer.query = None;
    let reply = match provider {
        "plex" => viewer.plex.browse().map_or(Reply::Failed, |session| {
            shortcuts::open(session, Origin::Plex, store, viewer.id, token)
        }),
        "jellyfin" => viewer.jellyfin.browse().map_or(Reply::Failed, |session| {
            shortcuts::open(session, Origin::Jellyfin, store, viewer.id, token)
        }),
        _ => return None,
    };
    Some(encode_collection(viewer, store, provider, reply))
}

/// Attach display context without exposing the navigation stack.
/// spec: docs/specs/tv-library.spec.md#browse
fn encode_collection(
    viewer: &mut Viewer,
    store: &mut ProfileStore,
    provider: &str,
    reply: Reply,
) -> Value {
    let Reply::Page(rows, ..) = &reply else {
        return encode(reply);
    };
    let context = match provider {
        "plex" => viewer.plex.transport().map(|s| {
            (
                s.heading(),
                shortcuts::keys(s, Origin::Plex, store, viewer.id, rows.len()),
            )
        }),
        "jellyfin" => viewer.jellyfin.transport().map(|s| {
            (
                s.heading(),
                shortcuts::keys(s, Origin::Jellyfin, store, viewer.id, rows.len()),
            )
        }),
        _ => None,
    };
    let mut value = encode(reply);
    if let (Some((heading, pins)), Some(fields)) = (context, value.as_object_mut()) {
        if let Some(title) = heading {
            drop(fields.insert("heading".into(), json!(title)));
        }
        if let Some(keys) = pins {
            drop(fields.insert("shortcuts".into(), json!(keys)));
        }
    }
    value
}

/// Resolve the row and retire a consumed search before returning its replacement.
// spec: docs/specs/tv-library.spec.md#search
fn navigate(
    viewer: &mut Viewer,
    store: &mut ProfileStore,
    provider: &str,
    query: Option<u64>,
    index: Option<usize>,
    request: Request<'_>,
) -> Option<Reply> {
    let reply = match (provider, query) {
        ("plex", Some(token)) => viewer
            .plex
            .activate(token, index?, |s| s.request(store, request)),
        ("jellyfin", Some(token)) => viewer
            .jellyfin
            .activate(token, index?, |s| s.request(store, request)),
        ("plex", None) => viewer
            .plex
            .browse()
            .map_or(Reply::Failed, |s| s.request(store, request)),
        ("jellyfin", None) => viewer
            .jellyfin
            .browse()
            .map_or(Reply::Failed, |s| s.request(store, request)),
        _ => return None,
    };
    if query.is_some() && matches!(reply, Reply::Page(..)) {
        viewer.query = None;
    }
    Some(reply)
}

/// Authorize artwork from a current server item, never a URL from the caller.
/// spec: docs/specs/tv-library.spec.md#browse
fn artwork(viewer: &mut Viewer, provider: &str, index: usize, query: Option<u64>) -> Option<Value> {
    if query.is_some() && viewer.query.as_ref().map(|q| q.0) != query {
        return None;
    }
    let primary = query.is_none()
        || viewer
            .catalog
            .prefers_primary(viewer.query.as_ref().and_then(|q| q.2));
    match provider {
        "plex" => match query {
            Some(token) => viewer.plex.selection(token, index),
            None => viewer.plex.transport(),
        }?
        .artwork(index, primary),
        "jellyfin" => match query {
            Some(token) => viewer.jellyfin.selection(token, index),
            None => viewer.jellyfin.transport(),
        }?
        .artwork(index, primary),
        _ => None,
    }
}

/// Start a generation or poll an existing one without waiting on a server.
/// spec: docs/specs/tv-library.spec.md#unified-library
fn discover(
    viewer: &mut Viewer,
    directory: &Path,
    input: &Value,
    action: &str,
    term: &str,
) -> Option<Value> {
    let generation = input.get("query")?.as_u64()?;
    if action == "catalog" {
        if input.get("more").and_then(Value::as_bool) == Some(true) {
            let previous = input.get("previous")?.as_u64()?;
            let pages = [viewer.plex.page(previous)?, viewer.jellyfin.page(previous)?];
            if !pages
                .iter()
                .any(|page| matches!(page, Reply::Page(_, true, _)))
            {
                return None;
            }
        }
        viewer
            .catalog
            .begin(term, input, viewer.query.as_ref().map(|query| query.0))?;
        viewer.query = Some((generation, String::new(), None));
    } else if action == "home" {
        let collection = home_collection(input)?;
        viewer.catalog = catalog::Browser::default();
        if collection == Shelf::Mixed {
            viewer.catalog.hidden = hidden_groups(input);
        }
        viewer.query = Some((generation, String::new(), Some(collection)));
    } else if action == "find" {
        viewer.catalog = catalog::Browser::default();
        viewer.query = Some((generation, term.to_owned(), None));
    }
    let (current, text, collection) = viewer.query.as_ref()?;
    if *current != generation {
        return None;
    }
    if let Some(read) = &viewer.catalog.read {
        catalog::poll(
            &mut viewer.plex,
            generation,
            directory,
            read,
            &viewer.catalog.cancelled,
            |route| &route.plex,
        );
        catalog::poll(
            &mut viewer.jellyfin,
            generation,
            directory,
            read,
            &viewer.catalog.cancelled,
            |route| &route.jellyfin,
        );
    } else {
        viewer.plex.poll(generation, text, *collection, directory);
        viewer
            .jellyfin
            .poll(generation, text, *collection, directory);
    }
    Some(results(viewer, generation))
}

/// Reconcile only completed pages of this query. No server handles leave Rust.
/// spec: docs/specs/tv-library.spec.md#search
fn results(viewer: &mut Viewer, generation: u64) -> Value {
    let replies = [
        viewer.plex.page(generation),
        viewer.jellyfin.page(generation),
    ];
    let [plex, jellyfin] = replies.map(|reply| match reply {
        Some(Reply::Page(rows, _, _)) => rows.as_slice(),
        _ => &[],
    });
    if matches!(viewer.catalog.read, Some(catalog::Read::Home))
        && replies.iter().all(Option::is_some)
    {
        viewer.catalog.categories = catalog::categories(
            viewer
                .plex
                .available()
                .filter(|s| s.connected())
                .map_or(&[], Source::roots),
            viewer
                .jellyfin
                .available()
                .filter(|s| s.connected())
                .map_or(&[], Source::roots),
        );
    }
    let names: Vec<_> = viewer
        .catalog
        .categories
        .iter()
        .map(|entry| entry.0.clone())
        .collect();
    let term = viewer.query.as_ref().map_or("", |query| query.1.as_str());
    let rows = if viewer.catalog.read.is_some() && replies.iter().any(Option::is_none) {
        Vec::new()
    } else {
        viewer.catalog.rows(generation, term, plex, jellyfin)
    };
    let more = replies
        .iter()
        .any(|reply| matches!(reply, Some(Reply::Page(_, true, _))));
    let states = replies.map(|reply| match reply {
        None => "pending",
        Some(Reply::Page(..)) => "ready",
        Some(Reply::Connect | Reply::Servers(_)) => "offline",
        Some(_) => "failed",
    });
    json!({"kind":"results","rows":rows,"states":states,"categories":names,"more":more})
}

/// Render the current cue and its neighbors only for this session.
/// spec: docs/specs/tv-library.spec.md#lyrics
fn lyric_frame(viewer: &mut Viewer, input: &Value, load: bool) -> Option<Value> {
    use std::time::Duration;
    let (provider, session) = viewer.timeline.as_ref()?;
    if input.get("session")? != session || input.get("provider")? != provider {
        return None;
    }
    if load && viewer.lyrics.is_none() {
        viewer.lyrics = match provider.as_str() {
            "jellyfin" => viewer.jellyfin.transport()?.timed_lyrics(),
            "plex" => viewer.plex.transport()?.timed_lyrics(),
            _ => None,
        }
        .filter(|lyrics| !lyrics.is_empty());
    }
    let Some(lyrics) = &viewer.lyrics else {
        return Some(json!({"kind":"unavailable"}));
    };
    let position = Duration::from_millis(input.get("position")?.as_u64()?);
    let duration = Duration::from_millis(input.get("duration")?.as_u64()?);
    let limit = (!duration.is_zero()).then_some(duration);
    let (cue, previous, next) = lyrics.context_at(position, limit);
    let Some(line) = lyrics.at(position, limit) else {
        return Some(json!({"kind":"gap","cue":cue,"previous":previous,"next":next}));
    };
    let word = line.word.and_then(|word| {
        let from = line.text.get(..word.range.start)?.encode_utf16().count();
        let to = line.text.get(..word.range.end)?.encode_utf16().count();
        Some([from, to])
    });
    Some(
        json!({"kind":"line","text":line.text,"word":word,"progress":line.progress,
        "cue":cue,"previous":previous,"next":next}),
    )
}

/// Accept only an operation on the current viewer’s current library video.
/// spec: docs/specs/tv-library.spec.md#plex-video-compatibility
/// spec: docs/specs/tv-library.spec.md#jellyfin-video-compatibility
fn delivery(viewer: &mut Viewer, input: &Value, retire: bool) -> Option<Value> {
    let (provider, session) = viewer.timeline.as_ref()?;
    if input.get("session")? != session {
        return None;
    }
    if retire {
        match provider.as_str() {
            "plex" => viewer.plex.transport()?.cancel_job(),
            "jellyfin" => viewer.jellyfin.transport()?.cancel_job(),
            _ => return None,
        }
        viewer.timeline = None;
        viewer.versions.clear();
        return Some(json!({"kind":"saved"}));
    }
    let job = input.get("job")?.as_str()?;
    if job.eq_ignore_ascii_case(session) {
        return None;
    }
    let mode = input.get("mode")?.as_str()?;
    if mode == "version" {
        return change_version(viewer, input);
    }
    if viewer.selected_version != 0 && (mode != "audio" || viewer.converted) {
        return None;
    }
    let result = match provider.as_str() {
        "plex" => {
            let file = viewer
                .versions
                .get(viewer.selected_version)
                .map(|v| v.url.as_str());
            viewer.plex.transport()?.delivery(mode, job, file)?
        }
        "jellyfin" => viewer.jellyfin.transport()?.delivery(
            mode,
            job,
            session,
            input.get("position").and_then(Value::as_u64),
            input.get("audio").and_then(|pair| {
                Some((
                    usize::try_from(pair.get(0)?.as_u64()?).ok()?,
                    usize::try_from(pair.get(1)?.as_u64()?).ok()?,
                ))
            }),
        )?,
        _ => return None,
    };
    if result.get("kind")?.as_str()? == "delivery" {
        viewer.converted = mode != "direct";
    }
    Some(result)
}

/// Caller has checked the host session. No file locator is accepted from Android.
/// spec: docs/specs/tv-library.spec.md#direct-versions
fn change_version(viewer: &mut Viewer, input: &Value) -> Option<Value> {
    let (provider, session) = viewer.timeline.as_ref()?;
    let index = usize::try_from(input.get("version")?.as_u64()?).ok()?;
    let version = viewer.versions.get(index)?;
    let mut position = input.get("position").and_then(Value::as_u64);
    if viewer.converted {
        if viewer.selected_version == 0 {
            return None;
        }
        let job = input.get("job")?.as_str()?;
        let direct = match provider.as_str() {
            "plex" => viewer.plex.transport()?.delivery("direct", job, None)?,
            "jellyfin" => viewer.jellyfin.transport()?.delivery(
                "direct",
                job,
                session,
                position.take(),
                None,
            )?,
            _ => return None,
        };
        if direct.get("kind")? != "delivery" {
            return None;
        }
        viewer.converted = false;
    }
    match (provider.as_str(), version.reporting.as_deref()) {
        ("jellyfin", Some((active, clock))) => viewer
            .jellyfin
            .transport()?
            .select_version(active, clock, session, position)?,
        ("plex", None) => {}
        _ => return None,
    }
    viewer.selected_version = index;
    Some(
        json!({"kind":"delivery","video":version.url, "files":files(&version.files),
        "expectsAudio":version.expects_audio}),
    )
}

/// Only the last resolved title can update its playback position.
/// spec: docs/specs/tv-library.spec.md#timeline
fn report(viewer: &mut Viewer, input: &Value) -> Option<Value> {
    use yaai_plex_source::PlaybackState;
    let session = input.get("session")?.as_str()?;
    let provider = input.get("provider")?.as_str()?;
    let (expected_provider, expected_session) = viewer.timeline.as_ref()?;
    if expected_provider != provider || expected_session != session {
        return None;
    }
    let state = match input.get("state")?.as_str()? {
        "playing" => PlaybackState::Playing,
        "paused" => PlaybackState::Paused,
        "stopped" => PlaybackState::Stopped,
        _ => return None,
    };
    let position = input.get("position")?.as_u64()?;
    let duration = input.get("duration")?.as_u64()?;
    let ok = match provider {
        "plex" => viewer
            .plex
            .transport()?
            .report(state, position, duration, session),
        "jellyfin" => {
            use super::jellyfin::PlaybackState as JellyfinState;
            let observed = match state {
                PlaybackState::Playing => JellyfinState::Playing,
                PlaybackState::Paused => JellyfinState::Paused,
                PlaybackState::Stopped => JellyfinState::Stopped,
            };
            let worker = viewer.jellyfin.transport()?;
            worker.report(observed, position, duration, session)
        }
        _ => return None,
    };
    if state == PlaybackState::Stopped {
        viewer.timeline = None;
        viewer.versions.clear();
        viewer.lyrics = None;
    }
    Some(json!({"kind":if ok {"saved"} else {"failed"}}))
}

/// All inputs are JVM-owned strings for this call. The result is a new local reference.
/// Bound to one private native method with the same argument types.
#[expect(unsafe_code, reason = "JNI entry point")]
#[unsafe(no_mangle)]
extern "system" fn Java_os_yaai_tv_HomeActivity_library<'local>(
    mut unowned: EnvUnowned<'local>,
    host: JObject<'local>,
    directory: JString<'local>,
    device: JString<'local>,
    message: JString<'local>,
) -> JString<'local> {
    unowned
        .with_env(|env| {
            let result = WORKER
                .with(|cell| {
                    let mut slot = cell.borrow_mut();
                    if slot.is_none() {
                        let store = ProfileStore::open(Path::new(&directory.to_string())).ok()?;
                        *slot = Some(Worker {
                            store,
                            directory: directory.to_string().into(),
                            device: device.to_string(),
                            active: None,
                            spare: None,
                        });
                    }
                    let input: Value = serde_json::from_str(&message.to_string()).ok()?;
                    let ticket = input.get("pairingTicket").and_then(Value::as_i64);
                    slot.as_mut()?.handle(&input, &|| {
                        ticket.is_some_and(|id| {
                            env.with_local_frame(2, |frame| {
                                frame
                                    .call_method(
                                        &host,
                                        jni::jni_str!("pairingCurrent"),
                                        jni::jni_sig!("(J)Z"),
                                        &[jni::JValue::Long(id)],
                                    )?
                                    .z()
                            })
                            .unwrap_or(false)
                        })
                    })
                })
                .unwrap_or_else(|| encode(Reply::Storage));
            JString::from_str(env, result.to_string())
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}
