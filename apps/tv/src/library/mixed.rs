//! Keep one provider-owned index space for all default Home shelves.
//! spec: docs/specs/tv-library.spec.md#discovery
use super::{MediaKind, Row, Shelf};
use std::collections::{HashMap, HashSet};

/// Distinct presentation and reconciliation scopes on default Home.
#[derive(Clone, Copy, PartialEq, Eq)]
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

/// First occurrence supplies art. The local folder retains every episode in provider order.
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
    items.extend(suggestions);
    Ok((items, mixed))
}
