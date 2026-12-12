---
description: Entry, remote navigation and return for the Hearth theme.
tags: [specs, theme, old]
superseded_by: '[[specs/vision-flow.spec]]'
commit: 3156706
---

# Hearth navigation flow

Apply the shared logical contract in [[screens/sample-library.screen]] through the theme route in [[specs/theme-contract.spec]].

## Rules

- Open the available sample library on entry.
- Back returns to the home action that opens the library.
- Omit the library route when its contributions are unavailable. All available actions remain reachable with directions, OK and Back.

## Covers

- `packages/hearth-components/src/lib.rs`
