---
description: How the single-choice listbox exposes logical focus, explicit selection and accessible parts.
tags: [specs, ui, primitive]
---

# Listbox

The listbox composes [[specs/roving-focus.spec]] and [[specs/selection.spec]] over [[specs/ui-kernel.spec]]. It follows UI SDK 0.1.0-beta.23 manual activation. The scaffold supports a contiguous logical list of enabled options.

## Rules

- Root exposes the listbox role and item count. An item exposes its option role, position, focus and selection. An item-indicator is visible exactly when that item is selected. An out-of-range item has no parts.
- Directions move focus through roving focus. OK requests selection at focus with item-press. An adapter can send the activated position for a pointer or accessibility activation. Back always yields to the host.
- A virtualised list can describe any in-range position without materialising siblings. Rendering parts preserves model state. No part carries a colour, label or renderer handle. Components provide localised accessible names.
- Input proposes separate focus and selection messages. Only update accepts those messages, revalidating the position against the current count. A host that refuses a proposal sees no change in subsequent parts.

- The owning update can inspect logical focus and selection directly. An authoritative selection correction, including clearing selection after cancellation, leaves logical focus and item count intact. An out-of-range correction is ignored.

## Covers

- `packages/ui-primitives/`

## References

- [Listbox root](https://github.com/vercel-labs/ui/blob/941398eca5e21ec443cfa6083d3e0c106e4ebc1b/packages/core/src/components/listbox/listbox-root.ts)
- [Listbox keyboard and press handling](https://github.com/vercel-labs/ui/blob/941398eca5e21ec443cfa6083d3e0c106e4ebc1b/packages/core/src/components/listbox/listbox-root-keyboard.ts)
