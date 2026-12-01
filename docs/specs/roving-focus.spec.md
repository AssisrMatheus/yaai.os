---
description: How directional input moves the one logical focus stop in an ordered group.
tags: [specs, ui, behaviour]
---

# Roving focus

Port of the one-axis movement subset of createRovingFocus and its collection helpers, UI SDK 0.1.0-beta.23, reviewed 2026-12-01. The example has a contiguous range of focusable items. Visibility in the viewport does not change that range.

## Rules

- A nonempty group enters at its remembered valid stop or the first item. An empty group has no stop.
- Arrows along the orientation propose the adjacent position. Horizontal left and right reverse in a right-to-left locale. Vertical movement is independent of the locale.
- At an edge a group can wrap. Without wrapping it yields to its host. A perpendicular direction also yields. A single-item group never proposes a redundant move.
- A move carries the list-navigation reason. The previous stop persists until update accepts the change.
- Binding the current position and moving once take constant space and zero heap allocations regardless of the logical length.

## Covers

- `packages/ui-behaviours/src/roving_focus.rs`
- `packages/ui-behaviours/examples/roving_focus.rs`
- `packages/ui-behaviours/tests/roving_focus.rs`

## References

- [Roving focus](https://github.com/vercel-labs/ui/blob/941398eca5e21ec443cfa6083d3e0c106e4ebc1b/packages/core/src/foundation/focus/roving-focus.ts)
- [Orientation and movement](https://github.com/vercel-labs/ui/blob/941398eca5e21ec443cfa6083d3e0c106e4ebc1b/packages/core/src/foundation/focus/collection.ts)
