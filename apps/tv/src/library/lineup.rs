//! Resolve queue references using the active profile’s current connections.
//! spec: docs/specs/tv-library.spec.md#queue
use sha2::{Digest, Sha256};
use yaai_profile_store::{
    ProfileStore,
    grants::{Grant, Provider},
};
use yaai_services::queue::{ProfileId, SourceId};

/// Low two bits identify the adapter. The remainder fingerprints the server
/// binding for stale-reference detection. Authorization is checked independently.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// The viewer's selected machine.
    Plex,
    /// The viewer's server, path prefix and user.
    Jellyfin,
    /// Public video ID, no grant material in playback references.
    YouTube,
}

impl Origin {
    /// Recheck the viewer and the exact server binding before playback or a thumbnail.
    /// spec: docs/specs/tv-library.spec.md#queue
    #[cfg(any(target_os = "android", test))]
    pub(super) fn verified(
        store: &mut ProfileStore,
        owner: ProfileId,
        source: SourceId,
    ) -> Option<Self> {
        let origin = Self::decode(source)?;
        (origin.source(store, owner)? == source).then_some(origin)
    }

    /// Reject unknown tags, including references from older development snapshots.
    #[must_use]
    pub const fn decode(source: SourceId) -> Option<Self> {
        match source.0 & 3 {
            1 => Some(Self::Plex),
            2 => Some(Self::Jellyfin),
            3 => Some(Self::YouTube),
            _ => None,
        }
    }

    /// Stable protocol names shared with the Android renderer.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Plex => "plex",
            Self::Jellyfin => "jellyfin",
            Self::YouTube => "youtube",
        }
    }

    /// No credential participates in the fingerprint. Validate the grant again
    /// before resolving any household item, even for an already open session.
    #[must_use]
    pub fn source(self, store: &mut ProfileStore, owner: ProfileId) -> Option<SourceId> {
        match self {
            Self::YouTube => Some(binding(owner, 3, &[])),
            Self::Plex => {
                let Grant::Plex {
                    machine_id: Some(machine),
                    ..
                } = store.load_grant(owner, Provider::Plex).ok()??
                else {
                    return None;
                };
                Some(binding(owner, 1, &[&machine.0]))
            }
            Self::Jellyfin => {
                let Grant::Jellyfin {
                    server, user_id, ..
                } = store.load_grant(owner, Provider::Jellyfin).ok()??
                else {
                    return None;
                };
                Some(binding(owner, 2, &[&server, &user_id.0]))
            }
        }
    }
}

/// Bind a group to the same viewer and machine as its queue entry.
/// spec: docs/specs/tv-library.spec.md#playback-identity
#[must_use]
pub fn playback_scope(source: SourceId, group: &str) -> String {
    let mut hash = Sha256::new();
    hash.update(b"yaai.os/playback/v1");
    hash.update(source.0.to_be_bytes());
    hash.update(group.as_bytes());
    format!("{:x}", hash.finalize())
}

/// Versioned and length-delimited to keep source IDs portable between platforms.
fn binding(owner: ProfileId, tag: u64, parts: &[&str]) -> SourceId {
    let mut hash = Sha256::new();
    hash.update(b"yaai.os/queue/v1");
    hash.update(owner.0.to_be_bytes());
    for part in parts {
        hash.update(u64::try_from(part.len()).unwrap_or(u64::MAX).to_be_bytes());
        hash.update(part.as_bytes());
    }
    let bytes = hash.finalize();
    let prefix = bytes
        .iter()
        .take(8)
        .fold(0u64, |value, byte| (value << 8) | u64::from(*byte));
    SourceId((prefix & !3) | tag)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// spec: docs/specs/tv-library.spec.md#playback-identity
    #[test]
    fn group_fingerprints_isolate_namespace_viewer_and_server() {
        let source = binding(ProfileId(1), 1, &["first"]);
        let scope = playback_scope(source, "show:32");
        assert_eq!(scope, playback_scope(source, "show:32"));
        assert_ne!(scope, playback_scope(source, "collection:32"));
        assert_ne!(scope, playback_scope(source, "item:32"));
        assert_ne!(
            scope,
            playback_scope(binding(ProfileId(2), 1, &["first"]), "show:32")
        );
        assert_ne!(
            scope,
            playback_scope(binding(ProfileId(1), 1, &["second"]), "show:32")
        );
    }

    /// spec: docs/specs/tv-library.spec.md#queue
    #[test]
    fn provider_and_account_boundaries_survive_restart() {
        let owner = ProfileId(1);
        let item = binding(owner, 2, &["server", "ab"]);
        assert_eq!(Origin::decode(item), Some(Origin::Jellyfin));
        assert_eq!(item, binding(owner, 2, &["server", "ab"]));
        assert_ne!(item, binding(owner, 2, &["servera", "b"]));
        assert_ne!(item, binding(ProfileId(2), 2, &["server", "ab"]));
        assert_ne!(item, binding(owner, 1, &["server", "ab"]));
    }
}

use std::collections::BTreeMap;
use yaai_repositories::TitleId;
use yaai_services::queue::{Action, Entry, EntryId, Media, MediaKind, Outcome, Queue};

/// Current snapshot, freshly loaded for each request on the serial worker.
pub struct Lineup {
    /// Owner of every read and write.
    owner: ProfileId,
    /// Order and selection.
    queue: Queue,
    /// Display text held outside opaque playback references.
    labels: BTreeMap<EntryId, String>,
}

impl std::fmt::Debug for Lineup {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Lineup([redacted])")
    }
}

/// Result published only after the whole edit was persisted.
#[derive(Debug)]
pub enum Change {
    /// Updated order, labels or selection.
    Edited,
    /// No later or earlier available entry.
    Boundary,
    /// Resolve a new stream for this occurrence.
    Play(Entry),
}

impl Lineup {
    /// Look up one occurrence without fetching labels or selecting a new item.
    /// spec: docs/specs/tv-library.spec.md#queue
    #[cfg(any(target_os = "android", test))]
    pub(super) fn artwork(
        store: &mut ProfileStore,
        owner: ProfileId,
        id: EntryId,
    ) -> Option<(Origin, Media)> {
        let queue = store.load_queue(owner).ok()?;
        let entry = queue
            .snapshot(owner)
            .ok()?
            .entries
            .iter()
            .find(|entry| entry.id == id)?;
        let origin = Origin::verified(store, owner, entry.media.source)?;
        Some((origin, entry.media.clone()))
    }

    /// Do not overwrite an unreadable snapshot.
    pub fn load(store: &mut ProfileStore, owner: ProfileId) -> Option<Self> {
        let queue = store.load_queue(owner).ok()?;
        let labels = store.queue_labels(owner).ok()?.into_iter().collect();
        Some(Self {
            owner,
            queue,
            labels,
        })
    }

    /// Borrow the selected occurrence and ordered list for display.
    #[must_use]
    pub fn snapshot(&self) -> Option<&yaai_services::queue::Snapshot> {
        self.queue.snapshot(self.owner).ok()
    }

    /// First playable occurrence for a direct video. Reading it never changes the selected entry.
    /// spec: docs/specs/tv-library.spec.md#queue
    #[must_use]
    pub fn first_available(&self, playing: Option<EntryId>) -> Option<EntryId> {
        self.snapshot()?
            .entries
            .iter()
            .find(|entry| {
                Some(entry.id) != playing
                    && entry.availability == yaai_services::queue::Availability::Available
            })
            .map(|entry| entry.id)
    }

    /// A direct play counts toward one available occurrence from the same grant.
    /// spec: docs/specs/tv-library.spec.md#queue
    #[must_use]
    pub fn matching(&self, source: SourceId, key: &str) -> Option<EntryId> {
        self.snapshot()?
            .entries
            .iter()
            .find(|entry| {
                entry.availability == yaai_services::queue::Availability::Available
                    && entry.media.source == source
                    && entry.media.title.as_str() == key
            })
            .map(|entry| entry.id)
    }

    /// Available entries on each side of the playing occurrence, excluding failed items.
    #[must_use]
    pub fn neighbors(&self, id: EntryId) -> Option<(bool, bool)> {
        let entries = &self.snapshot()?.entries;
        let at = entries.iter().position(|entry| entry.id == id)?;
        let (before, remaining) = entries.split_at(at);
        let (_, after) = remaining.split_first()?;
        let available =
            |entry: &Entry| entry.availability == yaai_services::queue::Availability::Available;
        Some((before.iter().any(available), after.iter().any(available)))
    }

    /// Old snapshots have no label sidecar.
    #[must_use]
    pub fn label(&self, entry: &Entry) -> &str {
        self.labels.get(&entry.id).map_or("—", String::as_str)
    }

    /// Append only after the source has supplied a current scope and playable key.
    pub fn append(
        mut self,
        store: &mut ProfileStore,
        origin: Origin,
        key: &str,
        title: &str,
        music: bool,
    ) -> Option<Change> {
        let id = EntryId(
            self.snapshot()?
                .entries
                .iter()
                .map(|e| e.id.0)
                .max()
                .unwrap_or(0)
                .checked_add(1)?,
        );
        let media = Media {
            title: TitleId::new(key).ok()?,
            source: origin.source(store, self.owner)?,
            kind: if music {
                MediaKind::Music
            } else {
                MediaKind::Video
            },
        };
        let label = title
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(512)
            .collect();
        let _ = self.labels.insert(id, label);
        self.edit(store, Action::Add(id, media))
    }

    /// A failed save discards this temporary copy, including changed labels.
    pub fn edit(mut self, store: &mut ProfileStore, action: Action) -> Option<Change> {
        let result = match self.queue.apply(self.owner, action).ok()? {
            Outcome::Edited => Change::Edited,
            Outcome::Boundary => Change::Boundary,
            Outcome::Play(entry) => Change::Play(entry.clone()),
        };
        let labels = self
            .snapshot()?
            .entries
            .iter()
            .map(|e| (e.id, self.label(e).to_owned()))
            .collect::<Vec<_>>();
        store
            .save_labeled_queue(self.owner, &self.queue, &labels)
            .ok()?;
        Some(result)
    }
}

#[cfg(test)]
mod persistence {
    use super::*;
    use yaai_profile_store::grants::{MachineId, Secret};

    /// spec: docs/specs/tv-library.spec.md#queue
    #[test]
    fn machine_changes_never_retarget_a_saved_title() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = ProfileStore::open(dir.path()).unwrap();
        let owner = store.create("One").unwrap().id;
        let other = store.create("Two").unwrap().id;
        let grant = |machine: &str| Grant::Plex {
            account_token: Secret("fixture".into()),
            machine_id: Some(MachineId(machine.into())),
        };
        store.save_grant(owner, &grant("one")).unwrap();
        let queue = Lineup::load(&mut store, owner).unwrap();
        assert!(matches!(
            queue.append(&mut store, Origin::Plex, "42", "Film", false),
            Some(Change::Edited)
        ));
        let queue = Lineup::load(&mut store, owner).unwrap();
        let _ = queue
            .append(&mut store, Origin::YouTube, "abcd1234567", "Video", false)
            .unwrap();
        drop(store);
        let mut store = ProfileStore::open(dir.path()).unwrap();
        let queue = Lineup::load(&mut store, owner).unwrap();
        let first = queue.snapshot().unwrap().entries.first().unwrap();
        assert_eq!(queue.label(first), "Film");
        assert_eq!(queue.first_available(None), Some(first.id));
        assert_eq!(queue.matching(first.media.source, "42"), Some(first.id));
        assert_eq!(queue.matching(first.media.source, "43"), None);
        let before = store.load_queue(owner).unwrap();
        assert_eq!(
            Lineup::artwork(&mut store, owner, first.id),
            Some((Origin::Plex, first.media.clone()))
        );
        let second = queue.snapshot().unwrap().entries.last().unwrap();
        assert_eq!(queue.first_available(Some(first.id)), Some(second.id));
        assert_eq!(queue.first_available(Some(second.id)), Some(first.id));
        assert_eq!(
            Lineup::artwork(&mut store, owner, second.id),
            Some((Origin::YouTube, second.media.clone()))
        );
        assert!(Lineup::artwork(&mut store, other, first.id).is_none());
        assert!(Lineup::artwork(&mut store, owner, EntryId(99)).is_none());
        assert_eq!(
            store.load_queue(owner).unwrap().snapshot(owner),
            before.snapshot(owner)
        );
        store.save_grant(owner, &grant("two")).unwrap();
        assert!(Lineup::artwork(&mut store, owner, first.id).is_none());
        assert_eq!(
            queue.matching(Origin::Plex.source(&mut store, owner).unwrap(), "42"),
            None
        );
        assert_ne!(
            Some(first.media.source),
            Origin::Plex.source(&mut store, owner)
        );
        let id = first.id;
        assert_eq!(queue.neighbors(id), Some((false, true)));
        let Some(Change::Play(next)) = queue.edit(&mut store, Action::Failed(id)) else {
            panic!("expected next")
        };
        assert_eq!(Origin::decode(next.media.source), Some(Origin::YouTube));
        let updated = Lineup::load(&mut store, owner).unwrap();
        assert_eq!(updated.neighbors(next.id), Some((false, false)));
        assert_eq!(updated.first_available(None), Some(next.id));
        assert_eq!(updated.first_available(Some(next.id)), None);
        assert_ne!(
            Origin::YouTube.source(&mut store, owner),
            Origin::YouTube.source(&mut store, other)
        );
        assert_eq!(
            Lineup::load(&mut store, other)
                .unwrap()
                .snapshot()
                .unwrap()
                .entries,
            []
        );
    }
}
