//! One bounded operation per provider. The serial library executor polls completions,
//! so a slow server cannot hold the other server's results hostage.
//! spec: docs/specs/tv-library.spec.md#search
#[cfg(any(target_os = "android", test))]
use super::mixed::Group;
use super::{Reply, Request, Row, Session, Shelf};
use std::{
    path::Path,
    thread::{Builder, JoinHandle},
};
use yaai_profile_store::ProfileStore;
use yaai_services::identity::{Candidate, Episode, Kind, reconcile};

/// Preserve incomplete coordinates as ineligible evidence.
pub(super) fn episode(season: Option<u32>, first: Option<u32>, last: Option<u32>) -> Kind {
    Kind::Episode(season.zip(first).map(|(season, first)| Episode {
        season,
        first,
        last: last.unwrap_or(first),
    }))
}

/// Exclude fuzzy household matches unrelated to the visible text. Preserve
/// non-Latin letters and numbers, and accept punctuation in place of spaces.
/// screen: docs/screens/tv-search.screen.md
#[must_use]
pub fn relevant(row: &Row, term: &str) -> bool {
    let visible = [&row.title, &row.detail].map(|field| {
        let mut joined = String::with_capacity(field.len());
        let mut starts = Vec::new();
        let mut after_letter = false;
        for c in field.chars() {
            if c.is_ascii_alphabetic() && !after_letter {
                starts.push(joined.len());
            }
            after_letter = c.is_ascii_alphabetic();
            if c.is_alphanumeric() {
                joined.extend(c.to_lowercase());
            }
        }
        (joined, starts)
    });
    let mut words = term
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .peekable();
    if words.peek().is_none() {
        return row.title.contains(term) || row.detail.contains(term);
    }
    words.all(|word| {
        let lower = word.to_lowercase();
        visible.iter().any(|(field, starts)| {
            if word.bytes().all(|b| b.is_ascii_alphabetic()) {
                starts.iter().any(|&offset| {
                    field
                        .get(offset..)
                        .is_some_and(|tail| tail.starts_with(&lower))
                })
            } else {
                field.contains(&lower)
            }
        })
    })
}

/// Index in the original server response, independent of visual order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    /// Plex row.
    Plex(usize),
    /// Jellyfin row.
    Jellyfin(usize),
}

/// Keep all unmatched items, including music and folders. Match by reference
/// because even identical provider records may have distinct row positions.
#[must_use]
pub fn groups(plex: &[Row], jellyfin: &[Row]) -> Vec<Vec<Choice>> {
    grouped(entries(plex, jellyfin).filter(|(_, row)| row.shelf.is_none()))
}

/// Assign provider indices before filtering hidden shelves or repeated titles.
fn entries<'a>(plex: &'a [Row], jellyfin: &'a [Row]) -> impl Iterator<Item = (Choice, &'a Row)> {
    plex.iter()
        .enumerate()
        .map(|(i, r)| (Choice::Plex(i), r))
        .chain(
            jellyfin
                .iter()
                .enumerate()
                .map(|(i, r)| (Choice::Jellyfin(i), r)),
        )
}

/// Reconcile each distinct provider item once.
fn grouped<'a>(entries: impl Iterator<Item = (Choice, &'a Row)>) -> Vec<Vec<Choice>> {
    let mut evidence = Vec::<Candidate>::new();
    let mut choices = Vec::new();
    let mut output = Vec::new();
    for (offset, (choice, row)) in entries.enumerate() {
        if let Some(candidate) = &row.candidate {
            evidence.push(candidate.clone());
            choices.push((offset, choice));
        } else {
            output.push((offset, vec![choice]));
        }
    }
    for group in reconcile(&evidence) {
        let mut positions = group.into_iter().filter_map(|item| {
            let index = evidence
                .iter()
                .position(|other| std::ptr::eq(item, other))?;
            choices.get(index).copied()
        });
        if let Some((offset, first)) = positions.next() {
            output.push((
                offset,
                std::iter::once(first)
                    .chain(positions.map(|(_, c)| c))
                    .collect(),
            ));
        }
    }
    output.sort_unstable_by_key(|(index, _)| *index);
    output.into_iter().map(|(_, group)| group).collect()
}

/// Align single-source rows before their next shared title without changing
/// source priority or the original indices. Plex breaks conflicting orders.
/// spec: docs/specs/tv-library.spec.md#discovery
#[must_use]
pub fn home_groups(groups: Vec<Vec<Choice>>) -> Vec<Vec<Choice>> {
    let mut ordered = Vec::with_capacity(groups.len());
    let (single, primary): (Vec<_>, Vec<_>) = groups
        .into_iter()
        .partition(|group| matches!(group.as_slice(), [Choice::Jellyfin(_)]));
    let mut pending = single.into_iter().peekable();
    for group in primary {
        if let [Choice::Plex(_), Choice::Jellyfin(shared)] = group.as_slice() {
            while let Some(earlier) = pending.next_if(
                |row| matches!(row.as_slice(), [Choice::Jellyfin(index)] if index < shared),
            ) {
                ordered.push(earlier);
            }
        }
        ordered.push(group);
    }
    ordered.extend(pending);
    ordered
}

/// Reconcile distinct visible choices across mixed shelves, keeping the first occurrence.
/// spec: docs/specs/tv-library.spec.md#discovery
#[cfg(any(target_os = "android", test))]
pub(super) fn discovery_groups(
    plex: &[Row],
    jellyfin: &[Row],
    hidden: &[Group],
) -> Vec<Vec<Choice>> {
    let mut seen = std::collections::HashSet::new();
    let mut visible = entries(plex, jellyfin)
        .filter(|(_, row)| row.shelf.is_none_or(|s| !hidden.contains(&s)))
        .peekable();
    if visible.peek().is_none_or(|(_, row)| row.shelf.is_none()) {
        return home_groups(grouped(visible));
    }
    let mut rows = visible.collect::<Vec<_>>();
    rows.sort_by_key(|(_, row)| row.shelf);
    let groups = grouped(rows.into_iter().filter(|(_, row)| {
        row.candidate
            .as_ref()
            .is_none_or(|item| seen.insert((item.source, &item.title)))
    }));
    let mut shelves = std::collections::BTreeMap::new();
    for group in groups {
        let shelf = group
            .first()
            .and_then(|choice| match *choice {
                Choice::Plex(i) => plex.get(i),
                Choice::Jellyfin(i) => jellyfin.get(i),
            })
            .and_then(|row| row.shelf);
        shelves.entry(shelf).or_insert_with(Vec::new).push(group);
    }
    shelves.into_values().flat_map(home_groups).collect()
}

/// An exclusive loan. A superseding query waits only for the running operation,
/// never for intermediate queries. Dropping joins on the background library thread.
pub struct Slot<S> {
    /// Available outside a network call.
    session: Option<S>,
    /// Generation and owned worker.
    job: Option<(u64, JoinHandle<(S, Reply)>)>,
    /// Latest completed page belonging to the viewer.
    result: Option<(u64, Reply)>,
}

impl<S> Drop for Slot<S> {
    fn drop(&mut self) {
        if let Some((_, handle)) = self.job.take() {
            let _ = handle.join();
        }
    }
}

impl<S: Session + Send + 'static> Slot<S> {
    /// Own a fresh viewer-scoped session.
    pub const fn new(session: S) -> Self {
        Self {
            session: Some(session),
            job: None,
            result: None,
        }
    }

    /// Reclaim a completed session without waiting on network I/O.
    fn collect(&mut self) {
        if self.job.as_ref().is_some_and(|(_, job)| job.is_finished())
            && let Some((generation, job)) = self.job.take()
        {
            if let Ok((session, reply)) = job.join() {
                self.session = Some(session);
                if self.result.is_none() {
                    self.result = Some((generation, reply));
                }
            } else if self.result.is_none() {
                self.result = Some((generation, Reply::Failed));
            }
        }
    }

    /// A search still owns the provider. Reclaim finished jobs even after the UI stopped polling.
    /// spec: docs/specs/tv-library.spec.md#queue
    pub fn busy(&mut self) -> bool {
        self.collect();
        self.job.is_some()
    }

    /// Playback reporting does not change the current row mapping.
    pub fn transport(&mut self) -> Option<&mut S> {
        self.collect();
        self.session.as_mut()
    }

    /// Mutating a navigation stack invalidates any earlier search indices.
    pub fn browse(&mut self) -> Option<&mut S> {
        self.collect();
        self.result = None;
        self.session.as_mut()
    }

    /// Refuse indices from stale, failed or incomplete requests.
    pub fn selection(&mut self, generation: u64, index: usize) -> Option<&mut S> {
        let (token, Reply::Page(rows, _, _)) = self.result.as_ref()? else {
            return None;
        };
        if *token != generation || index >= rows.len() {
            return None;
        }
        self.session.as_mut()
    }

    /// A folder replaces the provider's rows even if presentation was cancelled.
    /// spec: docs/specs/tv-library.spec.md#search
    pub fn activate(
        &mut self,
        generation: u64,
        index: usize,
        open: impl FnOnce(&mut S) -> Reply,
    ) -> Reply {
        let reply = self
            .selection(generation, index)
            .map_or(Reply::Failed, open);
        if matches!(reply, Reply::Page(..)) {
            self.result = None;
        }
        reply
    }

    /// Read completed rows without exposing stream data.
    pub fn page(&self, generation: u64) -> Option<&Reply> {
        self.result
            .as_ref()
            .filter(|(token, _)| *token == generation)
            .map(|(_, reply)| reply)
    }

    /// Launch only the latest requested generation. A dropped viewer never
    /// publishes a completion, and provider requests enforce their own deadlines.
    pub fn poll(
        &mut self,
        generation: u64,
        term: &str,
        collection: Option<Shelf>,
        directory: &Path,
    ) {
        let query = term.to_owned();
        self.start(generation, directory, None, move |session, store, _| {
            let request = collection.map_or(Request::Search(&query), Request::Collection);
            session.request(store, request)
        });
    }

    /// Lend a provider only when it has finished its previous read. Never run a
    /// superseded operation that was waiting for a loan.
    /// spec: docs/specs/tv-library.spec.md#unified-library
    pub(super) fn start(
        &mut self,
        generation: u64,
        directory: &Path,
        previous: Option<u64>,
        read: impl FnOnce(&mut S, &mut ProfileStore, Option<Reply>) -> Reply + Send + 'static,
    ) {
        self.collect();
        if self.page(generation).is_some() || self.job.is_some() {
            return;
        }
        // Only a continuation may retain the exact page whose cursor it uses.
        // The loan owns it while actions for that generation are unavailable.
        let prior = self.result.take().and_then(|(token, reply)| {
            (previous == Some(token) && matches!(reply, Reply::Page(_, true, _))).then_some(reply)
        });
        if previous.is_some() && prior.is_none() {
            self.result = Some((generation, Reply::Failed));
            return;
        }
        let Some(mut session) = self.session.take() else {
            self.result = Some((generation, Reply::Failed));
            return;
        };
        let path = directory.to_owned();
        let task = Builder::new().spawn(move || {
            let result = ProfileStore::open(&path).map_or(Reply::Storage, |mut store| {
                let root = if session.connected() {
                    None
                } else if previous.is_some() {
                    // A continuation is bound to the original authenticated cursor.
                    return Reply::Connect;
                } else {
                    let reply = session.request(&mut store, Request::Restore);
                    if !matches!(reply, Reply::Page(..)) {
                        return reply;
                    }
                    Some(reply)
                };
                let reply = read(&mut session, &mut store, root);
                if matches!(reply, Reply::Page(..)) {
                    session.retain_current();
                }
                reply
            });
            let result = if session.connected() && matches!(result, Reply::Failed | Reply::Storage)
            {
                prior.unwrap_or(result)
            } else {
                result
            };
            (session, result)
        });
        match task {
            Ok(handle) => self.job = Some((generation, handle)),
            Err(_) => self.result = Some((generation, Reply::Failed)),
        }
    }

    /// Inspect visible metadata only after returning the whole session.
    #[cfg(target_os = "android")]
    pub(super) fn available(&self) -> Option<&S> {
        self.session.as_ref()
    }

    /// A server with no matching root has no work. An older read can finish
    /// without holding this category open or replacing the empty branch.
    #[cfg(any(target_os = "android", test))]
    pub(super) fn absent(&mut self, generation: u64) {
        self.result = Some((generation, Reply::Page(Vec::new(), false, 0)));
    }

    /// Keep the prior source indices when only the other server has more items.
    /// spec: docs/specs/tv-library.spec.md#unified-library
    #[cfg(any(target_os = "android", test))]
    pub(super) fn advance(&mut self, previous: u64, generation: u64) -> bool {
        let Some((token, result)) = self.result.as_mut() else {
            return false;
        };
        if *token == previous && !matches!(result, Reply::Page(_, true, _)) {
            *token = generation;
        }
        *token == generation
    }
}

impl<S> std::fmt::Debug for Slot<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Slot([redacted])")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use yaai_repositories::TitleId;
    use yaai_services::{
        identity::{ExternalIds, ImdbId},
        queue::{ProfileId, SourceId},
    };

    /// Matching keys may be identical across two servers.
    fn movie(source: u64, year: u16) -> Row {
        Row {
            info: super::super::catalog::Info::default(),
            shelf: None,
            section: None,
            title: "Film".into(),
            detail: String::new(),
            playable: true,
            kind: super::super::MediaKind::Title,
            candidate: Some(Candidate {
                source: SourceId(source),
                title: TitleId::new("42").expect("key"),
                kind: Kind::Movie,
                ids: ExternalIds {
                    imdb: Some(ImdbId("tt0123456".into())),
                    ..ExternalIds::default()
                },
                year: Some(year),
                edition: None,
                version: None,
            }),
        }
    }

    /// spec: docs/specs/tv-library.spec.md#discovery
    #[test]
    fn mixed_shelves_keep_one_movie_with_both_original_source_indices() {
        let mut resume = movie(1, 2001);
        resume.shelf = Some(Group::Resume);
        let mut recent = movie(1, 2001);
        recent.shelf = Some(Group::Recent);
        let mut shared = movie(2, 2001);
        shared.shelf = Some(Group::Recent);
        let mut suggestion = movie(2, 2001);
        suggestion.shelf = Some(Group::ForYou);
        assert_eq!(
            discovery_groups(&[resume, recent], &[shared, suggestion], &[]),
            vec![vec![Choice::Plex(0), Choice::Jellyfin(0)]]
        );
    }

    /// spec: docs/specs/tv-library.spec.md#unified-library
    #[test]
    fn library_prefers_a_valid_resume_then_picture_height_without_losing_offsets() {
        use super::super::catalog::{Browser, preference};
        use std::time::Duration;
        let mut browser = Browser::default();
        browser
            .begin("", &serde_json::json!({}), None)
            .expect("home");
        let mut plex = movie(1, 2020);
        let mut jellyfin = movie(2, 2020);
        let length = Some(Duration::from_secs(90));
        plex.info.preference = preference(length, length, Some(720));
        jellyfin.info.preference = preference(None, length, Some(1080));
        let rows = browser.rows(
            7,
            "",
            std::slice::from_ref(&plex),
            std::slice::from_ref(&jellyfin),
        );
        assert_eq!(rows.len(), 1);
        assert_eq!(
            rows[0]["choices"],
            serde_json::json!([{"provider":"jellyfin","index":0},{"provider":"plex","index":0}])
        );
        plex.info.preference = preference(Some(Duration::from_secs(5)), length, Some(720));
        let rows = browser.rows(8, "", &[plex], &[jellyfin]);
        assert_eq!(rows[0]["choices"][0]["provider"], "plex");
    }

    /// screen: docs/screens/tv-search.screen.md
    #[test]
    fn filter_fuzzy_artist_matches_but_keep_credited_and_multilingual_titles() {
        let mut row = movie(1, 2020);
        row.title = "MONTERO".into();
        row.detail = "Lil Nas X".into();
        assert!(!relevant(&row, "NASA"));
        assert!(relevant(&row, "nas montero"));
        row.title = "東京 – Part II".into();
        assert!(relevant(&row, "東京 part-ii"));
        assert!(!relevant(&row, "!!!"));
    }

    /// screen: docs/screens/tv-search.screen.md#data
    #[test]
    fn nasa_excludes_nanasawa_without_losing_initialisms_or_unspaced_titles() {
        let mut row = movie(1, 2020);
        row.title = "Shin Nanasawa".into();
        assert!(!relevant(&row, "NASA"));
        for title in [
            "N.A.S.A.",
            "About NASA’s launch",
            "NASA",
            "A NASA-funded mission",
        ] {
            row.title = title.into();
            assert!(relevant(&row, "NASA"));
        }
        row.title = "新東京物語 S01E04".into();
        assert!(relevant(&row, "東京 04"));
    }

    /// spec: docs/specs/tv-library.spec.md#discovery
    #[test]
    fn preserve_watched_order_around_shared_titles() {
        use Choice::{Jellyfin, Plex};
        let mut earlier = movie(2, 2019);
        earlier.candidate = None;
        let merged = groups(&[movie(1, 2020)], &[earlier, movie(2, 2020)]);
        assert_eq!(
            home_groups(merged),
            [vec![Jellyfin(0)], vec![Plex(0), Jellyfin(1)]]
        );
        let conflict = vec![
            vec![Plex(0), Jellyfin(2)],
            vec![Plex(1), Jellyfin(0)],
            vec![Jellyfin(1)],
            vec![Jellyfin(3)],
        ];
        assert_eq!(
            home_groups(conflict),
            [
                vec![Jellyfin(1)],
                vec![Plex(0), Jellyfin(2)],
                vec![Plex(1), Jellyfin(0)],
                vec![Jellyfin(3)]
            ]
        );
    }

    /// spec: docs/specs/tv-library.spec.md#search
    #[test]
    fn original_indices_survive_missing_evidence_and_conflicts() {
        use Choice::{Jellyfin, Plex};
        let mut folder = movie(1, 2020);
        folder.candidate = None;
        let plex = [folder, movie(1, 2020)];
        assert_eq!(groups(&plex, &[]), [vec![Plex(0)], vec![Plex(1)]]);
        assert_eq!(
            groups(&plex, &[movie(2, 2020)]),
            [vec![Plex(0)], vec![Plex(1), Jellyfin(0)]]
        );
        assert_eq!(
            groups(&plex, &[movie(2, 2021)]),
            [vec![Plex(0)], vec![Plex(1)], vec![Jellyfin(0)]]
        );
    }

    /// spec: docs/specs/tv-library.spec.md#queue
    #[test]
    fn cancelled_search_lends_the_session_only_until_completion() {
        let session = super::super::jellyfin::Jellyfin::new(ProfileId(1), "test".into());
        let (release, wait) = std::sync::mpsc::channel();
        let job = std::thread::spawn(move || {
            wait.recv().expect("released");
            (session, Reply::Failed)
        });
        let mut slot = Slot {
            job: Some((4, job)),
            session: None,
            result: None,
        };
        assert!(slot.busy());
        assert!(slot.transport().is_none());
        release.send(()).expect("release");
        while !slot.job.as_ref().expect("loan").1.is_finished() {
            std::thread::yield_now();
        }
        assert!(!slot.busy());
        assert!(slot.transport().is_some());
        assert!(matches!(slot.page(4), Some(Reply::Failed)));
        assert!(slot.page(5).is_none());
    }

    /// spec: docs/specs/tv-library.spec.md#search
    #[test]
    fn opening_a_folder_retires_indices_before_any_presentation() {
        let mut slot = Slot::new(super::super::jellyfin::Jellyfin::new(
            ProfileId(1),
            "test".into(),
        ));
        slot.result = Some((4, Reply::Page(vec![movie(2, 2020)], false, 0)));
        assert!(matches!(
            slot.activate(4, 0, |_| Reply::Failed),
            Reply::Failed
        ));
        assert!(matches!(
            slot.activate(4, 0, |_| Reply::Page(vec![movie(3, 2021)], false, 0)),
            Reply::Page(..)
        ));
        assert!(slot.page(4).is_none());
        assert!(slot.selection(4, 0).is_none());
        assert!(slot.browse().is_some());
    }

    /// spec: docs/specs/tv-library.spec.md#unified-library
    #[test]
    fn a_late_read_never_replaces_a_newer_category_with_no_matching_branch() {
        let session = super::super::jellyfin::Jellyfin::new(ProfileId(1), "test".into());
        let (release, wait) = std::sync::mpsc::channel();
        let job = std::thread::spawn(move || {
            wait.recv().expect("released");
            (session, Reply::Page(vec![movie(2, 2001)], false, 0))
        });
        let mut slot = Slot {
            job: Some((5, job)),
            session: None,
            result: None,
        };
        slot.absent(6);
        assert!(matches!(slot.page(6), Some(Reply::Page(rows, false, _)) if rows.is_empty()));
        release.send(()).expect("release");
        while slot.busy() {
            std::thread::yield_now();
        }
        assert!(slot.page(5).is_none());
        assert!(matches!(slot.page(6), Some(Reply::Page(rows, false, _)) if rows.is_empty()));
    }

    /// spec: docs/specs/tv-library.spec.md#search
    #[test]
    fn stale_or_out_of_range_indices_never_select_a_session() {
        let mut slot = Slot::new(super::super::jellyfin::Jellyfin::new(
            ProfileId(1),
            "test".into(),
        ));
        slot.result = Some((4, Reply::Page(vec![movie(2, 2020)], false, 0)));
        assert!(slot.selection(3, 0).is_none());
        assert!(slot.selection(4, 1).is_none());
        assert!(slot.selection(4, 0).is_some());
        assert!(slot.browse().is_some());
        assert!(slot.selection(4, 0).is_none());
    }
}
