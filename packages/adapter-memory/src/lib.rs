//! In-memory adapters for the sample library ports.
//!
//! [`FixtureCatalogue`] is the fake external catalogue adapter: it derives its
//! placeholder titles from their position, so it holds no item storage.
//! [`MemorySelectionStore`] is the in-memory device repository. Both are owned
//! values with no global state (BP-RUST-101).
//!
//! spec: docs/specs/example-service.spec.md

use std::sync::{Mutex, MutexGuard};
use yaai_repositories::{
    RepositoryError, SelectionRepository, SourceError, Title, TitleId, TitleSource,
};

/// Number of logical items in the sample fixture (sample-library screen).
pub const FIXTURE_SIZE: usize = 10_000;

/// Fake external catalogue of `len` placeholder titles `title-0`..`title-{len-1}`.
#[derive(Debug, Clone, Copy)]
pub struct FixtureCatalogue {
    /// Number of titles.
    len: usize,
}

impl FixtureCatalogue {
    /// A catalogue of `len` placeholder titles.
    #[must_use]
    pub const fn new(len: usize) -> Self {
        Self { len }
    }

    /// The placeholder title at `index`.
    fn title(index: usize) -> Result<Title, SourceError> {
        let id = TitleId::new(&format!("title-{index}"))
            .map_err(|error| SourceError(error.to_string()))?;
        Ok(Title {
            id,
            name_key: format!("sample-title-{index}"),
        })
    }
}

impl Default for FixtureCatalogue {
    fn default() -> Self {
        Self::new(FIXTURE_SIZE)
    }
}

impl TitleSource for FixtureCatalogue {
    fn count(&self) -> Result<usize, SourceError> {
        Ok(self.len)
    }

    fn page(&self, offset: usize, limit: usize) -> Result<Vec<Title>, SourceError> {
        let end = offset.saturating_add(limit).min(self.len);
        (offset..end).map(Self::title).collect()
    }

    fn contains(&self, id: &TitleId) -> Result<bool, SourceError> {
        Ok(id
            .as_str()
            .strip_prefix("title-")
            .and_then(|digits| digits.parse::<usize>().ok())
            .is_some_and(|index| index < self.len && id.as_str() == format!("title-{index}")))
    }
}

/// In-memory device repository holding the saved selection.
#[derive(Debug, Default)]
pub struct MemorySelectionStore {
    /// The saved selection.
    saved: Mutex<Option<TitleId>>,
}

impl MemorySelectionStore {
    /// An empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Lock the slot, reporting poisoning as a store failure (BP-DATA-019).
    fn slot(&self) -> Result<MutexGuard<'_, Option<TitleId>>, RepositoryError> {
        self.saved
            .lock()
            .map_err(|_poisoned| RepositoryError("selection lock poisoned".to_owned()))
    }
}

impl SelectionRepository for MemorySelectionStore {
    fn load(&self) -> Result<Option<TitleId>, RepositoryError> {
        Ok(self.slot()?.clone())
    }

    fn save(&self, id: &TitleId) -> Result<(), RepositoryError> {
        *self.slot()? = Some(id.clone());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{FixtureCatalogue, MemorySelectionStore};
    use yaai_repositories::{SelectionRepository, TitleId, TitleSource};

    #[test]
    fn catalogue_pages_within_bounds() {
        let catalogue = FixtureCatalogue::new(3);
        let page = catalogue.page(2, 10).expect("page");
        assert_eq!(page.len(), 1);
        assert_eq!(page[0].id.as_str(), "title-2");
        assert_eq!(catalogue.page(5, 10).expect("page").len(), 0);
    }

    #[test]
    fn catalogue_contains_only_canonical_ids() {
        let catalogue = FixtureCatalogue::new(3);
        assert!(
            catalogue
                .contains(&TitleId::new("title-2").expect("id"))
                .expect("read")
        );
        assert!(
            !catalogue
                .contains(&TitleId::new("title-3").expect("id"))
                .expect("read")
        );
        assert!(
            !catalogue
                .contains(&TitleId::new("title-02").expect("id"))
                .expect("read")
        );
    }

    #[test]
    fn store_round_trips() {
        let store = MemorySelectionStore::new();
        assert_eq!(store.load().expect("load"), None);
        let id = TitleId::new("title-1").expect("id");
        store.save(&id).expect("save");
        assert_eq!(store.load().expect("load"), Some(id));
    }
}
