---
description: How to port a behaviour and compose it into a theme-owned screen.
tags: [architecture]
---

# Build interactions before rendering

Start at the kernel. Propose a change as a value plus a reason. Controlled and default values enter through the same typed options. Only the hosting update can accept a proposed change. Renderer adapters translate accepted parts to platform roles and physical focus. Per-frame platform resources stay in the adapter.

| Build order       | Ownership                                         | Contract                                                                  |
| ----------------- | ------------------------------------------------- | ------------------------------------------------------------------------- |
| Behaviour         | Shared                                            | One interaction, free of renderer, look and text                          |
| Control primitive | Shared                                            | Named parts, composed behaviours, state and accessibility                 |
| Component         | Theme                                             | Documented structure, translated text, typed variants and semantic tokens |
| Screen            | Theme presentation of shared logical contribution | Theme routes messages, chooses flow and composes components               |

| Upstream vocabulary           | Rust vocabulary                                     |
| ----------------------------- | --------------------------------------------------- |
| createRovingFocus, bind       | create_roving_focus, bind_roving_focus              |
| createSelection, choose       | create_selection, choose                            |
| definePrimitive, slots        | define_primitive, named parts                       |
| createParts                   | create_parts in the renderer adapter                |
| ThingOptions, ThingReason     | ThingOptions, ThingReason                           |
| onValueChange(value, details) | A proposed change message carrying value and reason |

Before porting, find the original foundation behaviour and one consuming control. Check whether its name predicts its effect and distinguishes it from adjacent behaviours. Read the source at a recorded revision and licence, then write a checkable spec. Test the behaviour with a small test primitive, break the implementation once to prove the test detects it and provide a runnable example. Add a new behaviour only after checking the upstream foundation for its job.

The initial ports use UI SDK 0.1.0-beta.23, revision 941398eca5e21ec443cfa6083d3e0c106e4ebc1b, reviewed 2026-12-01. For an upgrade compare the old and new foundation, control, tests, reasons and licence, document semantic differences, update the port spec and repeat the isolated test and example before changing the revision. See [[research/ui-sdk]], [[specs/roving-focus.spec]], [[specs/selection.spec]] and [[specs/listbox.spec]].
