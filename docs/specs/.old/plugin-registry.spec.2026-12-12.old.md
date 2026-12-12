---
description: Which plugin manifests the registry accepts and what themes can discover in a committed batch.
tags: [specs, plugins, old]
superseded_by: '[[specs/plugin-registry.spec]]'
commit: 3156706
---

# Plugin registry

The composition root selects candidate plugin releases. Registration validates the complete set of candidates against the installed set before exposing contributions. Plugins and themes ship in the app bundle. Every bundled plugin and theme supplies a versioned manifest.

## Rules

- Plugins and themes share one installation namespace, manifest format and dependency protocol. Each release carries its own exact semantic version. The manifest declares its bundle kind. A theme has its own release ID, exposes no visual values in the registry and is eligible for selection only while enabled. Only plugins publish contribution families. Dependencies of either bundle kind must resolve to plugins. A plugin cannot be selected as a theme.
- The composition root resolves the preferred bundled theme after applying enable and disable operations. A disabled preference falls back to the lexically first enabled theme. An unknown theme and an installation with no enabled theme each fail before a renderer starts. Changing themes during use may select only enabled themes.
- Each plugin has one lowercase ASCII kebab-case ID and an exact semantic version. Each contribution has a local ID using the same grammar. The pair (plugin ID, local ID) identifies its contribution and catalogue label. Different plugins may use the same local ID.
- Register one release per plugin ID. Dependencies name a plugin ID and a Cargo-style semantic version requirement. All dependency ranges must match the selected versions, including Cargo's prerelease rules. The bundle selects one release of each plugin.
- Resolve a batch in dependency order independently of manifest order. When several are eligible, the lexically first ID goes first. Reject missing dependencies, mismatches, duplicate plugin IDs and cycles.
- A manifest advertises each implemented capability family with its protocol major. Version one of category, setting and screen is supported in this slice. Reject unsupported majors and contributions for an undeclared family. A future family can define its own contract without changing existing majors.
- A plugin's local contribution IDs are unique across all its families. The category of a screen or setting resolves to a category contributed by its own plugin. Themes may omit any contribution. A screen descriptor identifies a logical screen and category; renderer elements, component names, tokens and colours never appear in it.
- The manifest format has a major version independent of the plugin release and each capability. Accept format one.
- Registration enables the releases in the batch. All their dependencies must be enabled. Disabling a plugin hides its contributions immediately; refuse while an enabled plugin or theme still requires it. Re-enabling restores exactly its original contributions after checking its dependencies are enabled. Repeating an already effective transition succeeds. Unknown IDs fail.
- Each batch is atomic. After any failure the installed order and all visible contributions are exactly as before the call. Registration and discovery have no external effects.
- The example plugin registers a sample library category, an interface-language setting and the sample library screen. Their names come from the plugin message catalogue at presentation time.

## Covers

- `packages/core/`
- `packages/plugin-sample/`
- `packages/theme-hearth/src/manifest.rs`
- `packages/theme-orbit/src/manifest.rs`
- `apps/native/src/bundle.rs`

## References

- [Cargo dependency requirements](https://doc.rust-lang.org/cargo/reference/specifying-dependencies.html)
- [Silo plugin SDK capability families](https://github.com/Silo-Server/silo-plugin-sdk)
- [Zed extension development](https://zed.dev/docs/extensions/developing-extensions)
- [Libretro interface](https://docs.libretro.com/development/cores/developing-cores/)
