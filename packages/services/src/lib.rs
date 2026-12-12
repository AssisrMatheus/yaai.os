//! The example service behind the sample library.
//!
//! [`SampleLibraryService`] owns the business decisions: it bounds reads,
//! validates a selection against the catalogue (BP-DATA-002), consults a
//! commit guard immediately before the irreversible write,
//! and offers an authoritative read for reconciliation. It receives the
//! external source adapter and the device repository as injected dependencies
//! and never constructs them (BP-DATA-010, BP-MOD-010). It holds no UI state:
//! request identities, optimistic values and stale-result discard belong to
//! the screen's TEA model.
//!
//! spec: docs/specs/example-service.spec.md

// spec: docs/specs/identity.spec.md
pub mod identity;

// spec: docs/specs/queue.spec.md
pub mod queue;

use core::fmt;
use yaai_repositories::{
    RepositoryError, SelectionRepository, SourceError, Title, TitleId, TitleSource,
};

/// Largest page a caller may read in one call; larger requests are capped.
pub const MAX_PAGE: usize = 200;

/// How a save that did not fail ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SaveOutcome {
    /// The selection was written.
    Committed(TitleId),
    /// Cancellation was observed before the write; the store is unchanged.
    CancelledBeforeCommit,
}

/// Why a service call failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ServiceError {
    /// The catalogue holds no such title.
    UnknownTitle(TitleId),
    /// The external source failed.
    Source(SourceError),
    /// The device store failed.
    Repository(RepositoryError),
}

impl From<SourceError> for ServiceError {
    fn from(error: SourceError) -> Self {
        Self::Source(error)
    }
}

impl From<RepositoryError> for ServiceError {
    fn from(error: RepositoryError) -> Self {
        Self::Repository(error)
    }
}

impl fmt::Display for ServiceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownTitle(id) => write!(f, "no title with id {id}"),
            Self::Source(error) => error.fmt(f),
            Self::Repository(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for ServiceError {}

/// The sample library's service, generic over its injected dependencies.
#[derive(Debug)]
pub struct SampleLibraryService<S, R> {
    /// External catalogue adapter.
    source: S,
    /// Device store of the saved selection.
    repository: R,
}

impl<S: TitleSource, R: SelectionRepository> SampleLibraryService<S, R> {
    /// Wire the service to its source adapter and repository.
    pub fn new(source: S, repository: R) -> Self {
        Self { source, repository }
    }

    /// Number of titles in the catalogue.
    ///
    /// # Errors
    ///
    /// Returns [`ServiceError::Source`] when the source fails.
    pub fn count(&self) -> Result<usize, ServiceError> {
        Ok(self.source.count()?)
    }

    /// Titles from `offset`, at most `min(limit, MAX_PAGE)` of them, so the
    /// screen materialises only its visible range.
    ///
    /// # Errors
    ///
    /// Returns [`ServiceError::Source`] when the source fails.
    pub fn page(&self, offset: usize, limit: usize) -> Result<Vec<Title>, ServiceError> {
        Ok(self.source.page(offset, limit.min(MAX_PAGE))?)
    }

    /// The authoritative saved selection, used to reconcile after a failure or
    /// a cancellation that may have raced a commit.
    ///
    /// # Errors
    ///
    /// Returns [`ServiceError::Repository`] when the store fails.
    pub fn confirmed_selection(&self) -> Result<Option<TitleId>, ServiceError> {
        Ok(self.repository.load()?)
    }

    /// Save `id` as the selection unless the caller blocks the commit.
    ///
    /// Cancel safety: the guard runs once, after validation and immediately before the write.
    /// The worker atomically claims its commit here and blocks the write if cancellation won.
    /// A claimed write returns its actual repository outcome (BP-RUST-091).
    ///
    /// # Errors
    ///
    /// Returns [`ServiceError::UnknownTitle`] for an id outside the catalogue,
    /// or the source or store failure.
    pub fn save_selection(
        &self,
        id: &TitleId,
        block_commit: impl FnOnce() -> bool,
    ) -> Result<SaveOutcome, ServiceError> {
        if !self.source.contains(id)? {
            return Err(ServiceError::UnknownTitle(id.clone()));
        }
        if block_commit() {
            return Ok(SaveOutcome::CancelledBeforeCommit);
        }
        self.repository.save(id)?;
        Ok(SaveOutcome::Committed(id.clone()))
    }
}
