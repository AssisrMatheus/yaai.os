---
description: Proposed compatibility and dependency rules for a bundle.
tags: [adr]
status: proposed
---

# Version releases and protocols independently

Proposed on 2026-12-01. Give each bundle one exact release per plugin ID, dependency requirements using Cargo SemVer semantics, a manifest format major and a separate major for each capability family. Validate the batch atomically in deterministic dependency order. See [[specs/plugin-registry.spec]].

## Considered options

One global ABI version ties independent capabilities together. Runtime selection among multiple installed releases needs a solver and makes a fixed bundle harder to reproduce. Directory-versioned interfaces suit downloadable components and remain an option if distribution changes.

## Consequences

A bundle builder must resolve actual releases in advance. Cycles or incompatible families reject the whole candidate batch before any contribution becomes visible.
