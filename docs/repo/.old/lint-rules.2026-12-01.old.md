---
description: Previous licence policy for the workspace dependency gate.
tags: [repo, lint, old]
superseded_by: '[[repo/lint-rules#Bindings]]'
commit: 3c6ff48
---

# Lint rules

## Bindings

Use oxlint for JS and TS syntax, Clippy for typed Rust, and the compiler for native diagnostics. Keep existing
formatters, doc-links, cargo-machete and cargo-deny as the checks for their own inputs. The dependency gate permits
MIT, Apache-2.0 and Unicode-3.0 for third-party crates. `packages/lints/cargo-deny.toml` records that policy.
The custom Rust syntax trade-off is recorded in [[adr/0014-stable-syntax-lints.adr]].
