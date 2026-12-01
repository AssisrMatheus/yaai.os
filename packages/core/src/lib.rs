//! Distribution-independent plugin manifests and the household contribution registry.
//! spec: docs/specs/plugin-registry.spec.md#rules
#![no_std]

extern crate alloc;

mod manifest;
mod registry;

pub use manifest::{
    BundleId, BundleId as PluginId, BundleKind, Capability, Contribution, ContributionKind,
    InvalidId, LocalId, Manifest, Version, VersionReq,
};
pub use registry::{RegistrationError, Registry};
