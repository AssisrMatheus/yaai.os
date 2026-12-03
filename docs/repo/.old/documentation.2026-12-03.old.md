---
description: How the docs encyclopedia works, how agents find a page, and how to add a page or a scope.
tags: [repo, docs, old]
superseded_by: '[[repo/documentation]]'
commit: 19d638b
---

# The documentation encyclopedia

`docs/` is the encyclopedia of yaai.os and the source of truth: rules, specs, invariants, decisions, screens and best
practices. Code reproduces the docs. When code and a doc disagree, the code is wrong (INV-DOCS-001, ADR 0001). A doc
changes only when the user driving the agent decides it; the superseded text moves to `.old/` ([[repo/history]]).
