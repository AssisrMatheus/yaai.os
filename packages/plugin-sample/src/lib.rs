//! The example library's contributions to the registry.
//! spec: docs/specs/plugin-registry.spec.md#rules
#![no_std]

extern crate alloc;
use alloc::vec;
use yaai_core::{
    Capability, Contribution, ContributionKind, InvalidId, LocalId, Manifest, Version,
};

/// Bundled manifest for the sample library and its language setting.
///
/// # Errors
/// Returns an invalid ID if any bundled identifier violates the manifest grammar.
pub fn manifest() -> Result<Manifest, InvalidId> {
    let mut manifest = Manifest::new("sample".parse()?, Version::new(1, 0, 0));
    let category: LocalId = "library".parse()?;
    manifest.capabilities = [
        (Capability::Category, 1),
        (Capability::Setting, 1),
        (Capability::Screen, 1),
    ]
    .into();
    manifest.contributions = vec![
        Contribution {
            id: category.clone(),
            kind: ContributionKind::Category,
        },
        Contribution {
            id: "interface-language".parse()?,
            kind: ContributionKind::Setting {
                category: category.clone(),
            },
        },
        Contribution {
            id: "sample-library".parse()?,
            kind: ContributionKind::Screen { category },
        },
    ];
    Ok(manifest)
}
