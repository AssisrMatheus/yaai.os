---
description: Framework-neutral rules for where a component comes from, how it is composed and named, and how it is made ready for people and agents to operate.
tags: [best-practices, ui]
---

# User interface components

GPUI renders the TEA view. State and effects are in [[best-practices/ui-state.rules]], links and
transitions in [[best-practices/navigation.rules]], styling in [[best-practices/design-tokens.rules]], screens are specified in
`docs/screens/` first (ADR 0006).

## Where a component comes from

### BP-UI-001: Look before writing a component

Look in the active theme first. For a missing interactive control, find the primitive, then its shared behaviours, then the upstream UI SDK implementation. Document a new behaviour only after checking for an existing one.
Why: A second control duplicates interaction and accessibility fixes.
Check: review

### BP-UI-002: Build controls from primitive parts

Build interactive controls from named primitive parts. Each part supplies its role, action and state through the renderer adapter.
Why: Hand-built hit targets can lose keyboard activation or assistive semantics.
Check: review

### BP-UI-003: Use one behaviour layer

Share renderer-free Rust behaviours and primitives across themes. Put focus, key, pointer, cancellation and timing policy there. Bindings translate events into messages.
Why: Independent input policies produce inconsistent results on the same remote.
Check: review

### BP-UI-004: Expose theme components to screens

Only the component package can import primitive controls on behalf of a theme. The screen composes its theme’s components. Plugin code requests documented contribution capabilities.
Why: A dependency boundary keeps raw controls and the wrong theme’s look out of screens.
Check: lint

### BP-UI-005: Import the shared behaviour

Use the behaviour package from the primitive. Extend the shared implementation when its tested interaction changes.
Why: A local copy loses later fixes.
Check: review

### BP-UI-006: Render from the model

A component receives typed state and emits typed intents. A screen routes them through update. Only a command can call a service.
Why: Rendering the same model produces the same gallery and application state.
Check: review

## Composition and props

### BP-UI-007: Compose parts around one state owner

Parts with variable order or presence receive one model projection. Their actions return to the same update function.
Why: Reordering slots preserves the control’s state and focus.
Check: review

### BP-UI-008: Use named slots for content

Pass typed child content or named slots when callers supply parts. Declare which slots may be empty.
Why: A slot describes the caller’s choice without an open-ended configuration tree.
Check: review

### BP-UI-028: Accept rich content for displayed copy

Pass localised text or typed rich-text spans for visible copy. Pass plain text for a resolved accessible name. A screen contribution can supply typed message references without importing a renderer.
Why: callers keep localisation markup and composition in the copy ([[best-practices/i18n.rules]]).
Check: review

### BP-UI-009: Express exclusive choices as enums

Use a Rust enum for each variant axis and a single sum type for mutually exclusive states. Compile-fail tests exercise forbidden prop combinations.
Why: Invalid combinations cannot reach a renderer.
Check: test

### BP-UI-010: Name props consistently

Use the same option and change names across related controls, in Rust casing. A change carries its new value and reason.
Why: Callers can interpret events across controls.
Check: review

### BP-UI-011: Forward typed interaction semantics

The adapter forwards a part’s stable identity, role, accessible name, focus and input binding. Components expose only supported native options.
Why: Propagation preserves access without exposing raw styling or arbitrary handlers.
Check: review

### BP-UI-012: Choose safe defaults

A plain activation cannot submit or destroy a value. An action with either effect requires an explicit intent. Check native activation in headless tests and retain explicit HTML button types in tooling.
Why: An ambiguous default can commit a form unexpectedly.
Check: lint

### BP-UI-013: Use the shared renderer adapter

Bind each control role through the same parts adapter. A destination styled as an action retains destination semantics.
Why: A changed appearance preserves the advertised accessible action.
Check: review

### BP-UI-014: Give every part a stable identity

Expose named part, state and variant through typed part metadata that the renderer and gallery can inspect.
Why: A state remains identifiable when a theme rearranges its elements.
Check: review

### BP-UI-015: Extract repeated structure at the third copy

Extract a component when the same passive structure appears in three places; not before.
Why: premature components freeze the wrong interface.
Check: review

### BP-UI-016: Keep region failures local

Represent each independently loading region’s error and recovery action in its model.
Why: A failed panel can recover without replacing the surrounding screen.
Check: review

## Layout

### BP-UI-017: Lay out for constraints and viewing distance

Use the available logical bounds, text scale and distance class supplied as environment messages. Check phone, TV and super-ultrawide compositions. Keep text columns bounded and virtualise additional visible rows.
Why: Pixel resolution alone cannot distinguish a monitor at arm’s length from a distant television.
Check: review

### BP-UI-018: Let content set the height

Size text containers by padding and content, never by fixed heights.
Why: translations and long titles get clipped.
Check: review

### BP-UI-019: Document a platform fallback

For every platform-dependent capability, document how the user completes the same task if it is absent.
Why: A missing device feature can otherwise remove a required action.
Check: review

### BP-UI-020: Resolve the initial appearance before showing content

Present a neutral loading state while a command loads persisted settings. The first content render uses the resolved theme, mode and locale.
Why: A wrong first frame flashes on startup.
Check: review

### BP-UI-021: Provide a focus path to revealed content

Any content revealed by hover can also be opened by focus or OK. Back dismisses it and restores focus to the trigger.
Why: A remote cannot hover.
Check: review

## Ready for people and agents

### BP-UI-022: Name every control

Every control has an accessible name from the translations ([[best-practices/accessibility.rules]]).
Why: screen readers and agents find a control by its name.
Check: lint

### BP-UI-023: Make controls operable by agents

Controls an agent should reach are primitive-layer parts with names; actions that need a person's confirmation are marked; a primitive the app writes declares its actions.
Why: agents operate the same controls people do.
Check: review

### BP-UI-024: Check new UI through its accessibility tree first

After building or changing a component, read the screen's accessibility or agent snapshot to check every control is listed, named and operable; use screenshots for what the tree cannot show (layout, colour, focus rings, motion).
Why: the snapshot shows unreachable controls at a fraction of a screenshot's cost.
Check: review

### BP-UI-025: Exercise worst-case content

Check both modes with no items, a missing poster, a long unbroken title, expanded translations, large text, dense content, failed commands and the smallest width. Record the specific state that broke and replay it after repair.
Why: Ordinary demo content conceals real clipping, overflow and inaccessible recovery actions.
Check: review

### BP-UI-026: Test touch surfaces on a real device

A surface meant for touch gets a pass on a real device.
Why: emulators miss sticky hover, tap delay and virtual keyboards.
Check: review

### BP-UI-027: Title every screen

Each screen sets a unique, descriptive title through one title template; the app name appears once.
Why: titles identify screens in history, tabs and assistive technology.
Check: review

### BP-UI-029: Document each component and register its gallery cases

Each theme component has its own component doc and executable gallery entry. Cover every variant, state and mode and make absent entries fail the component inventory check.
Why: a caller can discover the intended control and inspect the appearance of every supported state.
Check: lint

### BP-UI-030: Use hierarchy to explain the task

Choose the theme’s type and composition for the household’s content. Show the current task, its primary action and its focus target without decorative labels. Review the first frame and the focused state at viewing distance.
Why: repeated cards, badges and promotional headings can obscure what the remote currently controls.
Check: review

## Covers

- `apps/`, `packages/` (components, screens and shared presentation code)

## References

- [Async UI and agent diagnostics](https://www.solidjs.com/blog/solid-2-0-the-long-hold/)

- [Emil Kowalski’s design engineering skills](https://github.com/emilkowalski/skills/tree/cdc447ac47ade70daa931b5134a56f9ba0b26e95/skills)
- [Frontend Design](https://agenticskills.io/skills/frontend-design)
- [Impeccable](https://impeccable.style/)
- [Design system references](https://github.com/nextlevelbuilder/ui-ux-pro-max-skill/tree/4229fa16b124c69762646bc0ad8eb5bb83dff072/.claude/skills/design-system/references)
- [UI SDK core](https://ui-sdk.dev/docs)
- [Android TV focus](https://developer.android.com/design/ui/tv/guides/styles/focus-system)
