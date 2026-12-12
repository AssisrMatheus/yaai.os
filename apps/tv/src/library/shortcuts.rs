//! Bind a Home shortcut to a viewer, server and root library. Row numbers never persist.
//! spec: docs/specs/tv-library.spec.md#discovery
use super::{Reply, Request, Session, lineup::Origin};
use sha2::{Digest, Sha256};
use yaai_profile_store::ProfileStore;
use yaai_services::queue::{ProfileId, SourceId};

/// Fingerprint only non-secret identifiers. The origin binding includes the viewer.
fn key(source: SourceId, id: &str) -> Option<String> {
    let provider = Origin::decode(source)?;
    if provider == Origin::YouTube || id.is_empty() {
        return None;
    }
    let mut hash = Sha256::new();
    hash.update(b"yaai.os/library/v1");
    hash.update(source.0.to_be_bytes());
    hash.update(id.as_bytes());
    Some(format!("{}:{:x}", provider.name(), hash.finalize()))
}

/// Return one optional shortcut per row on a library root only.
#[must_use]
pub fn keys(
    session: &impl Session,
    origin: Origin,
    store: &mut ProfileStore,
    owner: ProfileId,
    count: usize,
) -> Option<Vec<Option<String>>> {
    if !(0..count).any(|index| session.library_key(index).is_some()) {
        return None;
    }
    let source = origin.source(store, owner)?;
    Some(
        (0..count)
            .map(|index| key(source, session.library_key(index)?))
            .collect(),
    )
}

/// A duplicated provider identifier must never select the first row by default.
fn locate(keys: &[Option<String>], expected: &str) -> Option<usize> {
    let mut matches = keys
        .iter()
        .enumerate()
        .filter(|(_, token)| token.as_deref() == Some(expected));
    let (index, _) = matches.next()?;
    matches.next().is_none().then_some(index)
}

/// Resolve from a fresh root, keeping its focus and pagination available to Back.
/// spec: docs/specs/tv-library.spec.md#discovery
pub fn open(
    session: &mut impl Session,
    origin: Origin,
    store: &mut ProfileStore,
    owner: ProfileId,
    expected: &str,
) -> Reply {
    let Ok(preferences) = store.preferences(owner) else {
        return Reply::Storage;
    };
    if !preferences
        .categories
        .iter()
        .any(|item| item.visible && item.key == expected)
    {
        return Reply::Failed;
    }
    let action = if session.connected() {
        Request::Root
    } else {
        Request::Restore
    };
    let root = session.request(store, action);
    let Reply::Page(rows, ..) = &root else {
        return root;
    };
    let Some(index) =
        keys(session, origin, store, owner, rows.len()).and_then(|ids| locate(&ids, expected))
    else {
        return Reply::Failed;
    };
    session.request(store, Request::Open(index))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// spec: docs/specs/tv-library.spec.md#discovery
    #[test]
    fn root_reordering_is_safe_and_ambiguous_or_rebound_keys_fail() {
        let source = SourceId(5);
        let library = key(source, "private-library").expect("Plex shortcut");
        assert!(library.starts_with("plex:"));
        assert!(!library.contains("private-library"));
        let mut rows = vec![key(source, "other"), None, Some(library.clone())];
        assert_eq!(locate(&rows, &library), Some(2));
        rows.reverse();
        assert_eq!(locate(&rows, &library), Some(0));
        assert_eq!(
            locate(&[key(SourceId(9), "private-library")], &library),
            None
        );
        assert_eq!(
            locate(&[key(SourceId(6), "private-library")], &library),
            None
        );
        rows.push(Some(library.clone()));
        assert_eq!(locate(&rows, &library), None);
        assert!(key(SourceId(7), "video").is_none());
    }
}
