//! Track the schema files read by the Diesel migration macro.
//! spec: docs/specs/profile-store.spec.md#device-storage

/// Recompile migration data when a migration changes.
fn main() {
    println!("cargo::rerun-if-changed=migrations");
}
