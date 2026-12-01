---
description: How themes route intents, restore focus and keep navigation responsive.
tags: [best-practices, ui, navigation]
---

# Navigation

A theme routes screen intents using its TEA navigation model.

### BP-NAV-001: Give destinations and Back stable meanings

Destinations emit navigation intents, actions emit control intents. The theme owns history. Back dismisses the top subview, then pops a destination and restores its focus, then delegates root Back to the platform.
Why: Remote users depend on a predictable route home.
Check: test

### BP-NAV-002: Route destination intents through the theme

A contributed screen emits a destination intent. The active theme validates the contribution and updates its navigation model. Derive current-destination semantics from that model.
Why: Themes can choose different paths to the same contribution.
Check: review

### BP-NAV-003: Prefetch on deliberate intent

Issue a cancellable, paced command on sustained focus or equivalent pointer or touch intent. Repeated focus traversal coalesces work. Avoid a fetch for every mounted poster.
Why: A user crossing a virtualised grid should not request every destination.
Check: review

### BP-NAV-004: Acknowledge every navigation intent

Immediately show focus, pressed feedback or the destination. For slow commands show pending state and offer cancellation through a reachable action.
Why: Remote users can distinguish an accepted press from a missed one.
Check: review

### BP-NAV-005: Track pending navigation in the theme model

The theme assigns each pending navigation an identity. Its completion or cancellation returns as a message even if its originating control has gone away.
Why: Closing a menu cannot erase a live task.
Check: review

### BP-NAV-006: Use one loading projection per destination

Render the destination’s loading variant wherever its pending state is shown. Test the transition from pending to ready, failed and cancelled.
Why: One projection keeps feedback stable across transitions.
Check: test

### BP-NAV-007: Clear pending feedback on commit

In one update, accept the current result and replace its pending state with the destination’s ready model.
Why: Stale progress should not obscure ready controls.
Check: review

### BP-NAV-008: Resolve unknown destinations before activation

Resolve a contribution identity against the registry before entering its route. Missing or hidden contributions keep the previous usable focus and issue localised feedback.
Why: A plugin may be unavailable in the active theme.
Check: test

### BP-NAV-009: Keep screen state local

The theme model owns routing. Each screen owns its region models. A route change invalidates the affected regions and outgoing or incoming host views.
Why: The entire shell need not repaint when a child route changes.
Check: review

### BP-NAV-010: Confine navigation motion to the destination

Animate only the region that changes. Leave refreshes, focus moves and repeated settings adjustments immediate.
Why: Animating the persistent shell disrupts orientation.
Check: review

### BP-NAV-011: Respect reduced motion in transitions

Disable screen transitions under reduced motion, and swap without animating where the platform lacks support.
Why: transitions are decoration, never required.
Check: review

### BP-NAV-012: Restore focus deliberately

Initial entry targets the first meaningful action. Back restores stable item identity, row position and scroll anchor, or its nearest available neighbour after removal. Modal focus stays in the top subview.
Why: The next remote press must operate on a visible, predictable target.
Check: test

### BP-NAV-013: Accept results only for their owning navigation

Deliver every result to its screen owner. Update the visible route only when its navigation identity still matches the pending one.
Why: A late result for a background screen cannot replace a newer destination.
Check: test

### BP-NAV-014: Measure production navigation

Exercise cold and warm entry, repeat traversal, Back and missing destinations in a release build with the six remote inputs.
Why: Debug rendering and desktop pointer shortcuts hide couch-navigation failures.
Check: test

## Covers

- `apps/`, `packages/` (link components, routing and transitions)

## References

- [Emil Kowalski’s design engineering skills](https://github.com/emilkowalski/skills/tree/cdc447ac47ade70daa931b5134a56f9ba0b26e95/skills)
- [Impeccable](https://impeccable.style/)
- [Android TV focus](https://developer.android.com/design/ui/tv/guides/styles/focus-system)
