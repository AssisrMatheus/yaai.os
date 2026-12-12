//! Stored representation of a complete queue. Keep storage details out of the service.
//! spec: docs/specs/profile-store.spec.md#queue

use super::{StoreError, storage_error};
use serde::{Deserialize, Serialize};
use std::borrow::Cow;
use yaai_repositories::TitleId;
use yaai_services::queue::{
    Availability, Entry, EntryId, Media, MediaKind, ProfileId, Queue, Snapshot, SourceId,
};

/// Stored profile identity guards against misfiled snapshots.
#[derive(Serialize, Deserialize)]
struct StoredQueue<'a> {
    /// Profile that saved the queue.
    profile: u64,
    /// Selected occurrence.
    selected: Option<u64>,
    /// Entries in playback order.
    entries: Vec<StoredEntry<'a>>,
}

/// Stable JSON names for presentation kinds.
#[derive(Serialize, Deserialize)]
#[serde(remote = "MediaKind", rename_all = "snake_case")]
enum Kind {
    /// Video player.
    Video,
    /// Music player.
    Music,
}

/// Stable JSON names for retry state.
#[derive(Serialize, Deserialize)]
#[serde(remote = "Availability", rename_all = "snake_case")]
enum State {
    /// Eligible for advancement.
    Available,
    /// Requires a retry.
    Failed,
}

/// Save only opaque identifiers and the fields needed to resume navigation.
#[derive(Serialize, Deserialize)]
struct StoredEntry<'a> {
    /// Occurrence identity.
    id: u64,
    /// Authorized source reference.
    source: u64,
    /// Borrow the identifier when saving.
    title: Cow<'a, str>,
    /// Presentation kind.
    #[serde(with = "Kind")]
    kind: MediaKind,
    /// Playback retry state.
    #[serde(with = "State")]
    availability: Availability,
}

/// Encode an already validated snapshot.
/// spec: docs/specs/profile-store.spec.md#queue
pub(super) fn encode(snapshot: &Snapshot) -> Result<String, StoreError> {
    let stored = StoredQueue {
        profile: snapshot.profile.0,
        selected: snapshot.selected.map(|id| id.0),
        entries: snapshot
            .entries
            .iter()
            .map(|entry| StoredEntry {
                id: entry.id.0,
                source: entry.media.source.0,
                title: Cow::Borrowed(entry.media.title.as_str()),
                kind: entry.media.kind,
                availability: entry.availability,
            })
            .collect(),
    };
    serde_json::to_string(&stored).map_err(storage_error)
}

/// Rebuild domain values and reapply all service invariants.
/// spec: docs/specs/profile-store.spec.md#queue
pub(super) fn decode(owner: ProfileId, json: &str) -> Result<Queue, StoreError> {
    let stored: StoredQueue<'_> =
        serde_json::from_str(json).map_err(|_| StoreError::InvalidData)?;
    if stored.profile != owner.0 {
        return Err(StoreError::Queue(
            yaai_services::queue::QueueError::WrongProfile,
        ));
    }
    let mut entries = Vec::with_capacity(stored.entries.len());
    for entry in stored.entries {
        let title = TitleId::new(&entry.title).map_err(|_| StoreError::InvalidData)?;
        if title.as_str() != entry.title {
            return Err(StoreError::InvalidData);
        }
        entries.push(Entry {
            id: EntryId(entry.id),
            media: Media {
                source: SourceId(entry.source),
                title,
                kind: entry.kind,
            },
            availability: entry.availability,
        });
    }
    let data = Snapshot {
        profile: owner,
        selected: stored.selected.map(EntryId),
        entries,
    };
    Ok(Queue::restore(owner, data)?)
}
