# Plugin registry

The composition root passes versioned plugin and theme manifests to `Registry::register`. Themes can discover enabled contributions by capability family. Runtime activation preserves dependency order. The root uses `Registry::select_theme` to resolve an enabled theme before opening its renderer.

Read the [plugin registry contract](../../docs/specs/plugin-registry.spec.md).
