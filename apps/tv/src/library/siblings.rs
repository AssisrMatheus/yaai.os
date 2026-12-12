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
