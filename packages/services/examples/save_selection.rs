//! Headless walk through the sample library save: commit, cancel before
//! commit, and reconcile by authoritative read.
//!
//! Run with `cargo run -p yaai-services --example save_selection`.
//!
//! spec: docs/specs/example-service.spec.md

use std::io::{self, Write};
use yaai_adapter_memory::{FixtureCatalogue, MemorySelectionStore};
use yaai_repositories::TitleId;
use yaai_services::SampleLibraryService;

fn main() -> io::Result<()> {
    let mut out = io::stdout().lock();
    let service =
        SampleLibraryService::new(FixtureCatalogue::default(), MemorySelectionStore::new());
    let first = TitleId::new("title-1").map_err(io::Error::other)?;
    let second = TitleId::new("title-2").map_err(io::Error::other)?;

    let saved = service
        .save_selection(&first, || false)
        .map_err(io::Error::other)?;
    writeln!(out, "save title-1: {saved:?}")?;
    let cancelled = service
        .save_selection(&second, || true)
        .map_err(io::Error::other)?;
    writeln!(out, "save title-2 with cancel requested: {cancelled:?}")?;
    let confirmed = service.confirmed_selection().map_err(io::Error::other)?;
    writeln!(out, "authoritative selection: {confirmed:?}")?;
    Ok(())
}
