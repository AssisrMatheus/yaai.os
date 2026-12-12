---
description: Entry, remote navigation and return for the Orbit theme.
tags: [specs, theme, old]
superseded_by: '[[specs/vision-flow.spec]]'
commit: 3156706
---

# Orbit navigation flow

Apply the shared logical contract in [[screens/sample-library.screen]] through the theme route in [[specs/theme-contract.spec]].

## Rules

- Enter at the category rail. OK on the library opens its first available title.
- Back restores the library category in the rail.
- Omit the library route when its contributions are unavailable. All available actions remain reachable with directions, OK and Back.

## Covers

- `packages/orbit-components/src/lib.rs`
