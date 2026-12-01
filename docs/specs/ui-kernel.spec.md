---
description: How a control proposes a change to the model that owns it.
tags: [specs, ui]
---

# UI kernel

The kernel supplies plain data to renderer-free controls. The owning TEA model is the store.

## Rules

- A controlled option distinguishes an owner-supplied value from the default used at initialization. Neither form can mutate a model.
- Every change contains the proposed value and a reason. Applying and refusing it are decisions of the owner's update.
- A primitive pairs model state with its interaction API. Renderers and platform handles stay outside both.
- Collection positions describe the owner's current logical order. The host remaps or resets positions on reorder. An off-screen item has the same position whether mounted or virtualised.

## Covers

- `packages/ui-kernel/`

## References

- [UI SDK kernel](https://github.com/vercel-labs/ui/tree/941398eca5e21ec443cfa6083d3e0c106e4ebc1b/packages/core/src/foundation/kernel)
