---
description: Non-negotiable product and repository invariants (INV-<DOMAIN>-NNN). Use when starting any task, proposing a design change, or checking whether a requirement conflicts with an invariant.
tags: [invariants, index, old]
superseded_by: '[[invariants/SKILL]]'
commit: 7449e8d
---

# Invariants

An invariant is a permanent rule that holds across every change in this repository. **Never break, edit, or work around an invariant.** Only the user changes an invariant; if a task conflicts with or is ambiguous against one, stop and tell the user which `INV-<DOMAIN>-NNN` applies and why.
