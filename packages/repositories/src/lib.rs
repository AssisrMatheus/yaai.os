//! Domain values and data-access ports for the sample library.
//!
//! [`TitleSource`] is the port of the external catalogue adapter and
//! [`SelectionRepository`] the port of the device store. Each has an in-memory
//! implementation and a test fake, which is what justifies the seam
//! (BP-MOD-009). Only domain values cross either port (BP-DATA-013).
//!
//! spec: docs/specs/example-service.spec.md

use core::fmt;

/// The source's own stable identifier for a title (BP-DATA-015). Never blank.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TitleId(String);

impl TitleId {
    /// Build an id from a source string, trimming surrounding whitespace.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidTitleId`] when the trimmed string is empty.
    pub fn new(raw: &str) -> Result<Self, InvalidTitleId> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(InvalidTitleId);
        }
        Ok(Self(trimmed.to_owned()))
    }

    /// Borrow the id as a string slice.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for TitleId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A blank title id was supplied to [`TitleId::new`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidTitleId;

impl fmt::Display for InvalidTitleId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("title id must not be empty")
    }
}

impl std::error::Error for InvalidTitleId {}

/// A catalogue title as plain data (BP-DATA-014).
///
/// `name_key` is a message-catalogue key; the UI localises it at presentation
/// time, so no display string crosses the port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Title {
    /// The source's identifier.
    pub id: TitleId,
    /// Message-catalogue key of the localised name.
    pub name_key: String,
}

/// Port of the external catalogue adapter.
pub trait TitleSource {
    /// Number of titles in the catalogue.
    ///
    /// # Errors
    ///
    /// Returns [`SourceError`] when the source cannot be read.
    fn count(&self) -> Result<usize, SourceError>;

    /// Titles in catalogue order from `offset`, at most `limit` of them.
    ///
    /// # Errors
    ///
    /// Returns [`SourceError`] when the source cannot be read (BP-DATA-019).
    fn page(&self, offset: usize, limit: usize) -> Result<Vec<Title>, SourceError>;

    /// Whether the catalogue holds `id`.
    ///
    /// # Errors
    ///
    /// Returns [`SourceError`] when the source cannot be read.
    fn contains(&self, id: &TitleId) -> Result<bool, SourceError>;
}

/// Port of the device store that keeps the household's saved selection.
pub trait SelectionRepository {
    /// The saved selection; `Ok(None)` only when nothing was ever saved.
    ///
    /// # Errors
    ///
    /// Returns [`RepositoryError`] when the store cannot be read.
    fn load(&self) -> Result<Option<TitleId>, RepositoryError>;

    /// Replace the saved selection. This is the irreversible write.
    ///
    /// # Errors
    ///
    /// Returns [`RepositoryError`] when the store cannot be written.
    fn save(&self, id: &TitleId) -> Result<(), RepositoryError>;
}

/// The external source failed; the reason is for logs only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceError(pub String);

impl fmt::Display for SourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "title source failure: {}", self.0)
    }
}

impl std::error::Error for SourceError {}

/// The device store failed; the reason is for logs only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RepositoryError(pub String);

impl fmt::Display for RepositoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "selection store failure: {}", self.0)
    }
}

impl std::error::Error for RepositoryError {}

#[cfg(test)]
mod tests {
    use super::{InvalidTitleId, TitleId};

    #[test]
    fn title_id_rejects_blank() {
        assert_eq!(TitleId::new("   "), Err(InvalidTitleId));
    }

    #[test]
    fn title_id_trims() {
        assert_eq!(TitleId::new(" t-1 ").expect("valid").as_str(), "t-1");
    }
}
