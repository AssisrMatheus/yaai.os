---
description: Documentation encyclopedia, history, link, screen, and glossary invariants.
tags: [invariants, docs, old]
superseded_by: '[[invariants/docs.invariants#INV-DOCS-001: docs/ is the source of truth; code reproduces it]]'
commit: 7449e8d
---

# Documentation invariants: INV-DOCS-001

## INV-DOCS-001: docs/ is the source of truth; code reproduces it

Active · Decided: 2026-11-26, owner

Behaviour, rules, decisions, and screens are defined under `docs/` before code is written. When code and a governing doc disagree, the code is wrong; a doc changes only when the user driving the agent decides to change it.

Explained in [[repo/workflow]] and [[adr/0001-docs-first.adr]].
