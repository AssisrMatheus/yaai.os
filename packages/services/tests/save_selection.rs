//! Cancellation and reconciliation of the sample library save, headless.
//!
//! spec: docs/specs/example-service.spec.md

use std::cell::Cell;
use yaai_adapter_memory::{FixtureCatalogue, MemorySelectionStore};
use yaai_repositories::TitleId;
use yaai_services::{MAX_PAGE, SampleLibraryService, SaveOutcome, ServiceError};

fn service() -> SampleLibraryService<FixtureCatalogue, MemorySelectionStore> {
    SampleLibraryService::new(FixtureCatalogue::default(), MemorySelectionStore::new())
}

#[test]
fn committed_save_is_authoritative() {
    let service = service();
    let id = TitleId::new("title-42").unwrap();
    assert_eq!(
        service.save_selection(&id, || false),
        Ok(SaveOutcome::Committed(id.clone()))
    );
    assert_eq!(service.confirmed_selection(), Ok(Some(id)));
}

#[test]
fn cancellation_before_commit_leaves_store_unchanged() {
    let service = service();
    let first = TitleId::new("title-1").unwrap();
    let _ = service.save_selection(&first, || false).unwrap();
    let second = TitleId::new("title-2").unwrap();
    assert_eq!(
        service.save_selection(&second, || true),
        Ok(SaveOutcome::CancelledBeforeCommit)
    );
    assert_eq!(service.confirmed_selection(), Ok(Some(first)));
}

#[test]
fn cancellation_after_commit_is_reconciled_by_read() {
    let service = service();
    let id = TitleId::new("title-7").unwrap();
    let cancelled = Cell::new(false);
    let outcome = service.save_selection(&id, || cancelled.get()).unwrap();
    cancelled.set(true); // cancel arrives after the write was committed
    assert_eq!(outcome, SaveOutcome::Committed(id.clone()));
    assert_eq!(service.confirmed_selection(), Ok(Some(id)));
}

#[test]
fn unknown_title_is_rejected_before_any_write() {
    let service = service();
    let id = TitleId::new("title-10000").unwrap();
    assert_eq!(
        service.save_selection(&id, || false),
        Err(ServiceError::UnknownTitle(id))
    );
    assert_eq!(service.confirmed_selection(), Ok(None));
}

#[test]
fn pages_are_capped() {
    let service = service();
    assert_eq!(service.count(), Ok(10_000));
    assert_eq!(service.page(0, 5_000).unwrap().len(), MAX_PAGE);
    assert_eq!(service.page(9_999, 10).unwrap().len(), 1);
}
