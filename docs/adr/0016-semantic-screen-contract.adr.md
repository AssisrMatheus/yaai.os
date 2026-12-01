---
description: Record where a plugin screen ends and its theme begins.
tags: [adr]
status: accepted
---

# Host logical contributions in theme-owned flows

On 2026-12-01 the owner approved a shared implementation-neutral contribution screen contract and a separate per-theme flow. The plugin supplies typed logical items, actions and catalogue keys. The theme maps supported capabilities to its own components and handles navigation. See [[screens/sample-library.screen]].

## Considered options

Per-theme plugin screens would multiply documentation and expose theme dependencies. Sharing visual components would prevent themes from owning independent design systems. An unrestricted drawing callback could bypass six-button navigation and visual enforcement.

## Consequences

Authors of themes implement presentations for supported capabilities. Authors of plugins express interactions through capability contracts. A host may omit a contribution it cannot present. If it advertises support, it must provide each required action and accessible name.
