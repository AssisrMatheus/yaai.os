//! Bundled release identity for the Hearth theme.
//! spec: docs/specs/plugin-registry.spec.md#rules
use yaai_core::{InvalidId, Manifest, Version};

/// Report this bundled program's manifest.
///
/// # Errors
/// Returns an error if the compiled theme identifier violates the registry grammar.
pub fn manifest() -> Result<Manifest, InvalidId> {
    Ok(Manifest::theme("hearth".parse()?, Version::new(0, 1, 0)))
}
