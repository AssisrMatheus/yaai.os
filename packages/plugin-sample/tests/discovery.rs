//! Verify the bundled example's contributions through the core registry.
//! spec: docs/specs/plugin-registry.spec.md#rules
use yaai_core::{Capability, Registry};

/// A theme can discover all three logical entries without importing the plugin.
#[test]
fn sample_registers_a_category_a_setting_and_a_screen() {
    let mut registry = Registry::default();
    registry
        .register([plugin_sample::manifest().unwrap()])
        .unwrap();
    for (family, name) in [
        (Capability::Category, "library"),
        (Capability::Setting, "interface-language"),
        (Capability::Screen, "sample-library"),
    ] {
        let entries: Vec<_> = registry
            .contributions(family)
            .map(|(owner, entry)| (owner.to_string(), entry.id.to_string()))
            .collect();
        assert_eq!(entries, [("sample".to_owned(), name.to_owned())]);
    }
}
