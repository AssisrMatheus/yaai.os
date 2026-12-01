---
description: How a single-choice behaviour requests a change while its host owns the selected value.
tags: [specs, ui, behaviour]
---

# Selection

Port of the single-choice choose operation from createSelection, UI SDK 0.1.0-beta.23, reviewed 2026-12-01. Range, multiple and toggle selection are outside this example.

## Rules

- Choosing an eligible item proposes replacing the previous value with that item's position and the caller's reason.
- An ineligible item or the already selected item yields no change.
- A host can refuse the proposal. A subsequent choice uses the value the host actually accepted.

## Covers

- `packages/ui-behaviours/src/selection.rs`
- `packages/ui-behaviours/tests/selection.rs`
- `packages/ui-behaviours/examples/selection.rs`

## References

- [Selection model](https://github.com/vercel-labs/ui/blob/941398eca5e21ec443cfa6083d3e0c106e4ebc1b/packages/core/src/foundation/selection/selection-model.ts)
