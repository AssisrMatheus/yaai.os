---
description: The workspace kinds of the monorepo, what each owns, how to add a workspace, and which language to use.
tags: [repo, structure, old]
superseded_by: '[[repo/structure]]'
commit: c365814
---

# Repository structure

Rust first (INV-STRUCTURE-002, ADR 0002; [[best-practices/rust.rules]]). Use TypeScript only when Rust does not fit:
formatted by `oxfmt`, linted by `oxlint`, run with `bun`, packages installed by `pnpm`. Other languages follow
[[best-practices/typescript.rules]], which refers to the Rust page. The Rust toolchain is pinned in `rust-toolchain.toml`.
