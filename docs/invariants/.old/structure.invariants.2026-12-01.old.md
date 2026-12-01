---
description: Monorepo directory layout, workspace boundary, and language-choice invariants.
tags: [invariants, structure, old]
superseded_by: '[[invariants/structure.invariants]]'
commit: c365814
---

# structure invariants

## INV-STRUCTURE-002: Rust first; otherwise TypeScript with oxfmt and oxlint

Active · Decided: 2026-11-26, owner

New apps, packages, and tooling default to Rust. Where Rust is not the right fit, use TypeScript formatted with `oxfmt`, linted with `oxlint`, executed with `bun`, and managed with `pnpm`; never introduce alternative JS package managers or TypeScript runners.

Explained in [[best-practices/rust.rules]], [[best-practices/typescript.rules]], and [[adr/0002-rust-first.adr]].
