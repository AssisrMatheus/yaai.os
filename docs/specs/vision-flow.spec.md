---
description: Entry, remote navigation and return for the Vision theme.
tags: [specs, theme]
---

# Vision navigation flow

Apply the shared logical contract in [[screens/sample-library.screen]] through the theme route in [[specs/theme-contract.spec]].

## Rules

- Open the available sample library on entry.
- Back returns to the home action that opens the library. Restore the activated category even after a pointer or accessibility action overrides a different remote focus target.
- Omit the library route when its contributions are unavailable. All available actions remain reachable with directions, OK and Back.

## Covers

- `packages/vision-components/src/lib.rs`
- `packages/ui-gpui/src/tests.rs`
