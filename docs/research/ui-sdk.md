---
description: Which UI SDK contracts transfer to a remote-driven Rust control and how to verify a port.
tags: [research, ui]
---

# UI SDK ports

Checked 2026-12-01 against the source of @ui-sdk/core 0.1.0-beta.23, revision 941398eca5e21ec443cfa6083d3e0c106e4ebc1b. The repository root licence is Apache-2.0. No root NOTICE is present. The Rust implementation below was independently written from observed behaviour. When redistributing upstream material include its licence, retain applicable notices, and mark modified files.

## What the source implements

The kernel owns a store, controlled options, named parts, cancellable change details and subscriptions. A primitive defines initial state, an API and slots once. A renderer adapter binds slots and translates semantic attributes to its framework. Upstream core is framework independent but parts of its foundation use browser elements, timers, focus events and document order. The listbox exposes root, item and item-indicator among other slots; manual activation separates moving focus from choosing an item.

| Upstream                                    | Rust correspondence                                       | Why it differs                                                                  |
| ------------------------------------------- | --------------------------------------------------------- | ------------------------------------------------------------------------------- |
| store, controlled value, defaultValue       | Plain model state and Controlled::Value / Default         | The TEA owner decides each proposed change                                      |
| createChange, onValueChange(value, details) | Change with a typed value and reason, routed as a message | Refusal drops a proposed change before state or focus moves                     |
| createRovingFocus, roving.bind              | create_roving_focus, bind_roving_focus                    | Borrow logical item count and current position, independent of mounted elements |
| createSelection, choose                     | create_selection, choose                                  | A single selectable value with a reason suffices for this slice                 |
| definePrimitive, slots, api                 | define_primitive, ListboxPart, Listbox                    | Exhaustive part and input enums also work in headless tests                     |
| createParts                                 | create_parts in the renderer adapter                      | Adapter supplies platform input, accessibility nodes and physical focus         |
| live state                                  | Local subscription to changed parts                       | No frame tick, element handle or timer belongs in the model                     |

Spatial focus uses geometry; grid focus uses rows and columns; roving focus moves one stop along an axis. Forms manage field values and validity, disclosure manages open state, popups coordinate dismissal and focus restoration, and direct manipulation and drag/drop coordinate pointer sessions. None of those latter functions is needed to choose a single item with a remote. Inference: the smallest useful port has one roving axis and explicit activation, with Back and perpendicular arrows available to the host.

## Review a port

Check the package version and commit. Compare the specific foundation file, its tests, the consuming control and its named slots against the pinned version. The docs for this revision live in apps/docs/content/docs and packages/core/skills/ui-sdk. Check disabled, boundary, reading direction, refusal and modality behaviour first. Record additions or changed semantics before changing the Rust spec. Review the licence and notices again. Append the new revision and date to the individual port. Run its isolated primitive fixture, deliberately break the behaviour, confirm that the test fails, restore it and rerun. Verify platform focus separately from the logical stop.

## References

- [Source and licence](https://github.com/vercel-labs/ui/tree/941398eca5e21ec443cfa6083d3e0c106e4ebc1b)
- [Core foundation](https://github.com/vercel-labs/ui/tree/941398eca5e21ec443cfa6083d3e0c106e4ebc1b/packages/core/src/foundation)
- [Listbox implementation](https://github.com/vercel-labs/ui/tree/941398eca5e21ec443cfa6083d3e0c106e4ebc1b/packages/core/src/components/listbox)
- [Writing behaviours and primitives](https://github.com/vercel-labs/ui/tree/941398eca5e21ec443cfa6083d3e0c106e4ebc1b/.agents/skills/ui-sdk-write-code)
- [Testing reference](https://github.com/vercel-labs/ui/blob/941398eca5e21ec443cfa6083d3e0c106e4ebc1b/packages/core/skills/ui-sdk/references/testing.md)
- [UI SDK documentation](https://ui-sdk.dev/docs)
