//! Re-embed the ordered SQLite migrations when their files change.
//! spec: docs/specs/device-store.spec.md#connection-and-migrations

/// Tell Cargo to track migration files read by Diesel's procedural macro.
fn main() {
    println!("cargo::rerun-if-changed=migrations");
}
