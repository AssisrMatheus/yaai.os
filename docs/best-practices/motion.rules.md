---
description: When to animate, which easing and duration to use, which properties may move, and how motion respects reduced-motion settings and performance.
tags: [best-practices, ui, motion]
---

# Motion

GPUI samples motion inside the affected renderer view. Screen transitions are in [[best-practices/navigation.rules]].

### BP-MOTION-001: Give motion a job

Keep frequent remote focus moves, key repeats and keyboard actions immediate. Animate a transition only if it clarifies origin, destination or the result of an action. Interaction stays available throughout.
Why: Delaying repeated input compounds across a long row.
Check: review

### BP-MOTION-002: Take easing and duration from tokens

Easing curves and durations are named tokens, never literal values in components.
Why: one place tunes the feel of the whole product.
Check: lint

### BP-MOTION-003: Pick the curve by the kind of motion

Ease-out for anything entering, exiting or responding to an action; ease-in-out for an element moving on screen; plain ease for occasional pointer feedback and colour; linear only for constant motion or time displays; never ease-in.
Why: ease-in delays the visible response.
Check: review

### BP-MOTION-004: Keep motion short

Theme interface durations must be strictly below 300 ms. Use zero duration for repeated directional navigation and reduced motion. Exit no slower than entry.
Why: Quick dismissal makes the next action available promptly.
Check: test

### BP-MOTION-005: Coordinate parts of one transition

A panel and backdrop respond together. Avoid staggering their children. Delay a part only when the sequence communicates a real dependency.
Why: An unnecessary sequence leaves the user waiting on content that is already available.
Check: review

### BP-MOTION-006: Keep layout stable during motion

Prefer opacity and a part-local transform. Measure the renderer’s actual invalidation and frame cost on the slowest supported device. Keep animated elements in independent cached views.
Why: A transform can still cause a renderer to rebuild a large view.
Check: review

### BP-MOTION-007: Name each animated property

Represent the permitted animated properties explicitly. A wildcard animation or blanket transition is forbidden.
Why: Theme and locale updates may otherwise animate unrelated fields.
Check: lint

### BP-MOTION-008: Scale from the trigger, never from zero

A popover or menu scales from its trigger's position; a modal stays centred; an element appears from a slightly reduced scale, never from zero.
Why: motion that starts where the action happened reads as cause and effect.
Check: review

### BP-MOTION-009: Acknowledge activation immediately

Render a visible pressed or confirmed state on OK, pointer press and keyboard activation. Use static fill or outline feedback for rapid or reduced-motion input.
Why: A person sees that the input arrived before a command completes.
Check: review

### BP-MOTION-010: Give every animation a reduced-motion path

Each animation has its own reduced-motion branch that turns it off, opacity and colour included; a global switch is a backstop, not a substitute.
Why: motion makes some people ill.
Check: review

### BP-MOTION-011: Offer play instead of autoplay under reduced motion

Autoplaying video is muted and inline with a visible pause control, and under reduced motion shows a play control instead.
Why: unexpected motion and sound are hostile.
Check: review

### BP-MOTION-012: Keep gestures interruptible

Map the active drag directly to its pointer and make release interruptible from the current position. Route cancellation and the equivalent six-button remote action through the same behaviour.
Why: The same action must remain recoverable with either modality.
Check: review

### BP-MOTION-013: Keep presentation sampling local

Sample an animation from its descriptor, model endpoints and supplied time in its own small renderer view. Keep per-frame presentation resources in the adapter. Never send a global frame message.
Why: A moving indicator must not re-render its list.
Check: review

### BP-MOTION-014: Interpolate between known states only

Animation moves between known start and end states and never extrapolates or overshoots into a state the data does not hold.
Why: a guessed value shows something untrue.
Check: review

### BP-MOTION-015: Use the smallest renderer transition

Let the GPUI adapter sample a time-bounded part-local transition. A compound sequence needs an explicit data description and an interrupt path.
Why: Motion remains reproducible and its rendering cost can be measured.
Check: review

### BP-MOTION-016: Derive enter and exit from lifecycle state

Render a primitive’s typed entering or leaving phase. Dispatch a completion message with the transition identity and ignore a stale completion.
Why: An interrupted exit cannot dismiss a newly opened subview.
Check: review

### BP-MOTION-017: Apply mode and theme changes without transitions

Swap the resolved appearance once on mode or theme change. Do not animate intermediate colour pairs.
Why: Intermediates can violate contrast even if both endpoints pass.
Check: review

### BP-MOTION-018: Tie motion to the user's movement

No scroll-triggered fades, scroll hijacking, parallax that does not map one-to-one to scrolling, or auto-advancing carousels.
Why: motion disconnected from input feels out of control.
Check: review

### BP-MOTION-019: Play an intro once per session

If a theme has an intro, play it at most once per session, skip it under reduced motion, and allow interaction immediately.
Why: repeated intros block repeat users.
Check: review

### BP-MOTION-020: Limit damage to the animated region

Profile blur and effects using release builds. Remove a decorative effect when its region exceeds its frame budget on the slowest supported device.
Why: Large sampled surfaces can dominate frame time.
Check: review

## Covers

- `apps/`, `packages/` (transitions, animations and gesture handling)

## References

- [Emil Kowalski’s design engineering skills](https://github.com/emilkowalski/skills/tree/cdc447ac47ade70daa931b5134a56f9ba0b26e95/skills)
- [Frontend Design](https://agenticskills.io/skills/frontend-design)
- [Impeccable](https://impeccable.style/)
