---
description: Bind best-practice rules to diagnostics and run the repository lint command.
tags: [repo, lint, old]
superseded_by: '[[repo/lint-rules]]'
commit: 19d638b
---

# Lint rules

Use oxlint for JS and TS syntax, Clippy for typed Rust, and the compiler for native diagnostics. Keep existing
formatters, doc-links, cargo-machete and cargo-deny as the checks for their own inputs. The dependency gate permits
MIT, Apache-2.0 and Unicode-3.0 for third-party crates. `packages/lints/cargo-deny.toml` records that policy.
For the Linux GPUI build approved on 2026-12-01, allow the additional licence terms only for the exact
crate releases identified by the all-target audit. For each duplicate family, skip only its listed older releases. The owner authorises additional exact-version duplicate skips where incompatible dependency requirements make coexistence unavoidable, following BP-DEPS-012.
Compare changed lockfiles with the audited cohorts and remove exceptions as upstream dependencies converge.
See [[research/renderer-dependencies]] for the graph, shipping obligations and audit method.
