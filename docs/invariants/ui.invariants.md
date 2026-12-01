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
