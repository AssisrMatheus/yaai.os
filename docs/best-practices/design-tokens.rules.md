---
description: How styles read design tokens, how themes and variants are declared, where styles live, and the typography and polish rules every surface follows.
tags: [best-practices, ui, design]
---

# Design tokens and styling

GPUI receives typed styles resolved within one theme. Motion values are in [[best-practices/motion.rules]].

## Tokens

### BP-TOKEN-001: Keep a complete token set inside each theme

Each theme owns all token names and values. Share only declaration and validation machinery. Plugins and other themes cannot import the set.
Why: Independent themes can evolve without coordinating their visual vocabulary.
Check: test

### BP-TOKEN-002: Layer tokens in three tiers

Only a primitive token stores a raw value. A semantic token references a primitive of the same kind. A component token references a semantic token of that kind. Reject wrong-tier aliases at construction.
Why: Skipping a tier bypasses mode overrides and obscures the value’s purpose.
Check: test

### BP-TOKEN-003: Read semantic tokens in components

Expose only purpose-typed semantic handles to components. Each component-specific adjustment resolves to a semantic handle. Keep the primitive module inaccessible to component and screen code.
Why: Callers cannot depend on the underlying palette.
Check: test

### BP-TOKEN-004: Reject raw visual values in screens and components

Raw colours, font sizes, radii, shadows, durations and curves belong to the theme’s primitive definitions. Reject raw visual constructors and literals in all component and screen production code.
Why: Bypassing a purpose token defeats contrast, mode and motion checks.
Check: lint

### BP-TOKEN-005: Resolve semantic tokens for the active mode

Resolve typed roles through the immutable semantic set selected for the current mode. Rebuild the resolved set only when its inputs change.
Why: All consumers change together without per-frame resolution.
Check: review

### BP-TOKEN-006: Exclude renderer default palettes

Expose only a theme’s typed semantic interface at the component boundary. Construct renderer style values in the adapter from resolved roles.
Why: An imported default colour would bypass the theme.
Check: review

### BP-TOKEN-007: Classify a value by purpose

In order, a value that changes with a mode, has one meaning across three components, or is adjusted by a designer earns a semantic token. A parent adjustment for one component uses a component token. Remaining structural values stay local.
Why: The order avoids parallel names for one purpose.
Check: review

### BP-TOKEN-008: Tokenise appearance and hard-code structure

Use semantic values for colour, type, radii, shadows and motion. Specify layout direction, placement and alignment directly.
Why: Structural decisions express relationships between parts.
Check: review

### BP-TOKEN-009: Expose a component token for a parent adjustment

Give a retunable part a component-specific typed knob backed by a semantic token. Only that component consumes it.
Why: Retuning one control cannot change a neighbouring control.
Check: review

### BP-TOKEN-010: Name tokens by kind and role

Name semantic tokens by value kind, role, variant and state in that order. Name radii and shadows for their surfaces. Keep sizes and colour scales in primitive names.
Why: The call site reveals whether the selected role belongs there.
Check: review

### BP-TOKEN-011: Fix contrast in token pairs

Check text on its surface at 4.5:1 or 3:1 for large text. Check control edges, focus rings and meaningful state fills against adjacent colours at 3:1. Test each resolved pair in every mode.
Why: A component override cannot fix every consumer of a failing pair.
Check: test

## Modes and variants

### BP-TOKEN-012: Override semantic pairs in a mode

A mode overrides semantic aliases. Require a surface and foreground together whenever either changes. Keep primitive definitions identical. Reject an incomplete pair or primitive override.
Why: Partial overrides can hide text after a mode switch.
Check: test

### BP-TOKEN-013: Choose a purpose without inspecting the theme or mode

A component reads its semantic set. Theme and mode matching belong to composition and semantic resolution respectively.
Why: A branch in the component prevents consistent restyling.
Check: review

### BP-TOKEN-014: Pass the selected set to the component tree

A theme’s model selects the mode. Supply the corresponding immutable semantic set to that theme’s rendered tree.
Why: Previewing two modes in one process cannot leak appearance between them.
Check: review

### BP-TOKEN-015: Declare each variant axis once

Declare a typed enum and its default in the component interface. Map its variants exhaustively to semantic handles.
Why: Adding a variant exposes every incomplete match at build time.
Check: review

### BP-TOKEN-016: Style the primitive’s reported state

Read focused, pressed, selected and invalid state from the part projection. Derive the component’s appearance without maintaining duplicate flags.
Why: Feedback follows the exact state assistive technology announces.
Check: review

### BP-TOKEN-017: Resolve style precedence in one place

Resolve each typed part style once from its semantic baseline, variant, current state and documented component knob. Define precedence where a property can be retuned.
Why: Conflicting writes to one renderer property otherwise depend on call order.
Check: review

## Where styles live

### BP-TOKEN-018: Colocate appearance with its owning component

Keep a component’s renderer style mapping beside the component. The theme’s token definitions are the shared source of values.
Why: Appearance and its state projection can be reviewed together.
Check: review

### BP-TOKEN-019: Style rich content only inside its container

Resolve each rich-text span through its owning theme’s semantic type roles. Scope that mapping to the rich-content component.
Why: unrelated navigation and player controls must keep their own type hierarchy.
Check: review

### BP-TOKEN-020: Style native controls through an explicit adapter

A shell-owned control uses the platform surface adapter. Expose only supported appearance and access options through that adapter.
Why: Native controls may ignore or reinterpret arbitrary renderer styles.
Check: review

### BP-TOKEN-021: Give overlays a fixed stacking order

The host layers background, content, transient subviews and modal subviews in declared order. Only the top interactive subview receives activation. The native picture stays below the controls.
Why: An arbitrary stacking number cannot guarantee input and visual order agree.
Check: review

## Typography and polish

### BP-TOKEN-022: Resolve fonts through semantic tokens

Select a semantic type role whose resolved face has coverage for the active script and a fallback.
Why: Typeface substitutions must preserve readability in every supported locale.
Check: review

### BP-TOKEN-023: Keep weights constant and numbers tabular

Keep font weight stable during focus, hover and selection. Use tabular figures for changing timers, counters and progress.
Why: changing glyph widths can move the focused target.
Check: review

### BP-TOKEN-024: Pair letter spacing with size

Set letter spacing per type size through one text component or token pair; larger text is tighter.
Why: one spacing for every size looks wrong at both ends.
Check: review

### BP-TOKEN-025: Use typographic characters

Write the ellipsis, curly quotes and apostrophes (… ’ “ ”), and balance heading line breaks.
Why: straight substitutes read as unfinished.
Check: review

### BP-TOKEN-026: Draw fine lines deliberately

Use shadows for borders that must blend with varying backgrounds, and a density-aware semantic divider role for dividers.
Why: hard borders and 1 px lines look heavy on dense screens.
Check: review

### BP-TOKEN-027: Keep scroll affordances and content legible

Edge masks can soften decorative artwork. Keep scrolling titles, focus indicators and scroll affordances unobscured.
Why: A faded current row can look disabled.
Check: review

### BP-TOKEN-028: Respect platform and TV safe areas

Keep critical text, controls and focus rings inside platform insets. In TV mode reserve at least 5% on each edge unless the platform already accounts for overscan. Background artwork may bleed.
Why: Display clipping can hide Back or the current focus.
Check: review

### BP-TOKEN-029: Keep decoration out of input

Decorative layers ignore pointer events and are not selectable; illustrations drawn in code have an image role and a label when meaningful.
Why: decoration must not steal clicks or confuse assistive technology.
Check: review

## Covers

- `apps/`, `packages/` (theme tokens, components and variant definitions)

## References

- [Design system references](https://github.com/nextlevelbuilder/ui-ux-pro-max-skill/tree/4229fa16b124c69762646bc0ad8eb5bb83dff072/.claude/skills/design-system/references)
- [UI UX Pro Max](https://uupm.cc/)
- [Android TV typography](https://developer.android.com/design/ui/tv/guides/styles/typography)
- [Android TV layouts](https://developer.android.com/design/ui/tv/guides/styles/layouts)
