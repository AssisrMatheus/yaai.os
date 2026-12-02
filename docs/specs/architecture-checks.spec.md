---
description: Which architecture, UI ownership and source privacy mistakes block the repository lint gate.
tags: [specs, architecture, lint]
---

# Architecture checks

Run these checks through the existing lint entry point. Violations identify the source path and the governing best-practice rule. Use compile failures and behaviour tests for invariants that have a stronger type-level or runtime oracle.

## Rules

### Layer graph

Read shipped Rust package dependencies, including aliases and optional and platform-specific dependencies. Check direct and transitive product layer edges. A pure package must stay within its explicitly allowed pure dependency closure. Check its source for forbidden ambient APIs even without new Cargo dependencies. The host reducer in the mixed GPUI workspace may import only its audited pure units and the launch configuration data types. Renderer APIs, ambient I/O and sibling runtime modules are forbidden there, including through aliases. Themes cannot reach other themes. Plugins cannot reach themes or primitive controls. A screen may use an approved controller but cannot directly import primitives.

The GPUI renderer binds roles and click handlers through its shared native control module so every use inherits cursor feedback. The source check rejects direct GPUI role and click bindings elsewhere in the renderer.

### Component inventory

Check each theme component against a governing component document and an executable gallery entry covering its declared cases. Discover a pure projection by its public function returning a component with typed semantic appearance. Check for a corresponding call in the gallery, the exhaustive state tables and the iterator that enumerates those tables. The gallery tests check the executable cross product. A component’s source cannot construct raw visual values, implement control input handlers or embed user-visible text. Emit a rule-linked finding when a required entry or document is removed.

### Source privacy

Check repository-authored text, including hidden configuration, documentation history and comments, for forbidden source identifiers. The commit-message hook scans each proposed message with the same fingerprints before commit. Store only fingerprints in the checker. Ignore ignored external sources and generated build products.

## Covers

- `tooling/lint/`
- `packages/lints/`
