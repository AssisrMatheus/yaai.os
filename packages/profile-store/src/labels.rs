//! Display labels kept beside, never inside, the opaque queue snapshot.
//! spec: docs/specs/profile-store.spec.md#queue-labels

use super::{StoreError, storage_error, valid_text};
use serde::{Deserialize, Serialize};
use std::{borrow::Cow, collections::BTreeMap};
use yaai_services::queue::{EntryId, Snapshot};

/// Maximum label length in Unicode scalar values.
const LABEL_LIMIT: usize = 512;

/// One occurrence's label. Holds no endpoint, credential, artwork or other metadata.
#[derive(Serialize, Deserialize)]
struct StoredLabel<'a> {
    /// Occurrence identity in the saved snapshot.
    id: u64,
    /// Trimmed display text.
    label: Cow<'a, str>,
}

/// Require exactly one valid label per snapshot entry and encode them in queue order.
/// spec: docs/specs/profile-store.spec.md#queue-labels
pub(super) fn encode(
    snapshot: &Snapshot,
    labels: &[(EntryId, String)],
) -> Result<String, StoreError> {
    let mut by_id = BTreeMap::new();
    for (id, label) in labels {
        let label = label.trim();
        if !valid_text(label, LABEL_LIMIT) || by_id.insert(id.0, label).is_some() {
            return Err(StoreError::InvalidLabel);
        }
    }
    // Snapshot IDs are unique, so equal counts plus full coverage is set equality.
    if by_id.len() != snapshot.entries.len() {
        return Err(StoreError::InvalidLabel);
    }
    let stored = snapshot
        .entries
        .iter()
        .map(|entry| {
            by_id.get(&entry.id.0).map(|label| StoredLabel {
                id: entry.id.0,
                label: Cow::Borrowed(label),
            })
        })
        .collect::<Option<Vec<_>>>()
        .ok_or(StoreError::InvalidLabel)?;
    serde_json::to_string(&stored).map_err(storage_error)
}

/// Return labels only when they match the stored snapshot entry for entry.
/// spec: docs/specs/profile-store.spec.md#queue-labels
pub(super) fn decode(
    snapshot: &Snapshot,
    json: &str,
) -> Result<Vec<(EntryId, String)>, StoreError> {
    let stored: Vec<StoredLabel<'_>> =
        serde_json::from_str(json).map_err(|_| StoreError::InvalidData)?;
    if stored.len() != snapshot.entries.len() {
        return Err(StoreError::InvalidData);
    }
    stored
        .into_iter()
        .zip(&snapshot.entries)
        .map(|(item, entry)| {
            if item.id == entry.id.0 && valid_text(&item.label, LABEL_LIMIT) {
                Ok((entry.id, item.label.into_owned()))
            } else {
                Err(StoreError::InvalidData)
            }
        })
        .collect()
}
