---
description: Owner decisions governing ui.
tags: [invariants]
---

# UI invariants

## INV-UI-001: The whole UI follows The Elm Architecture

Active · Decided: 2026-12-01, owner

Shells, themes, screens, subviews, components and native UI represent state as plain data. Only pure update changes it. Input and external events arrive as messages, view projects the model and commands describe effects.

## INV-UI-002: Build UI behaviour first

Active · Decided: 2026-12-01, owner

Shared behaviours and control primitives carry no look, text or renderer. Theme components compose primitives. Screens compose components.

## INV-UI-003: Each theme owns and checks its design system

Active · Decided: 2026-12-01, owner

Each theme owns an independent three-tier token set. Components consume semantic purposes, including component knobs backed by semantic tokens. Misuse fails a check.

## INV-UI-004: Review every UI change against the UI rules

Active · Decided: 2026-12-01, owner

Before reporting a UI change done, review it against the UI, state, tokens, motion, accessibility, navigation, forms and assets rules.

## INV-UI-005: Localise every user-visible string with ICU messages

Active · Decided: 2026-12-01, owner

Use classic ICU MessageFormat catalogues for text in core, plugins, themes, accessible names and native surfaces.

## INV-UI-006: Nothing blocks the UI thread

Active · Decided: 2026-12-01, owner

Commands start I/O and expensive work off the UI thread. Only bounded message handling and visible rendering belong on it.

## INV-UI-007: Every action works with a six-button TV remote

Active · Decided: 2026-12-01, owner

Four directions move focus, OK activates and Back dismisses or returns. No task requires a pointer, Menu, long press or additional keys.

## INV-UI-008: Support and verify cursor interactions on every cursor-capable surface

Active · Decided: 2026-12-02, owner

On native surfaces, including Android with a cursor, and on any future web surface, the cursor must indicate what will happen at its position. Show a pointer over enabled click targets, a text cursor over editable text, and drag feedback from pickup through release. Disabled controls and blocked actions must communicate their unavailable state and suppress the action. A blocking overlay must also prevent clicks from reaching controls behind it.

Before reporting a cursor interaction complete, exercise it through pointer input on each affected surface. Check the cursor feedback and the resulting behaviour together. As applicable, click to activate, place the caret and drag to select text, drag an item to a valid target, and release over a blocked target or cancel. Verify that rejected actions leave the target unchanged and that the cursor reflects the current target after release or cancellation.

## INV-UI-009: Load the likely next content before the viewer asks for it

Active · Decided: 2026-12-18, owner

When focus or hover makes a destination, a next page or a title the likely next request, start reading it in the background at once and let the activation use that result. This holds for profiles, navigation, collection lists, paged shelves and grids, and playback. A prefetch never changes the visible screen, records history or costs the viewer an action. Each surface lists its prefetch points in a spec, such as [[specs/tv-prefetch.spec]].
