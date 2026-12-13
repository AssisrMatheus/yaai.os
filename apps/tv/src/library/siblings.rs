//! Bounded navigation within the playing season or album.
//! spec: docs/specs/tv-library.spec.md#queue
use yaai_services::queue::MediaKind;

/// A verified member. The renderer receives a position, never the server key.
pub(super) struct Sibling {
    /// Private item key on the verified server.
    pub(super) key: String,
    /// Display name from the parent page.
    pub(super) title: String,
    /// Artwork and playback family.
    pub(super) kind: MediaKind,
}

/// Only a page containing the playing item can establish succession.
pub(super) fn ordered(current: &str, mut items: Vec<Sibling>) -> Vec<Sibling> {
    const LIMIT: usize = 12;
    let Some(index) = items.iter().position(|item| item.key == current) else {
        return Vec::new();
    };
    items.rotate_left(index.saturating_add(1));
    let mut seen = std::collections::HashSet::new();
    items.retain(|item| item.key != current && seen.insert(item.key.clone()));
    items.truncate(LIMIT);
    items
}

/// The ordered previous/next line for the playing title, spanning every season of its show
/// or the whole movie collection. Unlike [`ordered`], this never wraps: the current item sits
/// at a fixed position and the ends are hard boundaries.
/// spec: docs/specs/tv-library.spec.md#queue
pub(super) struct Neighbors {
    /// Verified members in canonical order, the current item among them.
    items: Vec<Sibling>,
    /// Position of the current item within `items`.
    current: usize,
}

impl Neighbors {
    /// Bind an ordered line to the current key, or `None` when the line omits it.
    pub(super) fn new(items: Vec<Sibling>, current: &str) -> Option<Self> {
        let mut seen = std::collections::HashSet::new();
        if items.iter().any(|item| !seen.insert(item.key.as_str())) {
            return None;
        }
        let position = items.iter().position(|item| item.key == current)?;
        Some(Self {
            items,
            current: position,
        })
    }

    /// Whether a member precedes the current item.
    pub(super) fn has_previous(&self) -> bool {
        self.current > 0
    }

    /// Whether a member follows the current item.
    pub(super) fn has_next(&self) -> bool {
        self.current.saturating_add(1) < self.items.len()
    }

    /// The adjacent member's key in the requested direction, or `None` at a boundary.
    pub(super) fn step(&self, forward: bool) -> Option<&str> {
        let index = if forward {
            self.current
                .checked_add(1)
                .filter(|next| *next < self.items.len())?
        } else {
            self.current.checked_sub(1)?
        };
        Some(self.items.get(index)?.key.as_str())
    }
}

#[test]
fn wraps_once_and_rejects_foreign_pages() {
    let page = || {
        (0..20)
            .map(|n| Sibling {
                key: n.to_string(),
                title: "Same".into(),
                kind: MediaKind::Video,
            })
            .collect()
    };
    let items = ordered("18", page());
    assert_eq!(items.len(), 12);
    assert_eq!(items.first().map(|i| i.key.as_str()), Some("19"));
    assert_eq!(
        items
            .get(1)
            .map(|i| (i.key.as_str(), i.title.as_str(), i.kind)),
        Some(("0", "Same", MediaKind::Video))
    );
    assert!(items.iter().all(|i| i.key != "18"));
    assert!(ordered("foreign", page()).is_empty());
}

#[cfg(test)]
fn line(keys: &[&str]) -> Vec<Sibling> {
    keys.iter()
        .map(|key| Sibling {
            key: (*key).to_owned(),
            title: "Same".into(),
            kind: MediaKind::Video,
        })
        .collect()
}

#[test]
fn boundaries_never_wrap() {
    let first = Neighbors::new(line(&["a", "b", "c"]), "a").expect("current present");
    assert!(!first.has_previous());
    assert!(first.has_next());
    assert_eq!(first.step(false), None);
    assert_eq!(first.step(true), Some("b"));

    let middle = Neighbors::new(line(&["a", "b", "c"]), "b").expect("current present");
    assert!(middle.has_previous());
    assert!(middle.has_next());
    assert_eq!(middle.step(false), Some("a"));
    assert_eq!(middle.step(true), Some("c"));

    let last = Neighbors::new(line(&["a", "b", "c"]), "c").expect("current present");
    assert!(last.has_previous());
    assert!(!last.has_next());
    assert_eq!(last.step(true), None);
    assert_eq!(last.step(false), Some("b"));
}

#[test]
fn a_lone_title_has_no_neighbors_and_a_foreign_line_is_rejected() {
    let alone = Neighbors::new(line(&["only"]), "only").expect("current present");
    assert!(!alone.has_previous());
    assert!(!alone.has_next());
    assert_eq!(alone.step(true), None);
    assert_eq!(alone.step(false), None);
    assert!(Neighbors::new(line(&["a", "b"]), "foreign").is_none());
    assert!(Neighbors::new(line(&["a", "b", "a"]), "a").is_none());
}
