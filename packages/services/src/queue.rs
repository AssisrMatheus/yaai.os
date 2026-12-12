//! One profile's mixed playback queue. Apply edits and current player events in order.
//! Supply the active profile on every call. Errors preserve all state. Snapshot reads
//! are constant time, actions at most linear, and restore checks uniqueness in O(n log n).
//! The caller owns source authorization, request freshness and repository I/O.
//!
//! spec: docs/specs/queue.spec.md

use core::fmt;
use std::collections::BTreeSet;
use yaai_repositories::TitleId;

/// Device profile owning the queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ProfileId(pub u64);

/// Configured source connection, including server choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SourceId(pub u64);

/// One occurrence, distinct even for repeated plays of the same title.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntryId(pub u64);

/// Presentation to open for this occurrence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MediaKind {
    /// Video player.
    Video,
    /// Music Now Playing.
    Music,
}

/// Reference to resolve afresh under the active profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Media {
    /// Connection authorized for this profile.
    pub source: SourceId,
    /// Stable title identifier supplied by that source.
    pub title: TitleId,
    /// Presentation for this media.
    pub kind: MediaKind,
}

/// Eligibility for automatic advancement.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Availability {
    /// Can be played automatically.
    Available,
    /// Requires explicit retry.
    Failed,
}

/// Stored occurrence with independent retry state.
/// spec: docs/specs/queue.spec.md#profile-and-snapshot
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Stable across moves.
    pub id: EntryId,
    /// Media to resolve.
    pub media: Media,
    /// Outcome of prior attempts.
    pub availability: Availability,
}

/// Plain data for repository storage. Validate with [`Queue::restore`] on load.
/// spec: docs/specs/queue.spec.md#profile-and-snapshot
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    /// Device profile that saved this queue.
    pub profile: ProfileId,
    /// Occurrences in playback order.
    pub entries: Vec<Entry>,
    /// Present exactly when the queue is populated.
    pub selected: Option<EntryId>,
}

/// An edit, navigation request or playback event.
/// spec: docs/specs/queue.spec.md#rules
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    /// Append under a fresh identity.
    Add(EntryId, Media),
    /// Move to a final zero-based position.
    Move(EntryId, usize),
    /// Delete one occurrence.
    Remove(EntryId),
    /// Play or retry one occurrence.
    Select(EntryId),
    /// Advance on request or at the end of playback.
    Next,
    /// Return to an earlier occurrence.
    Previous,
    /// The current playback request failed.
    Failed(EntryId),
}

/// What the caller should do after applying an action.
/// spec: docs/specs/queue.spec.md#playback
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome<'a> {
    /// Edit complete without a playback request.
    Edited,
    /// Start this occurrence, negotiating a fresh plan.
    Play(&'a Entry),
    /// No eligible occurrence in that direction.
    Boundary,
}

/// Rejected actions and invalid snapshot data.
/// spec: docs/specs/queue.spec.md#rules
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueueError {
    /// The caller must reload the active profile.
    WrongProfile,
    /// The source supplied an invalid identifier.
    InvalidTitle,
    /// Two occurrences would share an identity.
    DuplicateEntry,
    /// The requested occurrence is absent.
    MissingEntry,
    /// The requested move would leave the queue.
    InvalidPosition,
    /// The selection does not match the snapshot or playback event.
    InvalidSelection,
}

impl fmt::Display for QueueError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::WrongProfile => "queue profile changed, reload the active profile",
            Self::InvalidTitle => "invalid queue title identifier, refresh the source",
            Self::DuplicateEntry => "duplicate queue entry, use a fresh occurrence ID",
            Self::MissingEntry => "queue entry disappeared, refresh the queue",
            Self::InvalidPosition => "move outside the queue, choose an existing position",
            Self::InvalidSelection => "invalid queue selection, check the current entry",
        })
    }
}

impl std::error::Error for QueueError {}

/// Validated queue with one owner.
/// spec: docs/specs/queue.spec.md#profile-and-snapshot
pub struct Queue(Snapshot);

// Keep profile data out of diagnostic output.
impl fmt::Debug for Queue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Queue").finish_non_exhaustive()
    }
}

/// Prevent playback endpoints or query parameters from entering snapshots.
fn validate_title(title: &TitleId) -> Result<(), QueueError> {
    if title
        .as_str()
        .bytes()
        .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
    {
        Ok(())
    } else {
        Err(QueueError::InvalidTitle)
    }
}

impl Queue {
    /// Start with no selection.
    /// spec: docs/specs/queue.spec.md#profile-and-snapshot
    #[must_use]
    pub fn new(profile: ProfileId) -> Self {
        Self(Snapshot {
            profile,
            entries: Vec::new(),
            selected: None,
        })
    }

    /// Rebuild a queue from repository data.
    /// spec: docs/specs/queue.spec.md#profile-and-snapshot
    ///
    /// # Errors
    ///
    /// Rejects a profile mismatch, invalid title, repeated entry ID or inconsistent selection.
    pub fn restore(profile: ProfileId, data: Snapshot) -> Result<Self, QueueError> {
        let queue = Self(data);
        let snapshot = queue.snapshot(profile)?;
        let mut ids = BTreeSet::new();
        for entry in &snapshot.entries {
            validate_title(&entry.media.title)?;
            if !ids.insert(entry.id) {
                return Err(QueueError::DuplicateEntry);
            }
        }
        if !snapshot
            .selected
            .map_or_else(|| ids.is_empty(), |id| ids.contains(&id))
        {
            return Err(QueueError::InvalidSelection);
        }
        Ok(queue)
    }

    /// Borrow the exact data to display or persist.
    /// spec: docs/specs/queue.spec.md#profile-and-snapshot
    ///
    /// # Errors
    ///
    /// Returns [`QueueError::WrongProfile`] if the active profile changed.
    pub fn snapshot(&self, profile: ProfileId) -> Result<&Snapshot, QueueError> {
        if profile != self.0.profile {
            return Err(QueueError::WrongProfile);
        }
        Ok(&self.0)
    }

    /// Apply one action and return the resulting playback request.
    /// spec: docs/specs/queue.spec.md#editing
    /// spec: docs/specs/queue.spec.md#playback
    ///
    /// # Errors
    ///
    /// Rejects a wrong profile, invalid title, duplicate or missing occurrence,
    /// out-of-range move, or failure for a different selection.
    pub fn apply(&mut self, profile: ProfileId, action: Action) -> Result<Outcome<'_>, QueueError> {
        let _ = self.snapshot(profile)?; // Only the profile check is needed here.
        let Snapshot {
            entries, selected, ..
        } = &mut self.0;
        let position = |id| {
            entries
                .iter()
                .position(|entry| entry.id == id)
                .ok_or(QueueError::MissingEntry)
        };
        match action {
            Action::Add(id, media) => {
                validate_title(&media.title)?;
                if entries.iter().any(|entry| entry.id == id) {
                    return Err(QueueError::DuplicateEntry);
                }
                entries.push(Entry {
                    id,
                    media,
                    availability: Availability::Available,
                });
                if selected.is_none() {
                    *selected = Some(id);
                }
            }
            Action::Move(id, to) => {
                let from = position(id)?;
                if to >= entries.len() {
                    return Err(QueueError::InvalidPosition);
                }
                let entry = entries.remove(from);
                entries.insert(to, entry);
            }
            Action::Remove(id) => {
                let index = position(id)?;
                let _ = entries.remove(index); // The removed occurrence is discarded.
                if *selected == Some(id) {
                    *selected = entries
                        .get(index)
                        .or_else(|| entries.last())
                        .map(|entry| entry.id);
                }
            }
            Action::Select(id) => {
                let entry = entries
                    .iter_mut()
                    .find(|entry| entry.id == id)
                    .ok_or(QueueError::MissingEntry)?;
                entry.availability = Availability::Available;
                *selected = Some(id);
                return Ok(Outcome::Play(entry));
            }
            Action::Next | Action::Previous | Action::Failed(_) => {
                if let Action::Failed(id) = action
                    && *selected != Some(id)
                {
                    return Err(QueueError::InvalidSelection);
                }
                let Some(id) = *selected else {
                    return Ok(Outcome::Boundary);
                };
                let index = position(id)?;
                let (before, rest) = entries.split_at_mut(index);
                let (current, after) = rest.split_first_mut().ok_or(QueueError::MissingEntry)?;
                if matches!(action, Action::Failed(_)) {
                    current.availability = Availability::Failed;
                }
                let available = |entry: &&Entry| entry.availability == Availability::Available;
                let target = if action == Action::Previous {
                    before.iter().rev().find(available)
                } else {
                    after.iter().find(available)
                };
                let Some(entry) = target else {
                    return Ok(Outcome::Boundary);
                };
                *selected = Some(entry.id);
                return Ok(Outcome::Play(entry));
            }
        }
        Ok(Outcome::Edited)
    }
}

#[cfg(test)]
mod tests {
    //! Exercise the public interface without a player or data store.
    use super::{
        Action, Availability, Entry, EntryId, Media, MediaKind, Outcome, ProfileId, Queue,
        QueueError, Snapshot, SourceId,
    };
    use yaai_repositories::TitleId;

    /// Profile used for all successful actions.
    const OWNER: ProfileId = ProfileId(1);
    /// First video occurrence.
    const FIRST: EntryId = EntryId(10);
    /// Song from a different source.
    const SONG: EntryId = EntryId(20);
    /// Second occurrence of the video.
    const REPEAT: EntryId = EntryId(30);

    /// Distinguish sources with the same title ID.
    fn media(kind: MediaKind) -> Media {
        Media {
            source: match kind {
                MediaKind::Video => SourceId(1),
                MediaKind::Music => SourceId(2),
            },
            title: TitleId::new("same-id").expect("fixture title"),
            kind,
        }
    }

    /// Queue a song between two instances of the same video.
    fn mixed() -> Queue {
        let mut queue = Queue::new(OWNER);
        for (id, kind) in [
            (FIRST, MediaKind::Video),
            (SONG, MediaKind::Music),
            (REPEAT, MediaKind::Video),
        ] {
            assert_eq!(
                queue.apply(OWNER, Action::Add(id, media(kind))),
                Ok(Outcome::Edited)
            );
        }
        queue
    }

    /// Borrow the active profile's queue.
    fn snapshot(queue: &Queue) -> &Snapshot {
        queue.snapshot(OWNER).expect("owner can read")
    }

    /// Compare the entire playback request including source and media kind.
    fn plays(queue: &mut Queue, action: Action, id: EntryId, kind: MediaKind) {
        let expected = Entry {
            id,
            media: media(kind),
            availability: Availability::Available,
        };
        assert_eq!(queue.apply(OWNER, action), Ok(Outcome::Play(&expected)));
        assert_eq!(snapshot(queue).selected, Some(id));
    }

    /// spec: docs/specs/queue.spec.md#playback
    #[test]
    fn crosses_media_kinds_in_both_directions_without_wrapping() {
        let mut queue = mixed();
        assert_eq!(snapshot(&queue).selected, Some(FIRST));
        assert_eq!(queue.apply(OWNER, Action::Previous), Ok(Outcome::Boundary));
        plays(&mut queue, Action::Next, SONG, MediaKind::Music);
        plays(&mut queue, Action::Next, REPEAT, MediaKind::Video);
        assert_eq!(queue.apply(OWNER, Action::Next), Ok(Outcome::Boundary));
        plays(&mut queue, Action::Previous, SONG, MediaKind::Music);
        plays(&mut queue, Action::Previous, FIRST, MediaKind::Video);
    }

    /// spec: docs/specs/queue.spec.md#editing
    #[test]
    fn moves_keep_selected_repeat_and_removals_prefer_successor() {
        let mut queue = mixed();
        plays(&mut queue, Action::Select(REPEAT), REPEAT, MediaKind::Video);
        assert_eq!(
            queue.apply(OWNER, Action::Move(REPEAT, 0)),
            Ok(Outcome::Edited)
        );
        assert_eq!(
            queue.apply(OWNER, Action::Move(FIRST, 2)),
            Ok(Outcome::Edited)
        );
        assert_eq!(snapshot(&queue).selected, Some(REPEAT));
        let ids: Vec<_> = snapshot(&queue)
            .entries
            .iter()
            .map(|entry| entry.id)
            .collect();
        assert_eq!(ids, [REPEAT, SONG, FIRST]);
        for (remove, selected) in [(REPEAT, Some(SONG)), (SONG, Some(FIRST)), (FIRST, None)] {
            assert_eq!(
                queue.apply(OWNER, Action::Remove(remove)),
                Ok(Outcome::Edited)
            );
            assert_eq!(snapshot(&queue).selected, selected);
        }
        assert_eq!(queue.apply(OWNER, Action::Next), Ok(Outcome::Boundary));
        assert_eq!(queue.apply(OWNER, Action::Previous), Ok(Outcome::Boundary));
    }

    /// spec: docs/specs/queue.spec.md#editing
    #[test]
    fn removing_last_selection_falls_back_to_predecessor() {
        let mut queue = mixed();
        plays(&mut queue, Action::Select(REPEAT), REPEAT, MediaKind::Video);
        assert_eq!(
            queue.apply(OWNER, Action::Remove(FIRST)),
            Ok(Outcome::Edited)
        );
        assert_eq!(snapshot(&queue).selected, Some(REPEAT));
        assert_eq!(
            queue.apply(OWNER, Action::Remove(REPEAT)),
            Ok(Outcome::Edited)
        );
        assert_eq!(snapshot(&queue).selected, Some(SONG));
    }

    /// spec: docs/specs/queue.spec.md#playback
    /// spec: docs/specs/queue.spec.md#profile-and-snapshot
    #[test]
    fn empty_snapshot_accepts_first_add_and_only_retries_on_request() {
        let empty = Snapshot {
            profile: OWNER,
            entries: Vec::new(),
            selected: None,
        };
        let mut queue = Queue::restore(OWNER, empty).expect("valid empty snapshot");
        assert_eq!(
            queue.apply(OWNER, Action::Failed(FIRST)),
            Err(QueueError::InvalidSelection)
        );
        assert_eq!(
            queue.apply(OWNER, Action::Add(FIRST, media(MediaKind::Video))),
            Ok(Outcome::Edited)
        );
        assert_eq!(
            queue.apply(OWNER, Action::Failed(FIRST)),
            Ok(Outcome::Boundary)
        );
        assert_eq!(queue.apply(OWNER, Action::Next), Ok(Outcome::Boundary));
        plays(&mut queue, Action::Select(FIRST), FIRST, MediaKind::Video);
    }

    /// spec: docs/specs/queue.spec.md#playback
    /// spec: docs/specs/queue.spec.md#profile-and-snapshot
    #[test]
    fn restore_preserves_failed_occurrences_until_explicit_retry() {
        let mut queue = mixed();
        plays(&mut queue, Action::Next, SONG, MediaKind::Music);
        plays(&mut queue, Action::Failed(SONG), REPEAT, MediaKind::Video);
        let saved = snapshot(&queue).clone();
        drop(queue);
        let mut restored = Queue::restore(OWNER, saved.clone()).expect("valid snapshot");
        assert_eq!(snapshot(&restored), &saved);
        plays(&mut restored, Action::Previous, FIRST, MediaKind::Video);
        plays(&mut restored, Action::Next, REPEAT, MediaKind::Video);
        assert_eq!(
            restored.apply(OWNER, Action::Failed(REPEAT)),
            Ok(Outcome::Boundary)
        );
        assert_eq!(snapshot(&restored).selected, Some(REPEAT));
        assert_eq!(
            snapshot(&restored)
                .entries
                .last()
                .expect("repeat")
                .availability,
            Availability::Failed
        );
        plays(&mut restored, Action::Select(SONG), SONG, MediaKind::Music);
        assert_eq!(restored.apply(OWNER, Action::Next), Ok(Outcome::Boundary));
        plays(
            &mut restored,
            Action::Select(REPEAT),
            REPEAT,
            MediaKind::Video,
        );
        plays(&mut restored, Action::Previous, SONG, MediaKind::Music);
    }

    /// spec: docs/specs/queue.spec.md#editing
    /// spec: docs/specs/queue.spec.md#playback
    #[test]
    fn invalid_edits_and_stale_failures_are_atomic() {
        let mut queue = mixed();
        let original = snapshot(&queue).clone();
        let missing = EntryId(404);
        for (action, error) in [
            (Action::Select(missing), QueueError::MissingEntry),
            (Action::Remove(missing), QueueError::MissingEntry),
            (Action::Move(missing, 0), QueueError::MissingEntry),
            (Action::Move(SONG, 3), QueueError::InvalidPosition),
            (
                Action::Add(FIRST, media(MediaKind::Music)),
                QueueError::DuplicateEntry,
            ),
            (Action::Failed(SONG), QueueError::InvalidSelection),
        ] {
            assert_eq!(queue.apply(OWNER, action), Err(error));
            assert_eq!(snapshot(&queue), &original);
        }
    }

    /// spec: docs/specs/queue.spec.md#profile-and-snapshot
    #[test]
    fn another_profile_cannot_read_edit_or_restore() {
        let mut queue = mixed();
        let other = ProfileId(2);
        let original = snapshot(&queue).clone();
        assert_eq!(queue.snapshot(other), Err(QueueError::WrongProfile));
        assert_eq!(
            queue.apply(other, Action::Remove(FIRST)),
            Err(QueueError::WrongProfile)
        );
        assert_eq!(snapshot(&queue), &original);
        assert_eq!(
            Queue::restore(other, original).unwrap_err(),
            QueueError::WrongProfile
        );
    }

    /// spec: docs/specs/queue.spec.md#profile-and-snapshot
    #[test]
    fn reject_inconsistent_snapshots_and_endpoints() {
        let mut queue = mixed();
        let mut saved = snapshot(&queue).clone();
        saved.selected = None;
        assert_eq!(
            Queue::restore(OWNER, saved.clone()).unwrap_err(),
            QueueError::InvalidSelection
        );
        saved.selected = Some(EntryId(404));
        assert_eq!(
            Queue::restore(OWNER, saved.clone()).unwrap_err(),
            QueueError::InvalidSelection
        );
        saved.selected = Some(FIRST);
        saved.entries.last_mut().expect("repeat").id = FIRST;
        assert_eq!(
            Queue::restore(OWNER, saved).unwrap_err(),
            QueueError::DuplicateEntry
        );
        let endpoint = Media {
            title: TitleId::new("https://example.invalid/item").expect("nonblank"),
            ..media(MediaKind::Music)
        };
        assert_eq!(
            queue.apply(OWNER, Action::Add(EntryId(40), endpoint.clone())),
            Err(QueueError::InvalidTitle)
        );
        let mut saved = snapshot(&queue).clone();
        saved.entries.first_mut().expect("video").media = endpoint;
        assert_eq!(
            Queue::restore(OWNER, saved).unwrap_err(),
            QueueError::InvalidTitle
        );
    }
}
