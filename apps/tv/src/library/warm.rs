//! Spare library sessions that read a likely route ahead of its activation, and the handover
//! that gives the prefetched read to the selected viewer.
//! spec: docs/specs/tv-prefetch.spec.md#library-worker
use serde_json::{Value, json};
use std::{
    path::Path,
    thread::Builder,
    time::{Duration, Instant},
};
use yaai_services::queue::ProfileId;

/// A prefetched result is taken only this long after the read was requested. The request time
/// precedes arrival, so the bound never serves a result older than the spec's 60 seconds.
/// spec: docs/specs/tv-prefetch.spec.md#handover
const FRESH_FOR: Duration = Duration::from_secs(60);

/// The screen route a prefetch reproduces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Route {
    /// Library-backed Home shelves.
    Home,
    /// Library Home (empty term) or one category section.
    Catalog,
}

/// The exact read a route starts. Two intents match only when every field is equal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Intent {
    /// Home or catalog.
    route: Route,
    /// Catalog section name. Empty for Home and Library Home.
    term: String,
    /// Home shelf name. Empty for catalog routes.
    shelf: String,
}

impl Intent {
    /// Parse a `warm` request. Only the route's own fields take part in the match.
    pub(super) fn warm(input: &Value, term: &str) -> Option<Self> {
        Self::parse(input.get("route")?.as_str()?, input, term)
    }

    /// The read a fresh screen request starts. A continuation, a folder descent or a shuffle
    /// is never prefetched, so it has no intent.
    pub(super) fn fresh(action: &str, input: &Value, term: &str) -> Option<Self> {
        let flag = |key| input.get(key).and_then(Value::as_bool) == Some(true);
        let path = input
            .get("path")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if flag("more") || flag("shuffle") || !path.is_empty() {
            return None;
        }
        Self::parse(action, input, term)
    }

    /// Map a route name and its fields to an intent.
    fn parse(route: &str, input: &Value, term: &str) -> Option<Self> {
        match route {
            "home" => Some(Self {
                route: Route::Home,
                term: String::new(),
                shelf: input.get("shelf")?.as_str()?.to_owned(),
            }),
            "catalog" => Some(Self {
                route: Route::Catalog,
                term: term.to_owned(),
                shelf: String::new(),
            }),
            _ => None,
        }
    }

    /// A category section needs the selected viewer's settled category list.
    /// spec: docs/specs/tv-prefetch.spec.md#library-worker
    pub(super) const fn section(&self) -> bool {
        matches!(self.route, Route::Catalog) && !self.term.is_empty()
    }

    /// Action, request and term that start this read under `generation`, exactly as the
    /// screen would send them.
    pub(super) fn request(&self, generation: u64) -> (&'static str, Value, &str) {
        match self.route {
            Route::Home => (
                "home",
                json!({"query": generation, "shelf": self.shelf}),
                "",
            ),
            Route::Catalog => ("catalog", json!({"query": generation}), &self.term),
        }
    }
}

/// The prefetched read a viewer holds until a matching route takes it.
#[derive(Debug)]
struct Signature {
    /// What was read.
    intent: Intent,
    /// Prefetch generation the read runs under.
    generation: u64,
    /// When the warm request reached the worker.
    arrived: Instant,
}

/// Maps the generation the screen uses after a handover to the prefetch generation that
/// owns the rows.
#[derive(Clone, Copy, Debug)]
struct Alias {
    /// Generation of the route request that took the prefetched read.
    host: u64,
    /// Generation of the prefetched read.
    warm: u64,
}

/// Per-viewer prefetch state: at most one untaken read and one alias.
#[derive(Debug, Default)]
pub(super) struct Prefetch {
    /// Untaken prefetched read.
    signature: Option<Signature>,
    /// Active after a handover until the next fresh route request.
    alias: Option<Alias>,
}

impl Prefetch {
    /// The generation of an untaken read for `intent` that is still fresh at `now`.
    fn matching(&self, intent: &Intent, now: Instant) -> Option<u64> {
        self.signature
            .as_ref()
            .filter(|s| {
                s.intent == *intent && now.saturating_duration_since(s.arrived) <= FRESH_FOR
            })
            .map(|s| s.generation)
    }

    /// A fresh route read supersedes both the untaken read and the alias.
    pub(super) fn forget(&mut self) {
        *self = Self::default();
    }

    /// A viewer write makes an untaken read stale. The alias stays, so the screen can still
    /// reload the rows it is showing.
    /// spec: docs/specs/tv-prefetch.spec.md#handover
    pub(super) fn expire(&mut self) {
        self.signature = None;
    }

    /// Rewrite `query` and `previous` from the route's generation to the prefetched one, so
    /// every later action resolves against the rows that were handed over. `None` when the
    /// request names no aliased generation.
    pub(super) fn translate(&self, input: &Value) -> Option<Value> {
        let alias = self.alias?;
        let mut rewritten: Option<Value> = None;
        for key in ["query", "previous"] {
            if input.get(key).and_then(Value::as_u64) == Some(alias.host)
                && let Some(fields) = rewritten
                    .get_or_insert_with(|| input.clone())
                    .as_object_mut()
            {
                drop(fields.insert(key.to_owned(), json!(alias.warm)));
            }
        }
        rewritten
    }
}

/// One set of Plex and Jellyfin sessions as the handover sees it.
pub(super) trait Sessions: Send + 'static {
    /// Profile the sessions belong to.
    fn owner(&self) -> ProfileId;
    /// Prefetch state.
    fn prefetch(&self) -> &Prefetch;
    /// Mutable prefetch state.
    fn prefetch_mut(&mut self) -> &mut Prefetch;
    /// A playback timeline is live on these sessions.
    fn playing(&self) -> bool;
    /// A provider is still lent to a read. Reclaims finished loans first.
    fn busy(&mut self) -> bool;
    /// Generation of the viewer's current read.
    fn current(&self) -> Option<u64>;
    /// A settled provider of `generation` failed. An offline provider is a result, not a failure.
    fn failed(&self, generation: u64) -> bool;
    /// Copy another viewer's settled category list. False when it has none.
    fn adopt_categories(&mut self, from: &Self) -> bool;
    /// Start the read the route starts. False when the route rejects the request.
    fn read(&mut self, directory: &Path, intent: &Intent, generation: u64) -> bool;
    /// Stop superseded reads at their next cancellation check.
    fn retire(&mut self);
}

/// The prefetch generation a viewer can hand over for `intent`, joining a running read.
/// spec: docs/specs/tv-prefetch.spec.md#handover
fn ready<V: Sessions>(viewer: &V, intent: &Intent, now: Instant) -> Option<u64> {
    let generation = viewer.prefetch().matching(intent, now)?;
    (viewer.current() == Some(generation) && !viewer.failed(generation)).then_some(generation)
}

/// Start `intent` on the spare sessions for `owner`. True when a read was started or an
/// identical fresh one exists. The active viewer is only read, never changed.
/// spec: docs/specs/tv-prefetch.spec.md#library-worker
/// spec: docs/specs/tv-prefetch.spec.md#limits
pub(super) fn warm<V: Sessions>(
    active: Option<&V>,
    spare: &mut Option<V>,
    owner: ProfileId,
    intent: Intent,
    (generation, now): (u64, Instant),
    directory: &Path,
    build: impl FnOnce() -> Option<V>,
) -> bool {
    if active.is_some_and(Sessions::playing) {
        return false;
    }
    let selected = active.filter(|viewer| viewer.owner() == owner);
    let joined = |viewer: &V| viewer.owner() == owner && ready(viewer, &intent, now).is_some();
    if selected.is_some_and(joined) || spare.as_ref().is_some_and(joined) {
        return true;
    }
    if spare.as_mut().is_some_and(Sessions::busy) {
        return false;
    }
    if intent.section() && selected.is_none() {
        return false;
    }
    if spare.as_ref().is_some_and(|viewer| viewer.owner() != owner) {
        discard(spare.take());
    }
    if spare.is_none() {
        *spare = build();
    }
    let Some(viewer) = spare.as_mut() else {
        return false;
    };
    if intent.section() && !selected.is_some_and(|from| viewer.adopt_categories(from)) {
        return false;
    }
    // The read below replaces whatever the spare held.
    viewer.prefetch_mut().forget();
    if !viewer.read(directory, &intent, generation) {
        return false;
    }
    viewer.prefetch_mut().signature = Some(Signature {
        intent,
        generation,
        arrived: now,
    });
    true
}

/// Give a matching prefetched read to the selected viewer of `owner` and alias the route's
/// generation `host` to it. Returns the prefetch generation to poll. Spare sessions become
/// the viewer's and the previous ones become the spare.
/// spec: docs/specs/tv-prefetch.spec.md#library-worker
pub(super) fn claim<V: Sessions>(
    active: &mut Option<V>,
    spare: &mut Option<V>,
    owner: ProfileId,
    intent: &Intent,
    (host, now): (u64, Instant),
) -> Option<u64> {
    let viewer = active.as_mut().filter(|viewer| viewer.owner() == owner)?;
    // Row indices of a live timeline belong to these sessions. Read normally instead.
    if viewer.playing() {
        return None;
    }
    // Reclaim finished loans so a settled failure is visible below.
    let _ = viewer.busy();
    let generation = if let Some(generation) = ready(viewer, intent, now) {
        generation
    } else {
        let candidate = spare.as_mut().filter(|spare| spare.owner() == owner)?;
        let _ = candidate.busy();
        let generation = ready(candidate, intent, now)?;
        std::mem::swap(viewer, candidate);
        candidate.retire();
        candidate.prefetch_mut().forget();
        generation
    };
    let state = viewer.prefetch_mut();
    state.signature = None;
    state.alias = Some(Alias {
        host,
        warm: generation,
    });
    Some(generation)
}

/// Take the spare for the newly selected `owner`. A spare of any other profile is discarded.
/// spec: docs/specs/tv-prefetch.spec.md#library-worker
pub(super) fn promote<V: Sessions>(spare: &mut Option<V>, owner: ProfileId) -> Option<V> {
    let taken = spare.take();
    if taken.as_ref().is_some_and(|viewer| viewer.owner() == owner) {
        return taken;
    }
    discard(taken);
    None
}

/// Drop a replaced set of sessions off the library thread. Dropping joins any provider read
/// still holding a session, and each read is bounded by its provider's request deadline, so
/// the detached thread ends on its own and owns nothing else.
/// spec: docs/specs/tv-prefetch.spec.md#library-worker
pub(super) fn discard<V: Send + 'static>(viewer: Option<V>) {
    let Some(viewer) = viewer else {
        return;
    };
    // ! If the thread cannot start, the closure and its sessions drop here: a bounded wait
    // beats leaking an authenticated session.
    drop(
        Builder::new()
            .name("library-discard".into())
            .spawn(move || drop(viewer)),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    /// Viewer double. `label` tells which set of sessions sits in which place.
    struct Fake {
        /// Identity of this set.
        label: &'static str,
        /// Owning profile.
        owner: ProfileId,
        /// Prefetch state under test.
        prefetch: Prefetch,
        /// Timeline present.
        playing: bool,
        /// A provider is lent to a read.
        busy: bool,
        /// Current read generation.
        current: Option<u64>,
        /// Settled categories.
        categories: Vec<&'static str>,
        /// Reads started on this set, in order.
        reads: Vec<(Intent, u64)>,
        /// Signals when the set is dropped.
        dropped: Option<mpsc::Sender<&'static str>>,
        /// Blocks the drop until released.
        hold: Option<mpsc::Receiver<()>>,
    }

    impl Fake {
        /// An idle set of sessions for `owner`.
        fn new(label: &'static str, owner: u64) -> Self {
            Self {
                label,
                owner: ProfileId(owner),
                prefetch: Prefetch::default(),
                playing: false,
                busy: false,
                current: None,
                categories: Vec::new(),
                reads: Vec::new(),
                dropped: None,
                hold: None,
            }
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            if let Some(hold) = self.hold.take() {
                let _ = hold.recv();
            }
            if let Some(dropped) = self.dropped.take() {
                let _ = dropped.send(self.label);
            }
        }
    }

    impl Sessions for Fake {
        fn owner(&self) -> ProfileId {
            self.owner
        }
        fn prefetch(&self) -> &Prefetch {
            &self.prefetch
        }
        fn prefetch_mut(&mut self) -> &mut Prefetch {
            &mut self.prefetch
        }
        fn playing(&self) -> bool {
            self.playing
        }
        fn busy(&mut self) -> bool {
            self.busy
        }
        fn current(&self) -> Option<u64> {
            self.current
        }
        fn failed(&self, _: u64) -> bool {
            false
        }
        fn adopt_categories(&mut self, from: &Self) -> bool {
            if from.categories.is_empty() {
                return false;
            }
            self.categories.clone_from(&from.categories);
            true
        }
        fn read(&mut self, _: &Path, intent: &Intent, generation: u64) -> bool {
            self.reads.push((intent.clone(), generation));
            self.current = Some(generation);
            true
        }
        fn retire(&mut self) {}
    }

    /// One fixed base instant. Every test moves time only by adding to it.
    #[expect(
        clippy::disallowed_methods,
        reason = "BP-RUST-075: Instant has no constructor; tests add explicit offsets to one sample"
    )]
    fn epoch() -> Instant {
        Instant::now()
    }

    /// The Home intent the screen sends for mixed shelves.
    fn home() -> Intent {
        Intent::fresh("home", &json!({"query": 1, "shelf": "mixed"}), "").expect("home")
    }

    /// Warm `intent` for profile 1 at `now` under generation 50.
    fn warm_home(active: Option<&Fake>, spare: &mut Option<Fake>, now: Instant) -> bool {
        warm(
            active,
            spare,
            ProfileId(1),
            home(),
            (50, now),
            Path::new("."),
            || Some(Fake::new("spare", 1)),
        )
    }

    /// spec: docs/specs/tv-prefetch.spec.md#handover
    #[test]
    fn a_prefetched_route_matches_only_itself_and_only_for_sixty_seconds() {
        let start = epoch();
        let warmed =
            Intent::warm(&json!({"route": "home", "shelf": "mixed"}), "").expect("warm intent");
        assert_eq!(
            warmed,
            home(),
            "warm and fresh Home must describe the same read"
        );
        let mut spare = None;
        assert!(warm_home(None, &mut spare, start));
        let state = &spare.as_ref().expect("spare built").prefetch;
        assert_eq!(
            state.matching(&home(), start.checked_add(FRESH_FOR).expect("clock")),
            Some(50)
        );
        let late = start
            .checked_add(FRESH_FOR + Duration::from_secs(1))
            .expect("clock");
        assert_eq!(
            state.matching(&home(), late),
            None,
            "an expired read is never taken"
        );
        let music = Intent::fresh("home", &json!({"shelf": "music"}), "").expect("music");
        assert_eq!(
            state.matching(&music, start),
            None,
            "another shelf is different content"
        );
        let section = Intent::fresh("catalog", &json!({}), "Films").expect("section");
        assert_eq!(state.matching(&section, start), None);
        assert!(Intent::fresh("catalog", &json!({"more": true}), "").is_none());
        assert!(Intent::fresh("catalog", &json!({"path": "p1"}), "").is_none());
        assert!(Intent::fresh("find", &json!({}), "x").is_none());
    }

    /// spec: docs/specs/tv-prefetch.spec.md#library-worker
    #[test]
    fn after_a_handover_the_route_generation_resolves_to_the_prefetched_one() {
        let now = epoch();
        let mut active = Some(Fake::new("active", 1));
        let mut spare = None;
        assert!(warm_home(active.as_ref(), &mut spare, now));
        assert_eq!(
            claim(&mut active, &mut spare, ProfileId(1), &home(), (7, now)),
            Some(50)
        );
        let state = &active.as_ref().expect("active").prefetch;
        let open = state
            .translate(&json!({"action": "open", "query": 7, "index": 2}))
            .expect("aliased query");
        assert_eq!(open, json!({"action": "open", "query": 50, "index": 2}));
        let more = state
            .translate(&json!({"query": 8, "previous": 7}))
            .expect("aliased previous");
        assert_eq!(more, json!({"query": 8, "previous": 50}));
        assert!(state.translate(&json!({"query": 9})).is_none());
    }

    /// spec: docs/specs/tv-prefetch.spec.md#handover
    #[test]
    fn a_viewer_write_expires_untaken_reads_but_keeps_the_shown_alias() {
        let now = epoch();
        let mut active = Some(Fake::new("active", 1));
        let mut spare = None;
        assert!(warm_home(active.as_ref(), &mut spare, now));
        assert_eq!(
            claim(&mut active, &mut spare, ProfileId(1), &home(), (7, now)),
            Some(50)
        );
        assert!(warm_home(active.as_ref(), &mut spare, now));
        for viewer in [&mut active, &mut spare].into_iter().flatten() {
            viewer.prefetch.expire();
        }
        assert!(claim(&mut active, &mut spare, ProfileId(1), &home(), (8, now)).is_none());
        let state = &active.as_ref().expect("active").prefetch;
        assert_eq!(
            state.translate(&json!({"query": 7})),
            Some(json!({"query": 50}))
        );
    }

    /// spec: docs/specs/tv-prefetch.spec.md#library-worker
    #[test]
    fn a_matching_route_swaps_the_spare_in_and_keeps_the_old_sessions_as_spare() {
        let now = epoch();
        let mut active = Some(Fake::new("active", 1));
        let mut spare = None;
        assert!(warm_home(active.as_ref(), &mut spare, now));
        assert_eq!(
            claim(&mut active, &mut spare, ProfileId(1), &home(), (7, now)),
            Some(50)
        );
        assert_eq!(active.as_ref().map(|v| v.label), Some("spare"));
        assert_eq!(spare.as_ref().map(|v| v.label), Some("active"));
        assert!(
            claim(&mut active, &mut spare, ProfileId(1), &home(), (8, now)).is_none(),
            "a prefetched result is taken at most once"
        );
    }

    /// spec: docs/specs/tv-prefetch.spec.md#library-worker
    #[test]
    fn selecting_the_spare_profile_promotes_it_and_another_profile_discards_it() {
        let now = epoch();
        let mut spare = None;
        assert!(warm_home(None, &mut spare, now));
        let mut active = promote(&mut spare, ProfileId(1));
        assert_eq!(active.as_ref().map(|v| v.label), Some("spare"));
        assert!(spare.is_none());
        assert_eq!(
            claim(&mut active, &mut spare, ProfileId(1), &home(), (3, now)),
            Some(50),
            "the promoted viewer hands over its own read"
        );
        let (sender, dropped) = mpsc::channel();
        let mut other = Fake::new("other", 2);
        other.dropped = Some(sender);
        let mut spare = Some(other);
        assert!(promote(&mut spare, ProfileId(1)).is_none());
        assert!(spare.is_none());
        assert_eq!(dropped.recv().expect("discarded"), "other");
    }

    /// spec: docs/specs/tv-prefetch.spec.md#library-worker
    #[test]
    fn a_viewer_with_a_playback_timeline_never_hands_over() {
        let now = epoch();
        let mut active = Some(Fake::new("active", 1));
        let mut spare = None;
        assert!(warm_home(active.as_ref(), &mut spare, now));
        if let Some(viewer) = active.as_mut() {
            viewer.playing = true;
        }
        assert!(claim(&mut active, &mut spare, ProfileId(1), &home(), (7, now)).is_none());
        assert_eq!(active.as_ref().map(|v| v.label), Some("active"));
        assert!(
            !warm_home(active.as_ref(), &mut Some(Fake::new("idle", 1)), now),
            "no prefetch starts during playback"
        );
    }

    /// spec: docs/specs/tv-prefetch.spec.md#library-worker
    #[test]
    fn a_warm_request_leaves_the_active_query_and_reads_unchanged() {
        let now = epoch();
        let mut viewer = Fake::new("active", 1);
        viewer.current = Some(5);
        viewer.categories = vec!["Films"];
        let active = Some(viewer);
        let mut spare = None;
        let section = Intent::warm(&json!({"route": "catalog"}), "Films").expect("section");
        assert!(warm(
            active.as_ref(),
            &mut spare,
            ProfileId(1),
            section.clone(),
            (60, now),
            Path::new("."),
            || Some(Fake::new("spare", 1)),
        ));
        let viewer = active.as_ref().expect("active");
        assert_eq!(viewer.current, Some(5));
        assert_eq!(viewer.reads, []);
        assert!(viewer.prefetch.signature.is_none());
        let spare = spare.expect("spare");
        assert_eq!(spare.reads, [(section, 60)]);
        assert_eq!(
            spare.categories,
            ["Films"],
            "a section reuses the settled list"
        );
    }

    /// spec: docs/specs/tv-prefetch.spec.md#library-worker
    #[test]
    fn the_spare_starts_the_same_request_the_route_sends() {
        let home = home();
        let (action, input, term) = home.request(50);
        assert_eq!((action, term), ("home", ""));
        assert_eq!(input, json!({"query": 50, "shelf": "mixed"}));
        let section =
            Intent::warm(&json!({"route": "catalog", "shelf": "mixed"}), "Films").expect("section");
        assert_eq!(
            section,
            Intent::fresh("catalog", &json!({"query": 4}), "Films").expect("fresh")
        );
        let (action, input, term) = section.request(51);
        assert_eq!((action, term), ("catalog", "Films"));
        assert_eq!(input, json!({"query": 51}));
    }

    /// spec: docs/specs/tv-prefetch.spec.md#limits
    #[test]
    fn a_busy_spare_starts_nothing_else() {
        let mut busy = Fake::new("busy", 2);
        busy.busy = true;
        let mut spare = Some(busy);
        assert!(!warm_home(None, &mut spare, epoch()));
        let spare = spare.expect("kept");
        assert_eq!(spare.label, "busy", "a running read is left to finish");
        assert_eq!(spare.reads, []);
    }

    /// spec: docs/specs/tv-prefetch.spec.md#library-worker
    #[test]
    fn a_section_without_a_settled_category_list_does_nothing() {
        let section = Intent::warm(&json!({"route": "catalog"}), "Films").expect("section");
        let mut spare = None;
        let active = Fake::new("active", 1);
        let started = warm(
            Some(&active),
            &mut spare,
            ProfileId(1),
            section,
            (60, epoch()),
            Path::new("."),
            || Some(Fake::new("spare", 1)),
        );
        assert!(!started);
        assert!(spare.is_none_or(|viewer| viewer.reads.is_empty()));
    }

    /// spec: docs/specs/tv-prefetch.spec.md#library-worker
    #[test]
    fn discarding_sessions_never_waits_for_their_reads() {
        let (release, hold) = mpsc::channel();
        let (sender, dropped) = mpsc::channel();
        let mut viewer = Fake::new("busy", 1);
        viewer.hold = Some(hold);
        viewer.dropped = Some(sender);
        discard(Some(viewer));
        assert!(dropped.try_recv().is_err(), "the drop runs off this thread");
        release.send(()).expect("release");
        assert_eq!(dropped.recv().expect("dropped"), "busy");
    }
}
