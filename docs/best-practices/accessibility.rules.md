---
description: The accessibility rules every screen and control meets, for keyboard, pointer, touch and remote users and assistive technology.
tags: [best-practices, ui, accessibility]
---

# Accessibility

The target is WCAG 2.2 AA. A review flags what the change touches; a full audit of every screen is separate work.

## Semantics and names

### BP-A11Y-001: Target WCAG 2.2 AA

Engineer every screen to WCAG 2.2 AA, and honour reduced motion even though it is AAA.
Why: one target covers legal baselines and the people who use a media centre from a distance.
Check: review

### BP-A11Y-002: Use the primitive’s native role and action

Expose a button or destination role through the renderer’s platform semantics bridge. Register activation through the primitive binding. Web tooling uses native interactive elements.
Why: Assistive clients need the same activation path as the remote.
Check: lint

### BP-A11Y-003: Verify composite controls against their interaction pattern

Test each primitive’s roles, states, possible actions and keyboard or remote transitions headlessly. Verify the platform accessibility tree separately with the actual adapter.
Why: A correct model does not prove a working screen reader bridge.
Check: test

### BP-A11Y-004: Resolve names from visible labels

Supply the accessible name through the component’s translated label. Include the visible label in the spoken name. Enforce names for each interactive part whenever the adapter exposes semantics.
Why: Speech input users name what they can see.
Check: lint

### BP-A11Y-005: Give an icon-only control exactly one name

An icon-only control is named either by the icon's label or by the control's own label with the icon hidden, never both and never neither.
Why: zero names make it silent; two make it read twice.
Check: review

### BP-A11Y-006: Classify images by purpose

Keep source-provided descriptions in their original language, localise descriptions for shipped content, and explicitly exclude purely decorative images from the semantic tree.
Why: Generic text adds noise without describing the content.
Check: lint

### BP-A11Y-007: Write link text that stands alone

Link names make sense out of context; never "click here" or a bare URL.
Why: screen-reader users list links on their own.
Check: review

### BP-A11Y-008: Keep one main heading and ordered levels

Each screen has one level-one heading and no skipped levels; composed sections take their heading level from data or position.
Why: headings are how assistive technology navigates a screen.
Check: review

### BP-A11Y-009: Expose navigable regions

Expose the primary content region and a reachable path past repeated navigation. In the TV layout, a single directional move or an explicit skip action reaches content.
Why: Long shelves of navigation can otherwise trap users.
Check: test

### BP-A11Y-010: Set the language for speech

Supply the interface locale on the native semantic root and content language on a text run when known and supported by the OS.
Why: The speech engine can choose the correct pronunciation.
Check: review

### BP-A11Y-011: Title embedded surfaces

A focusable embedded surface has a translated title. Web tooling titles an embedded frame. A native renderer exposes the surface title to the OS accessibility bridge.
Why: A user entering the player needs to identify the surface.
Check: lint

### BP-A11Y-012: Keep ids unique

No two elements share an id that labels, descriptions or relations point to.
Why: duplicate ids break the label and description references.
Check: review

## Focus and keyboard

### BP-A11Y-013: Show focus against its surroundings

Show one persistent focus indicator for remote or keyboard navigation. Use an outline at least two logical units thick and at least 3:1 against adjacent surfaces. Test over the brightest and darkest artwork, in each mode.
Why: An ambiguous or invisible ring strands the user on a TV.
Check: review

### BP-A11Y-014: Keep focus clear of sticky elements

Sticky headers and banners never cover the focused element (scroll padding equal to their height).
Why: a hidden focused element is a lost position.
Check: review

### BP-A11Y-015: Exclude hidden parts from focus and semantics

Remove hidden controls from directional traversal, sequential focus and the accessibility tree. A covered modal background cannot receive activation.
Why: A remote user cannot recover focus on an invisible action.
Check: lint

### BP-A11Y-016: Derive focus order from visible structure

Declare stable reading and traversal order for each group. Physical directional input moves across its visible neighbours. Native sequential order follows reading order.
Why: Separately numbered focus lists drift from the surface they describe.
Check: lint

### BP-A11Y-017: Manage focus in modal subviews

Expose the name of the subview, move focus inside on open, constrain navigation to its contents, and restore the trigger on Back or Escape.
Why: Remote focus must not escape behind an overlay.
Check: test

### BP-A11Y-018: Complete every flow with six remote inputs

Every operation can be reached with Up, Down, Left, Right, OK and Back. Exercise a route from entry to each action and back, including retry, text entry, cancellation and dismissal. Moving focus reveals the entire target.
Why: A TV remote lacks a pointer, Tab, modifier or dedicated menu key.
Check: test

### BP-A11Y-019: Normalize supported input modalities

Accept the screen template’s four modalities: remote, keyboard, gamepad, and touch/pointer. Map gamepad D-pad, confirm and cancel to the same logical actions as the remote. Preserve touch versus pointer in event details. Hover and gestures are optional accelerators.
Why: Changing input devices must preserve the user’s task.
Check: review

### BP-A11Y-020: Offer keyboard equivalents for gestures

Drag and swipe interactions have a keyboard alternative and can be cancelled; a pointer leaving the control never commits an action.
Why: gestures exclude people who cannot perform them.
Check: review

### BP-A11Y-021: Show platform-correct shortcuts

Show keyboard shortcuts beside the actions that implement them, with the platform's modifier names.
Why: shortcuts are discoverable only when shown.
Check: review

## Perception

### BP-A11Y-022: Size focus and touch targets for distance

In TV and touch layouts provide primary interactive bounds of at least 44 by 44 logical units. Keep adjacent rings distinguishable. At other distances ensure at least 24 by 24 or equivalent spacing. Evaluate TV bounds at the platform design density.
Why: A tiny focus target is difficult to locate from a couch.
Check: review

### BP-A11Y-023: Meet contrast ratios

Text has 4.5:1 contrast (3:1 at 24 px or 18.66 px bold); component boundaries, focus indicators and meaningful graphics have 3:1.
Why: low contrast is unreadable for many and in bright rooms.
Check: review

### BP-A11Y-024: Pair colour with text or shape

Errors and states are shown by text, icon or shape as well as colour.
Why: colour alone is invisible to colour-blind users.
Check: review

### BP-A11Y-025: Support system text scaling

Reflow content at large system text scales and preserve the currently focused item. Keep text out of images.
Why: People need larger type without losing access to actions.
Check: review

### BP-A11Y-026: Expose text captions and control moving content

Offer available text captions and an Off action on the native player. Never burn captions into video or expose bitmap tracks. Provide a pause for sustained motion.
Why: People need control over speech access and distracting movement.
Check: review

### BP-A11Y-027: Pause timed actions while hidden

A time-limited action freezes while its screen is hidden.
Why: users who switch away must not lose their turn.
Check: review

### BP-A11Y-028: Show and announce feedback

Show command progress, failure and cancellation on screen. Send significant status changes to the native accessibility bridge once. Do not announce per-frame progress.
Why: Both sighted and screen reader users need timely confirmation.
Check: review

### BP-A11Y-029: Make tooltips accessible

Tooltips open on focus as well as hover, can be dismissed, open after a delay that is skipped for the next tooltip in a group, and nested menus allow diagonal movement without closing.
Why: tooltips must work for keyboard users without getting in a pointer user's way.
Check: review

### BP-A11Y-030: Configure touch handling deliberately

Custom gesture surfaces disable the platform's touch actions they replace, controls disable double-tap zoom, and scrolling and pinch zoom stay available on axes the gesture does not use.
Why: native gestures fight custom ones, and blocking zoom excludes low-vision users.
Check: review

### BP-A11Y-031: Raise low-vision problems as high priority

Contrast, focus visibility, control names, target size, heading structure and error text that does not say how to fix are raised as high priority in any review that touches them, even when the change did not cause them.
Why: these hurt older and low-vision users most, who are a large part of a home media centre's audience.
Check: review

## Covers

- `apps/`, `packages/` (screens, components and their tests)

## References

- [Emil Kowalski’s design engineering skills](https://github.com/emilkowalski/skills/tree/cdc447ac47ade70daa931b5134a56f9ba0b26e95/skills)
- [Impeccable](https://impeccable.style/)
- [WCAG 2.2](https://www.w3.org/TR/WCAG22/)
- [Android TV focus](https://developer.android.com/design/ui/tv/guides/styles/focus-system)
