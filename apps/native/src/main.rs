//! Native app composition root; launch the `YouTube` MVP by default.
//! spec: docs/specs/gpui-adapter.spec.md

mod bundle;
mod device_store;
mod environment;
mod playback;
mod youtube;

use theme_vision::semantics::Mode;
use yaai_adapter_memory::{FIXTURE_SIZE, FixtureCatalogue, MemorySelectionStore};
use yaai_services::{SampleLibraryService, SaveOutcome};
use yaai_ui_gpui::SaveResult;

/// Open the MVP by default, or the sample tooling requested by explicit arguments.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    environment::load()?;
    let mut args = std::env::args_os().skip(1);
    let mode = match args.next() {
        None => Some(Mode::Glass),
        Some(flag) if flag == "--opaque" && args.next().is_none() => Some(Mode::Opaque),
        Some(_) => None,
    };
    if let Some(mode) = mode {
        let (view, player) = yaai_ui_gpui::YouTubePlayback::channel();
        yaai_ui_gpui::run_youtube(mode, view, youtube::worker(player), youtube::thumbnail)?;
        return Ok(());
    }
    let (registry, launch) = bundle::configure(std::env::args().skip(1))?;
    let available = sample_available(&registry)?;
    let service =
        SampleLibraryService::new(FixtureCatalogue::default(), MemorySelectionStore::new());
    yaai_ui_gpui::run(
        launch,
        FIXTURE_SIZE,
        available,
        move |index, cancel| match service.page(index, 1).and_then(|page| match page.first() {
            Some(title) => service
                .save_selection(&title.id, || !cancel.try_claim_commit())
                .map(Some),
            None => Ok(None),
        }) {
            Ok(Some(SaveOutcome::Committed(_))) => SaveResult::Saved,
            Ok(Some(SaveOutcome::CancelledBeforeCommit)) => SaveResult::Cancelled,
            Ok(None) | Err(_) => SaveResult::Failed,
        },
    )
}

/// Discover the enabled contribution tree under the registered sample plugin.
fn sample_available(registry: &yaai_core::Registry) -> Result<bool, yaai_core::InvalidId> {
    use yaai_core::{Capability, ContributionKind};
    let plugin = "sample".parse()?;
    let category = "library".parse()?;
    let setting = "interface-language".parse()?;
    let screen = "sample-library".parse()?;
    let has_category = registry
        .contributions(Capability::Category)
        .any(|(owner, entry)| owner == &plugin && entry.id == category);
    let has_setting = registry.contributions(Capability::Setting).any(|(owner, entry)| {
        owner == &plugin && entry.id == setting
            && matches!(&entry.kind, ContributionKind::Setting { category: parent } if parent == &category)
    });
    let has_screen = registry.contributions(Capability::Screen).any(|(owner, entry)| {
        owner == &plugin && entry.id == screen
            && matches!(&entry.kind, ContributionKind::Screen { category: parent } if parent == &category)
    });
    Ok(has_category && has_setting && has_screen)
}
