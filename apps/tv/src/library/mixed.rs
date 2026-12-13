//! Keep one provider-owned index space for all default Home shelves.
//! spec: docs/specs/tv-library.spec.md#discovery
use super::{MediaKind, Row, Shelf};
use std::collections::{HashMap, HashSet};

/// Default Home shelves in deduplication priority order.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Group {
    /// Continue watching.
    Resume,
    /// Recently added movies and grouped episodes.
    Recent,
    /// Episodes from shows in the viewer's history.
    ForYou,
}

#[cfg(any(target_os = "android", test))]
impl Group {
    /// Stable Android bridge names, independent of localized labels.
    pub(super) const fn key(self) -> &'static str {
        match self {
            Self::Resume => "resume",
            Self::Recent => "recent",
            Self::ForYou => "for_you",
        }
    }
}

/// Keep local episodes for providers without a usable series route.
pub(super) struct Series<T> {
    /// Exact provider series label.
    pub title: String,
    /// Only items from this provider's recently added page.
    pub episodes: Vec<T>,
}

/// Boundaries in the concatenated provider page, before cross-provider matching.
pub(super) struct Mixed<T> {
    /// First recently added item.
    recent: usize,
    /// First suggested episode.
    suggestions: usize,
    /// Folder actions indexed by their representative item.
    pub folders: HashMap<usize, Series<T>>,
}

impl<T> Mixed<T> {
    /// The folder's representative episode must never become a playable source.
    pub(super) fn annotate(&self, rows: &mut [Row]) {
        for (index, row) in rows.iter_mut().enumerate() {
            row.shelf = Some(if index < self.recent {
                Group::Resume
            } else if index < self.suggestions {
                Group::Recent
            } else {
                Group::ForYou
            });
            if let Some(folder) = self.folders.get(&index) {
                row.title.clone_from(&folder.title);
                row.detail.clear();
                row.candidate = None;
                row.playable = false;
                #[cfg(any(target_os = "android", test))]
                {
                    row.info.watchable = false;
                    row.info.summary.clear();
                }
                row.kind = MediaKind::Title;
            }
        }
    }
}

/// Keep a successful page when the other one is unavailable, except on revoked access.
/// spec: docs/specs/tv-library.spec.md#discovery
pub(super) fn load<T: Clone, E>(
    mut fetch: impl FnMut(Shelf) -> Result<Vec<T>, E>,
    denied: impl Fn(&E) -> bool,
    key: impl Fn(&T) -> &str,
    show: impl Fn(&T) -> Option<&str>,
    series_id: impl Fn(&T) -> Option<&str>,
    numbers: impl Fn(&T) -> (Option<u32>, Option<u32>),
) -> Result<(Vec<T>, Mixed<T>), E> {
    let resume = match fetch(Shelf::Resume) {
        Err(error) if denied(&error) => return Err(error),
        result => result,
    };
    let recent = fetch(Shelf::Recent);
    let (mut items, recent) = match (resume, recent) {
        (_, Err(error)) if denied(&error) => return Err(error),
        (Err(error), Err(_)) => return Err(error),
        (resume, recent) => (resume.unwrap_or_default(), recent.unwrap_or_default()),
    };
    let watched = if recent.iter().any(|item| show(item).is_some()) {
        match fetch(Shelf::Watched) {
            Err(error) if denied(&error) => return Err(error),
            result => result.unwrap_or_default(),
        }
    } else {
        Vec::new()
    };
    let history = items.iter().chain(&watched);
    let known: HashSet<_> = history.clone().map(&key).collect();
    let shows: HashSet<_> = history
        .filter_map(|item| Some((show(item)?, series_id(item))))
        .collect();
    let suggestions: Vec<_> = recent
        .iter()
        .filter(|item| {
            show(item).is_some_and(|name| shows.contains(&(name, series_id(item))))
                && !known.contains(key(item))
        })
        .cloned()
        .collect();
    let mut mixed = Mixed {
        recent: items.len(),
        suggestions: 0,
        folders: HashMap::new(),
    };
    let mut positions = HashMap::new();
    for item in recent {
        if let Some(title) = show(&item) {
            // A remake can have the same name. Unidentified episodes stay in
            // their own local folder and never borrow another series' handle.
            let group = (title.to_owned(), series_id(&item).map(str::to_owned));
            let index = *positions.entry(group).or_insert(items.len());
            let folder = mixed.folders.entry(index).or_insert_with(|| Series {
                title: title.to_owned(),
                episodes: Vec::new(),
            });
            if folder.episodes.is_empty() {
                items.push(item.clone());
            }
            folder.episodes.push(item);
        } else {
            items.push(item);
        }
    }
    mixed.suggestions = items.len();
    for folder in mixed.folders.values_mut() {
        folder.episodes.sort_by_key(|item| {
            let (season, episode) = numbers(item);
            (
                season.is_none_or(|n| n == 0),
                season,
                episode.is_none(),
                episode,
            )
        });
    }
    let mut suggested = HashSet::new();
    for item in suggestions {
        if let (Some(title), Some(id)) = (show(&item), series_id(&item)) {
            let group = (title.to_owned(), Some(id.to_owned()));
            if !suggested.insert(group) {
                continue;
            }
            let _ = mixed.folders.insert(
                items.len(),
                Series {
                    title: title.to_owned(),
                    episodes: vec![item.clone()],
                },
            );
        }
        items.push(item);
    }
    Ok((items, mixed))
}

/// A grouped card can use only images belonging to its verified series.
/// spec: docs/specs/tv-library.spec.md#discovery
#[cfg(any(target_os = "android", test))]
pub(super) fn show_artwork(
    origin: &str,
    header: (&str, &str),
    images: Option<(String, String)>,
) -> serde_json::Value {
    let (backdrop, poster) = images.unzip();
    super::artwork_plan(
        &super::description(None, None, None, false),
        origin,
        header,
        backdrop.as_deref(),
        poster.as_deref(),
        None,
    )
}

/// spec: docs/specs/tv-library.spec.md#discovery
#[test]
fn show_cards_use_the_series_backdrop_then_poster_or_omit_credentials() {
    let origin = "https://media.invalid";
    let header = ("Authorization", "fixture");
    let art = show_artwork(
        origin,
        header,
        Some((
            format!("{origin}/series/art"),
            format!("{origin}/series/thumb"),
        )),
    );
    assert_eq!(art["cover"], "https://media.invalid/series/art");
    assert_eq!(art["fallback"], "https://media.invalid/series/thumb");
    assert!(show_artwork(origin, header, None).get("value").is_none());
}

/// Prefer valid progress, then the earliest unplayed episode, then the first for a rewatch.
/// spec: docs/specs/tv-library.spec.md#discovery
pub(super) fn episode_focus(states: impl Iterator<Item = (bool, bool)>) -> usize {
    states
        .enumerate()
        .min_by_key(|(_, (started, watched))| (!started, *watched))
        .map_or(0, |(index, _)| index)
}
