//! Viewer-owned Library routes. Server keys never round-trip through the host.
//! spec: docs/specs/tv-library.spec.md#unified-library
use super::{Reply, Request, Session, search::Slot};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::{path::Path, time::Duration};
use yaai_jellyfin_source::catalogue::ItemId;
use yaai_plex_source::{ItemKey, LibraryKey};
use yaai_profile_store::ProfileStore;

/// One server's validated request. A caller can select only published routes.
#[derive(Clone, PartialEq, Eq)]
pub(super) enum Target {
    /// Complete numbered Home show on Plex.
    PlexEpisodes(ItemKey),
    /// Complete numbered Home show on Jellyfin.
    JellyfinEpisodes(ItemId),
    /// Plex section.
    Section(LibraryKey),
    /// Plex show, season or music folder.
    Media(ItemKey),
    /// Plex collection (distinct endpoint).
    Members(ItemKey),
    /// Jellyfin folder or series.
    Children(ItemId),
    /// Queried only after this server returned collections.
    Collections,
}

impl Target {
    /// Home show cards open all episodes while other show links retain season navigation.
    fn episodes(&self) -> Self {
        match self {
            Self::Media(id) => Self::PlexEpisodes(id.clone()),
            Self::Children(id) => Self::JellyfinEpisodes(id.clone()),
            Self::PlexEpisodes(_)
            | Self::JellyfinEpisodes(_)
            | Self::Section(_)
            | Self::Members(_)
            | Self::Collections => self.clone(),
        }
    }
}

/// Provider-specific operations performed on the exclusive session loan.
pub(super) trait Source: Session {
    /// Configured roots followed by a discovered collection group if present.
    fn roots(&self) -> &[(String, Target)];
    /// Replace names from the authenticated root, checking for collections.
    fn refresh(&mut self, rows: Vec<super::Row>);
    /// Read a folder and install the returned page for subsequent actions.
    fn folder(
        &mut self,
        store: &mut ProfileStore,
        target: Target,
        shuffle: Option<&AtomicBool>,
    ) -> Reply;
}

/// Follow raw cursors even through empty pages. Server keys also break folder cycles.
/// spec: docs/specs/tv-library.spec.md#queue
pub(super) fn shuffle_members<F, I, C, E>(
    root: &F,
    stop: &AtomicBool,
    mut fetch: impl FnMut(&F, Option<C>) -> Result<(Vec<I>, Option<C>), E>,
    classify: impl Fn(&I) -> Option<(String, Option<F>)>,
) -> Result<Option<Vec<I>>, E> {
    let mut seen = std::collections::HashSet::new();
    let mut pending = Vec::new();
    let mut members = Vec::new();
    let mut folder = None;
    loop {
        let mut cursor = None;
        loop {
            if stop.load(Ordering::Relaxed) {
                return Ok(None);
            }
            let (items, next) = fetch(folder.as_ref().unwrap_or(root), cursor)?;
            for item in items {
                let Some((key, child)) = classify(&item) else {
                    continue;
                };
                if seen.insert(key) {
                    if let Some(child) = child {
                        pending.push(child);
                    } else {
                        members.push(item);
                    }
                }
            }
            if next.is_none() {
                break;
            }
            cursor = next;
        }
        folder = pending.pop();
        if folder.is_none() {
            return Ok(Some(members));
        }
    }
}

/// Build a provider's directory, preserving real category labels.
pub(super) fn roots(rows: Vec<super::Row>, collections: bool) -> Vec<(String, Target)> {
    let mut entries: Vec<_> = rows
        .into_iter()
        .filter_map(|row| Some((row.title, row.info.target?)))
        .collect();
    if collections
        && !entries
            .iter()
            .any(|(name, _)| name.trim().eq_ignore_ascii_case("Collections"))
    {
        entries.push(("Collections".to_owned(), Target::Collections));
    }
    entries
}

/// Metadata for navigating from a result, separate from matching evidence.
#[derive(Default)]
pub(super) struct Info {
    /// Match only server-identified collection folders by label.
    pub collection: bool,
    /// A movie, episode or actual season on the server.
    pub watchable: bool,
    /// Folder or section handle.
    pub target: Option<Target>,
    /// Series name and authenticated root for episodes and shows.
    pub series: Option<(String, Target)>,
    /// Numbered episode coordinates, independent of localized display labels.
    pub episode: Option<(u32, u32)>,
    /// Played by the active viewer on this source.
    pub watched: bool,
    /// Available only on a season.
    pub season: Option<u32>,
    /// Plain text for the show or title page.
    pub summary: String,
    /// A known valid continuation takes precedence over a copy without one.
    pub preference: (bool, Option<u32>, bool),
}

/// Titles carry a bounded synopsis, independent of the image response.
pub(super) fn synopsis(text: Option<&str>) -> String {
    const MAX_CHARS: usize = 2048;
    text.unwrap_or_default()
        .chars()
        .take(MAX_CHARS)
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

/// Rank copies using available viewing state, without probing streams.
pub(super) fn preference(
    position: Option<Duration>,
    duration: Option<Duration>,
    height: Option<u32>,
) -> (bool, Option<u32>, bool) {
    (
        position.is_some_and(|p| !p.is_zero() && duration.is_none_or(|d| p < d)),
        height,
        duration.is_some(),
    )
}

/// An immutable pair of targets for a single merged result.
#[derive(Clone, Default, PartialEq, Eq)]
pub(super) struct Route {
    /// Plex branch if available.
    pub plex: Option<Target>,
    /// Jellyfin branch if available.
    pub jellyfin: Option<Target>,
}

/// Retain first spelling and stable provider order, regardless of completion order.
pub(super) fn categories(
    plex: &[(String, Target)],
    jellyfin: &[(String, Target)],
) -> Vec<(String, Route)> {
    let mut result: Vec<(String, Route)> = Vec::new();
    for (primary, roots) in [(true, plex), (false, jellyfin)] {
        for (title, target) in roots {
            let name = title.trim();
            if name.is_empty() {
                continue;
            }
            let Some((_, route)) = result
                .iter_mut()
                .find(|(key, _)| key.to_lowercase() == name.to_lowercase())
            else {
                let mut route = Route::default();
                if primary {
                    route.plex = Some(target.clone());
                } else {
                    route.jellyfin = Some(target.clone());
                }
                result.push((name.to_owned(), route));
                continue;
            };
            let branch = if primary {
                &mut route.plex
            } else {
                &mut route.jellyfin
            };
            if branch.is_none() {
                *branch = Some(target.clone());
            }
        }
    }
    // A discovered collection group follows all configured media libraries.
    result.sort_by_key(|(_, route)| {
        matches!(route.plex, Some(Target::Collections))
            || matches!(route.jellyfin, Some(Target::Collections))
    });
    result
}

/// The latest catalog operation. Home alone refreshes the source roots.
#[derive(Clone)]
pub(super) enum Read {
    /// Root and mixed discovery.
    Home,
    /// One matched directory.
    Folder(Route),
    /// Exhaust this route before publishing its playable members.
    Shuffle(Route),
    /// Append each source with a remaining cursor.
    More(u64),
}

/// Non-blocking poll. A missing branch is an empty page, never the other
/// server's offset. Cancellation retires the generation and skips queued reads.
pub(super) fn poll<S: Source + Send + 'static>(
    slot: &mut Slot<S>,
    generation: u64,
    directory: &Path,
    read: &Read,
    cancelled: &Arc<AtomicBool>,
    branch: fn(&Route) -> &Option<Target>,
) {
    if let Read::More(previous) = read {
        if !slot.advance(*previous, generation) {
            let stop = Arc::clone(cancelled);
            slot.start(
                generation,
                directory,
                Some(*previous),
                move |session, store, _| {
                    if stop.load(Ordering::Relaxed) {
                        Reply::Exit
                    } else {
                        session.request(store, Request::More)
                    }
                },
            );
        }
        return;
    }
    let target = match read {
        Read::Home => None,
        Read::Folder(route) | Read::Shuffle(route) => {
            let Some(target) = branch(route) else {
                slot.absent(generation);
                return;
            };
            Some(target.clone())
        }
        Read::More(_) => return,
    };
    let stop = Arc::clone(cancelled);
    let shuffle = matches!(read, Read::Shuffle(_));
    slot.start(generation, directory, None, move |session, store, root| {
        if stop.load(Ordering::Relaxed) {
            return Reply::Exit;
        }
        if let Some(folder) = target {
            return session.folder(store, folder, shuffle.then_some(&stop));
        }
        let roots = root.unwrap_or_else(|| session.request(store, Request::Root));
        if stop.load(Ordering::Relaxed) {
            return Reply::Exit;
        }
        if let Reply::Page(rows, ..) = roots {
            session.refresh(rows);
        } else if !session.connected() {
            return roots;
        }
        session.request(store, Request::CatalogHome(&stop))
    });
}

/// Retain exactly the visible route, its ancestors and the current page's links.
#[derive(Default)]
pub(super) struct Browser {
    /// Categories hidden on the current mixed Home request.
    pub hidden: Vec<super::mixed::Group>,
    /// Each generation receives a fresh cancellation flag.
    pub cancelled: Arc<AtomicBool>,
    /// Last settled directory.
    pub categories: Vec<(String, Route)>,
    /// Independent search or Home queries leave this absent.
    pub read: Option<Read>,
    /// Allowed mutations by published row, discarded on every navigation.
    pub watch_targets: Vec<Vec<super::search::Choice>>,
    /// Active category label.
    section: String,
    /// Links of the current assembled result.
    links: std::collections::HashMap<String, Route>,
    /// Only these prior folder handles remain valid for Back.
    parents: Vec<(String, Route)>,
}

impl Browser {
    /// Home requests landscapes. Search and library folders use the primary cover.
    /// spec: docs/specs/tv-library.spec.md#browse
    pub(super) fn prefers_primary(&self, home_shelf: Option<super::Shelf>) -> bool {
        match self.read {
            None => home_shelf.is_none(),
            Some(Read::Home) => false,
            Some(Read::Folder(_) | Read::Shuffle(_) | Read::More(_)) => true,
        }
    }

    /// Check the old generation before replacing it. The host cannot supply keys.
    pub(super) fn begin(
        &mut self,
        term: &str,
        input: &serde_json::Value,
        current: Option<u64>,
    ) -> Option<()> {
        let path = input
            .get("path")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        if input.get("more").and_then(serde_json::Value::as_bool) == Some(true) {
            let previous = input.get("previous")?.as_u64()?;
            if current != Some(previous)
                || self.section != term
                || self.read.is_none()
                || self.parents.last().map_or("", |entry| entry.0.as_str()) != path
            {
                return None;
            }
            self.read = Some(Read::More(previous));
        } else if path.is_empty() {
            self.hidden.clear();
            self.read = Some(if term.is_empty() {
                Read::Home
            } else {
                Read::Folder(
                    self.categories
                        .iter()
                        .find(|(name, _)| name == term)?
                        .1
                        .clone(),
                )
            });
            self.parents.clear();
        } else {
            if let Some(index) = self.parents.iter().position(|entry| entry.0 == path) {
                self.parents.truncate(index.saturating_add(1));
            } else {
                self.parents
                    .push((path.to_owned(), self.links.get(path)?.clone()));
            }
            self.read = Some(Read::Folder(self.parents.last()?.1.clone()));
        }
        if input.get("shuffle").and_then(serde_json::Value::as_bool) == Some(true)
            && let Some(Read::Folder(route)) = &self.read
        {
            // Home episode shortcuts collect pages internally. Shuffle checks cancellation between reads.
            let mut members = route.clone();
            if let Some(Target::PlexEpisodes(id)) = members.plex {
                members.plex = Some(Target::Media(id));
            }
            if let Some(Target::JellyfinEpisodes(id)) = members.jellyfin {
                members.jellyfin = Some(Target::Children(id));
            }
            self.read = Some(Read::Shuffle(members));
        }
        term.clone_into(&mut self.section);
        self.cancelled.store(true, Ordering::Relaxed);
        self.cancelled = Arc::default();
        self.links.clear();
        self.watch_targets.clear();
        Some(())
    }

    /// Reorder presentation only. Playback and artwork keep their provider indices.
    /// screen: docs/screens/tv-show.screen.md#behaviours
    fn order_episodes<'a>(
        &self,
        groups: &mut [Vec<super::search::Choice>],
        row: impl Fn(&super::search::Choice) -> Option<&'a super::Row> + Copy,
    ) -> Option<usize> {
        let episodes = self.parents.last().is_some_and(|(_, route)| {
            matches!(route.plex, Some(Target::PlexEpisodes(_)))
                || matches!(route.jellyfin, Some(Target::JellyfinEpisodes(_)))
        });
        if !episodes {
            return None;
        }
        groups.sort_by_key(|group| {
            group
                .iter()
                .find_map(row)
                .and_then(|r| r.info.episode)
                .map(|(season, number)| (season == 0, season, number))
        });
        Some(super::mixed::episode_focus(groups.iter().map(|group| {
            let mut copies = group.iter().filter_map(row);
            (
                copies.clone().any(|r| r.info.preference.0),
                copies.any(|r| r.info.watched),
            )
        })))
    }

    /// A new page may add matched sources to a formerly single-source result.
    pub(super) fn rows(
        &mut self,
        generation: u64,
        term: &str,
        plex: &[super::Row],
        jellyfin: &[super::Row],
    ) -> Vec<serde_json::Value> {
        use super::search::{Choice, discovery_groups, groups, relevant};
        use serde_json::json;
        self.links.clear();
        self.watch_targets.clear();
        let catalog = self.read.is_some();
        let mut groups = if term.is_empty() {
            discovery_groups(plex, jellyfin, &self.hidden)
        } else {
            groups(plex, jellyfin)
        };
        let row = |choice: &Choice| match choice {
            Choice::Plex(i) => plex.get(*i),
            Choice::Jellyfin(i) => jellyfin.get(*i),
        };
        if catalog || term.is_empty() {
            join_folders(&mut groups, plex, jellyfin, !self.parents.is_empty());
            unique_shows(&mut groups, row);
        }
        let next = self.order_episodes(&mut groups, row);
        groups
            .into_iter()
            .enumerate()
            .filter_map(|(position, mut choices)| {
                // A late provider can insert earlier rows within this generation.
                // Keep the path tied to the source offset instead of its grid position.
                let (source, index) = match choices.first()? {
                    Choice::Plex(i) => (0, *i),
                    Choice::Jellyfin(i) => (1, *i),
                };
                if catalog {
                    choices.sort_by_key(|choice| {
                        row(choice).map(|item| (item.shelf, std::cmp::Reverse(item.info.preference)))
                    });
                }
                let item = choices.iter().filter_map(row).find(|item| {
                    if catalog {
                        true
                    } else if term.is_empty() {
                        item.playable || item.shelf.is_some()
                    } else {
                        relevant(item, term)
                    }
                })?;
                let mut folder = Route::default();
                let mut series = Route::default();
                let mut show_title = "";
                let sources = choices
                    .iter()
                    .filter_map(|choice| {
                        let info = &row(choice)?.info;
                        let (name, offset, branch, show) = match choice {
                            Choice::Plex(i) => ("plex", i, &mut folder.plex, &mut series.plex),
                            Choice::Jellyfin(i) => {
                                ("jellyfin", i, &mut folder.jellyfin, &mut series.jellyfin)
                            }
                        };
                        branch.clone_from(&info.target);
                        if let Some((title, key)) = &info.series {
                            if show_title.is_empty() {
                                show_title = title;
                            }
                            *show = Some(if !item.playable && item.shelf.is_some() { key.episodes() } else { key.clone() });
                        }
                        Some(json!({"provider":name,"index":offset}))
                    })
                    .collect::<Vec<_>>();
                let mut link = |prefix: &str, route: Route| {
                    if route == Route::default() {
                        return String::new();
                    }
                    let token = format!("{generation}/{prefix}/{source}/{index}");
                    // One link per group and action, with no previous mapping to retain.
                    let _ = self.links.insert(token.clone(), route);
                    token
                };
                let watchable = catalog && choices.iter().all(|choice| row(choice).is_some_and(|r| r.info.watchable));
                if catalog {
                    self.watch_targets.push(if watchable { choices } else { Vec::new() });
                }
                let show_path = link("show", series);
                let path = if item.playable {
                    String::new()
                } else if folder == Route::default() {
                    show_path.clone()
                } else {
                    link("folder", folder)
                };
                let media = match item.kind {
                    super::MediaKind::Title => "title",
                    super::MediaKind::Music => "music",
                    super::MediaKind::Track => "track",
                    super::MediaKind::Other => "other",
                };
                Some(
                    json!({"title":item.title,"detail":item.detail,"playable":item.playable,
                "nextEpisode":next == Some(position),"watchable":watchable,"choices":sources,"shelf":item.shelf.map(super::mixed::Group::key),
                "path":path,"showPath":show_path,"showTitle":show_title,
                "show":!show_path.is_empty(),"media":media,"summary":item.info.summary}),
                )
            })
            .collect()
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }
}

/// Keep the first visible card for a verified series without comparing display titles.
/// spec: docs/specs/tv-library.spec.md#discovery
fn unique_shows<'a>(
    groups: &mut Vec<Vec<super::search::Choice>>,
    row: impl Fn(&super::search::Choice) -> Option<&'a super::Row> + Copy,
) {
    let mut seen = Vec::new();
    groups.retain(|group| {
        let ids = group
            .iter()
            .filter_map(row)
            .filter(|r| r.shelf.is_some())
            .filter_map(|r| r.info.series.as_ref().map(|(_, id)| id));
        let duplicate = ids.clone().any(|id| seen.contains(&id));
        // A suppressed merged folder can also identify a later suggestion on its other server.
        seen.extend(ids);
        !duplicate
    });
}

/// A year suffix can disambiguate shows on one server and be absent on the other.
/// spec: docs/specs/tv-library.spec.md#unified-library
fn show_label(title: &str) -> (&str, Option<&str>) {
    let title = title.trim();
    if let Some((name, year)) = title.strip_suffix(')').and_then(|s| s.rsplit_once(" ("))
        && year.len() == 4
        && year.bytes().all(|b| b.is_ascii_digit())
        && !name.trim().is_empty()
    {
        return (name.trim_end(), Some(year));
    }
    (title, None)
}

/// Join only structural folders whose context is already known. A repeated
/// number or collection name in a source is ambiguous and stays separate.
fn join_folders(
    groups: &mut Vec<Vec<super::search::Choice>>,
    plex: &[super::Row],
    jellyfin: &[super::Row],
    nested: bool,
) {
    use super::search::Choice;
    let key = |item: &super::Row| {
        if !item.playable
            && (item.info.collection || (item.shelf.is_some() && item.info.series.is_some()))
        {
            Some((
                item.shelf.map_or("collection", super::mixed::Group::key),
                if item.shelf.is_some() {
                    show_label(&item.title).0
                } else {
                    item.title.trim()
                }
                .to_lowercase(),
            ))
        } else if nested {
            item.info
                .season
                .map(|number| ("season", number.to_string()))
        } else {
            None
        }
    };
    let mut pairs = std::collections::HashMap::<_, Vec<Choice>>::new();
    for group in groups.iter() {
        let [choice] = group.as_slice() else { continue };
        let row = match choice {
            Choice::Plex(i) => plex.get(*i),
            Choice::Jellyfin(i) => jellyfin.get(*i),
        };
        if let Some(name) = row.and_then(key) {
            pairs.entry(name).or_default().push(*choice);
        }
    }
    let matches = pairs
        .into_values()
        .filter_map(|entries| match entries.as_slice() {
            [Choice::Plex(p), Choice::Jellyfin(j)] | [Choice::Jellyfin(j), Choice::Plex(p)] => {
                let left = plex.get(*p)?;
                let right = jellyfin.get(*j)?;
                if left.shelf.is_some()
                    && let (Some(a), Some(b)) =
                        (show_label(&left.title).1, show_label(&right.title).1)
                    && a != b
                {
                    return None;
                }
                Some((*p, *j))
            }
            _ => None,
        })
        .collect::<std::collections::HashMap<_, _>>();
    let merged = matches
        .values()
        .copied()
        .collect::<std::collections::HashSet<_>>();
    groups.retain_mut(|group| {
        match group.as_slice() {
            [Choice::Plex(i)] => {
                if let Some(j) = matches.get(i) {
                    group.push(Choice::Jellyfin(*j));
                }
            }
            [Choice::Jellyfin(j)] => return !merged.contains(j),
            _ => {}
        }
        true
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::{MediaKind, Row, jellyfin::Jellyfin, mixed::Group, plex::Plex};
    use serde_json::json;
    use yaai_services::queue::ProfileId;

    /// spec: docs/specs/tv-library.spec.md#browse
    #[test]
    fn search_prefers_posters_while_both_home_routes_keep_backdrops() {
        let mut browser = Browser::default();
        assert!(browser.prefers_primary(None));
        assert!(!browser.prefers_primary(Some(crate::library::Shelf::Mixed)));
        browser.begin("", &json!({}), None).expect("catalog home");
        assert!(!browser.prefers_primary(None));
    }

    /// spec: docs/specs/tv-library.spec.md#queue
    #[test]
    fn home_show_shuffle_walks_both_servers_without_replacing_the_normal_show_route() {
        let mut browser = Browser::default();
        let route = Route {
            plex: Some(Target::PlexEpisodes(ItemKey::new("42").unwrap())),
            jellyfin: Some(Target::JellyfinEpisodes("show".parse().unwrap())),
        };
        assert!(browser.links.insert("show".into(), route.clone()).is_none());
        browser
            .begin("", &json!({"path":"show","shuffle":true}), Some(1))
            .unwrap();
        assert!(matches!(
            browser.read,
            Some(Read::Shuffle(Route {
                plex: Some(Target::Media(_)),
                jellyfin: Some(Target::Children(_))
            }))
        ));
        browser.begin("", &json!({"path":"show"}), Some(2)).unwrap();
        assert!(matches!(browser.read, Some(Read::Folder(ref original)) if original == &route));
    }

    /// spec: docs/specs/tv-library.spec.md#queue
    #[test]
    fn shuffle_includes_nested_and_later_titles_once_even_with_cycles() {
        let members = shuffle_members(
            &"collection",
            &AtomicBool::new(false),
            |folder, cursor| {
                Ok::<_, ()>(match (*folder, cursor) {
                    ("collection", None) => (vec!["movie", "show"], Some(1)),
                    ("collection", Some(1)) => (vec![], Some(2)),
                    ("collection", Some(2)) => (vec!["second", "movie"], None),
                    ("show", None) => (vec!["season", "show"], None),
                    ("season", None) => (vec!["episode", "movie"], None),
                    _ => panic!("unexpected read"),
                })
            },
            |&item| {
                Some((
                    item.to_owned(),
                    matches!(item, "show" | "season").then_some(item),
                ))
            },
        );
        assert_eq!(members, Ok(Some(vec!["movie", "second", "episode"])));
    }

    /// spec: docs/specs/tv-library.spec.md#queue
    #[test]
    fn cancelled_shuffle_never_reads_a_continuation_or_publishes_partial_members() {
        let stop = AtomicBool::new(false);
        let result = shuffle_members(
            &(),
            &stop,
            |(), cursor| {
                assert_eq!(cursor, None);
                stop.store(true, Ordering::Relaxed);
                Ok::<_, ()>((vec![1], Some(1)))
            },
            |item| Some((item.to_string(), None)),
        );
        assert_eq!(result, Ok(None));
    }

    /// spec: docs/specs/tv-library.spec.md#unified-library
    #[test]
    fn watched_targets_expire_before_the_next_page_arrives() {
        let mut browser = Browser::default();
        browser.begin("", &json!({}), None).unwrap();
        let mut season = folder("Season", Target::Collections);
        browser.parents.push(("show".into(), Route::default()));
        let mut other = folder("S1", Target::Collections);
        other.info.watchable = true;
        other.info.season = Some(1);
        season.info.season = Some(1);
        season.info.watchable = true;
        let rows = browser.rows(
            1,
            "Shows",
            &[season, folder("Series", Target::Collections)],
            &[other],
        );
        assert_eq!(rows[0]["watchable"], true);
        assert_eq!(
            browser.watch_targets,
            [
                vec![
                    super::super::search::Choice::Plex(0),
                    super::super::search::Choice::Jellyfin(0)
                ],
                vec![]
            ]
        );
        browser.begin("", &json!({}), Some(1)).unwrap();
        assert_eq!(browser.watch_targets.len(), 0);
    }

    /// Strict scripted responses for the settled page and each subsequent read.
    struct Pages(std::collections::VecDeque<Reply>);

    impl Session for Pages {
        fn library_key(&self, _: usize) -> Option<&str> {
            panic!("unexpected key lookup")
        }
        fn connected(&self) -> bool {
            true
        }
        fn new(_: ProfileId, _: String) -> Self {
            panic!("use a page script")
        }
        fn request(&mut self, _: &mut ProfileStore, request: Request<'_>) -> Reply {
            assert!(matches!(request, Request::Search(_) | Request::More));
            self.0.pop_front().expect("unexpected provider read")
        }
    }

    impl Source for Pages {
        fn roots(&self) -> &[(String, Target)] {
            panic!("unexpected root lookup")
        }
        fn refresh(&mut self, _: Vec<Row>) {
            panic!("unexpected refresh")
        }
        fn folder(&mut self, _: &mut ProfileStore, _: Target, _: Option<&AtomicBool>) -> Reply {
            panic!("unexpected folder lookup")
        }
    }

    /// spec: docs/specs/tv-library.spec.md#unified-library
    #[test]
    fn transient_failure_keeps_prior_rows_and_cursor_while_the_other_source_advances() {
        let dir = tempfile::tempdir().expect("store");
        let stop = Arc::default();
        let page = |names: &[&str], more| {
            Reply::Page(
                names
                    .iter()
                    .map(|title| folder(title, Target::Collections))
                    .collect(),
                more,
                0,
            )
        };
        let mut plex = Slot::new(Pages(
            [
                page(&["P1"], true),
                Reply::Failed,
                page(&["P1", "P2"], false),
            ]
            .into(),
        ));
        let mut jellyfin = Slot::new(Pages(
            [page(&["J1"], true), page(&["J1", "J2"], false)].into(),
        ));
        for slot in [&mut plex, &mut jellyfin] {
            slot.poll(1, "first", None, dir.path());
            while slot.busy() {
                std::thread::yield_now();
            }
        }
        let mut browser = Browser::default();
        browser.begin("", &json!({}), None).expect("catalog");
        for (previous, next, expected) in [
            (1, 2, vec!["P1", "J1", "J2"]),
            (2, 3, vec!["P1", "P2", "J1", "J2"]),
        ] {
            for slot in [&mut plex, &mut jellyfin] {
                poll(
                    slot,
                    next,
                    dir.path(),
                    &Read::More(previous),
                    &stop,
                    |route| &route.plex,
                );
                while slot.busy() {
                    std::thread::yield_now();
                }
            }
            let Some(Reply::Page(p, retry, _)) = plex.page(next) else {
                panic!("Plex rows lost")
            };
            let Some(Reply::Page(j, false, _)) = jellyfin.page(next) else {
                panic!("Jellyfin rows lost")
            };
            assert_eq!(*retry, next == 2);
            let rows = browser.rows(next, "", p, j);
            assert_eq!(
                rows.iter()
                    .map(|r| r["title"].as_str().expect("title"))
                    .collect::<Vec<_>>(),
                expected
            );
            assert!(plex.selection(next, 0).is_some());
            assert!(plex.selection(previous, 0).is_none());
        }
        assert!(plex.transport().expect("Plex").0.is_empty());
        assert!(jellyfin.transport().expect("Jellyfin").0.is_empty());
    }

    /// spec: docs/specs/tv-library.spec.md#unified-library
    #[test]
    fn cancellation_suppresses_a_queued_continuation_before_the_server_read() {
        let dir = tempfile::tempdir().expect("store");
        let mut slot = Slot::new(Pages(
            [Reply::Page(Vec::new(), true, 0), Reply::Failed].into(),
        ));
        slot.poll(1, "first", None, dir.path());
        while slot.busy() {
            std::thread::yield_now();
        }
        poll(
            &mut slot,
            2,
            dir.path(),
            &Read::More(1),
            &Arc::new(AtomicBool::new(true)),
            |route| &route.plex,
        );
        while slot.busy() {
            std::thread::yield_now();
        }
        assert_eq!(slot.transport().expect("session").0.len(), 1);
    }

    /// spec: docs/specs/tv-library.spec.md#unified-library
    #[test]
    fn denied_continuation_retires_the_prior_page_and_cursor() {
        let dir = tempfile::tempdir().expect("store");
        let mut slot = Slot::new(Pages(
            [
                Reply::Page(vec![folder("P1", Target::Collections)], true, 0),
                Reply::Connect,
            ]
            .into(),
        ));
        slot.poll(1, "first", None, dir.path());
        while slot.busy() {
            std::thread::yield_now();
        }
        poll(
            &mut slot,
            2,
            dir.path(),
            &Read::More(1),
            &Arc::default(),
            |route| &route.plex,
        );
        while slot.busy() {
            std::thread::yield_now();
        }
        assert!(matches!(slot.page(2), Some(Reply::Connect)));
        assert!(slot.selection(2, 0).is_none());
        assert!(slot.selection(1, 0).is_none());
    }

    /// screen: docs/screens/tv-show.screen.md#behaviours
    #[test]
    fn home_series_orders_both_sources_and_focuses_progress_then_unwatched() {
        for shelf in [Group::Recent, Group::ForYou] {
            let mut browser = Browser::default();
            let mut show = folder("Show", Target::Collections);
            show.shelf = Some(shelf);
            show.info.target = None;
            show.info.series = Some((
                "Show".into(),
                Target::Media(ItemKey::new("42").expect("id")),
            ));
            let home = browser.rows(1, "", &[show], &[]);
            browser
                .begin("", &json!({"path":home[0]["path"]}), Some(1))
                .expect("open show");
            let episode = |title: &str, season, number| {
                let mut row = folder(title, Target::Collections);
                row.info.target = None;
                row.info.episode = Some((season, number));
                row.playable = true;
                row
            };
            let mut plex = [
                episode("Next", 2, 1),
                episode("Pilot", 1, 1),
                episode("Special", 0, 1),
            ];
            let mut other = [episode("Ten", 1, 10), episode("Two", 1, 2)];
            let rows = browser.rows(2, "", &plex, &other);
            assert_eq!(
                rows.iter()
                    .map(|r| r["title"].as_str().expect("title"))
                    .collect::<Vec<_>>(),
                ["Pilot", "Two", "Ten", "Next", "Special"]
            );
            assert_eq!(rows[0]["choices"][0]["index"], 1);
            assert_eq!(rows[0]["nextEpisode"], true);
            plex[1].info.watched = true;
            assert_eq!(browser.rows(3, "", &plex, &other)[1]["nextEpisode"], true);
            for row in &mut other {
                row.info.watched = true;
            }
            assert_eq!(browser.rows(4, "", &plex, &other)[3]["nextEpisode"], true);
            other[1].info.watched = false;
            plex[0].info.preference.0 = true;
            assert_eq!(browser.rows(5, "", &plex, &other)[3]["nextEpisode"], true);
        }
    }

    /// spec: docs/specs/tv-library.spec.md#discovery
    #[test]
    fn recently_added_show_replaces_the_same_suggestion_on_both_home_views() {
        let show = |shelf| {
            let mut item = folder(
                "Only Murders in the Building",
                Target::Media(ItemKey::new("106").expect("key")),
            );
            item.shelf = Some(shelf);
            item.info.series = Some((item.title.clone(), item.info.target.take().expect("series")));
            item
        };
        let items = [show(Group::Recent), show(Group::ForYou)];
        let mut browser = Browser::default();
        for generation in [1, 2] {
            let cards = browser.rows(generation, "", &items, &[]);
            assert_eq!(cards.len(), 1);
            assert_eq!(cards[0]["shelf"], "recent");
            assert_eq!(cards[0]["choices"][0]["index"], 0);
            assert_ne!(cards[0]["path"], "");
            browser
                .begin("", &json!({}), Some(generation))
                .expect("library home");
        }
    }

    /// spec: docs/specs/tv-library.spec.md#unified-library
    #[test]
    fn optional_year_joins_only_unique_compatible_show_folders() {
        let show = |title: &str, key| {
            let mut item = folder(title, key);
            item.shelf = Some(Group::Recent);
            item.info.series = Some((item.title.clone(), item.info.target.take().expect("series")));
            item
        };
        let plex = |title, id| show(title, Target::Media(ItemKey::new(id).expect("plex")));
        let jellyfin = [show(
            "Good Partner (2024)",
            Target::Children("abc".parse().expect("id")),
        )];
        let mut browser = Browser::default();
        let plain = plex("Good Partner", "1");
        let other = plex("Good Partner (1999)", "2");
        let rows = browser.rows(1, "", std::slice::from_ref(&plain), &jellyfin);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["choices"].as_array().expect("sources").len(), 2);
        assert_eq!(
            browser
                .rows(2, "", std::slice::from_ref(&other), &jellyfin)
                .len(),
            2
        );
        assert_eq!(browser.rows(3, "", &[plain, other], &jellyfin).len(), 3);
    }

    /// A source-provided folder, never a playable identity.
    fn folder(title: &str, target: Target) -> Row {
        Row {
            shelf: None,
            candidate: None,
            title: title.to_owned(),
            detail: String::new(),
            playable: false,
            section: None,
            kind: MediaKind::Title,
            info: Info {
                target: Some(target),
                ..Info::default()
            },
        }
    }

    /// spec: docs/specs/tv-library.spec.md#unified-library
    #[test]
    fn merged_names_keep_original_spelling_and_provider_order() {
        let mut plex = Plex::new(ProfileId(1), "test".into());
        let mut jellyfin = Jellyfin::new(ProfileId(1), "test".into());
        plex.refresh(vec![folder(
            "  Animes ",
            Target::Section(LibraryKey::new("11").expect("key")),
        )]);
        jellyfin.refresh(vec![
            folder("animes", Target::Children("view".parse().expect("id"))),
            folder("Ääni", Target::Children("music".parse().expect("id"))),
        ]);
        let merged = categories(plex.roots(), jellyfin.roots());
        assert_eq!(
            merged.iter().map(|row| row.0.as_str()).collect::<Vec<_>>(),
            ["Animes", "Ääni"]
        );
        assert!(merged[0].1.plex.is_some() && merged[0].1.jellyfin.is_some());
        assert!(merged[1].1.plex.is_none());
        assert!(roots(Vec::new(), false).is_empty());
        assert_eq!(roots(Vec::new(), true)[0].0, "Collections");
    }

    /// spec: docs/specs/tv-library.spec.md#unified-library
    #[test]
    fn recent_show_paths_keep_both_branches_and_survive_back_but_reject_a_forged_path() {
        let mut browser = Browser::default();
        let mut plex = folder("Show", Target::Media(ItemKey::new("1234567").expect("key")));
        let mut jellyfin = folder(
            "Show",
            Target::Children("someprivatekey".parse().expect("id")),
        );
        for row in [&mut plex, &mut jellyfin] {
            row.shelf = Some(Group::Recent);
            row.info.series = Some((row.title.clone(), row.info.target.take().expect("folder")));
        }
        browser.begin("", &json!({}), None).expect("home");
        let stop = Arc::clone(&browser.cancelled);
        let rows = browser.rows(1, "", &[plex], &[jellyfin]);
        assert_eq!(rows.len(), 1);
        assert!(!rows[0].to_string().contains("someprivatekey"));
        assert!(!rows[0].to_string().contains("1234567"));
        assert_eq!(rows[0]["path"], rows[0]["showPath"]);
        assert_eq!(rows[0]["choices"].as_array().expect("branches").len(), 2);
        assert!(
            browser
                .begin("", &json!({"path":"unissued"}), Some(1))
                .is_none()
        );
        let show = json!({"path":rows[0]["path"]});
        browser.begin("", &show, Some(1)).expect("series");
        assert!(stop.load(Ordering::Relaxed));
        let mut season = folder("Season 1", Target::Media(ItemKey::new("18").expect("key")));
        season.info.season = Some(1);
        let mut second = folder("S01", Target::Children("season".parse().expect("id")));
        second.info.season = Some(1);
        let seasons = browser.rows(2, "", &[season], &[second]);
        assert_eq!(seasons.len(), 1);
        browser
            .begin("", &json!({"path":seasons[0]["path"]}), Some(2))
            .expect("season");
        browser.begin("", &show, Some(3)).expect("back");
        assert_eq!(browser.parents.len(), 1);
        let mut more = show;
        more["more"] = json!(true);
        more["previous"] = json!(4);
        assert!(browser.begin("", &more, Some(2)).is_none());
        browser.begin("", &more, Some(4)).expect("next");
    }

    /// spec: docs/specs/tv-library.spec.md#unified-library
    #[test]
    fn disconnected_source_is_not_retried_on_another_sources_continuation() {
        let dir = tempfile::tempdir().expect("test directory");
        let profile = ProfileStore::open(dir.path())
            .expect("store")
            .create("Viewer")
            .expect("profile");
        let mut slot = Slot::new(Jellyfin::new(profile.id, "test".into()));
        let stop = Arc::default();
        poll(&mut slot, 7, dir.path(), &Read::Home, &stop, |route| {
            &route.jellyfin
        });
        while slot.busy() {
            std::thread::yield_now();
        }
        assert!(matches!(slot.page(7), Some(Reply::Connect)));
        poll(&mut slot, 8, dir.path(), &Read::More(7), &stop, |route| {
            &route.jellyfin
        });
        assert!(!slot.busy());
        assert!(slot.page(7).is_none());
        assert!(matches!(slot.page(8), Some(Reply::Connect)));
    }

    /// spec: docs/specs/tv-library.spec.md#unified-library
    #[test]
    fn joining_collection_labels_does_not_merge_ordinary_shows_of_the_same_name() {
        let mut browser = Browser::default();
        browser.begin("", &json!({}), None).expect("home");
        let mut plex = folder("Saga", Target::Members(ItemKey::new("77").expect("key")));
        let mut jellyfin = folder("saga", Target::Children("box".parse().expect("id")));
        let project = |browser: &mut Browser, a: &Row, b: &Row| {
            browser.rows(3, "", std::slice::from_ref(a), std::slice::from_ref(b))
        };
        assert_eq!(project(&mut browser, &plex, &jellyfin).len(), 2);
        plex.info.collection = true;
        jellyfin.info.collection = true;
        let merged = project(&mut browser, &plex, &jellyfin);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0]["choices"].as_array().expect("branches").len(), 2);
        assert_ne!(merged[0]["path"].as_str().expect("path"), "");
    }
}
