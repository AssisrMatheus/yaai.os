---
description: How a form validates with one shared schema, submits through the trusted side, maps errors back to fields and behaves for keyboard, touch and password managers.
tags: [best-practices, ui, forms]
---

# Forms

TEA owns the draft and routes submit results. Validation at the trusted boundary is in [[best-practices/data-boundaries.rules]]; labels and
announcements in [[best-practices/accessibility.rules]].

## Validation

### BP-FORM-001: Validate with one schema on both sides

One schema per form is used by the form and by the trusted side that handles it; validation rules live in the schema, not in control attributes.
Why: both sides make the same accept or reject decision, and control-level rules never reach the trusted side.
Check: review

### BP-FORM-002: Share the pure validation schema

Keep the form’s validation types in a renderer-free package that the service can depend on. A UI model holds input and displays its validation results.
Why: The service can validate requests without importing GPUI.
Check: review

### BP-FORM-003: Translate schema messages

Return typed error data. Map it to catalogue keys and typed ICU arguments at the presentation boundary.
Why: Services can report a failure in any interface language.
Check: review

### BP-FORM-004: Revalidate input at the trusted boundary

A service validates input independently of the form using the shared schema. Return field errors with stable paths where recovery needs a particular field.
Why: Other callers can bypass the UI.
Check: review

### BP-FORM-005: Keep validation in one schema

The schema owns validation constraints. Expose required and invalid state through semantic part metadata and the native accessibility bridge.
Why: Parallel validators give conflicting error messages.
Check: review

### BP-FORM-006: Validate on touch or submit

Validate a field when it is first left or on submit, not on every keystroke; always set default values.
Why: early errors interrupt typing, and defaults make dirty-checking and reset work.
Check: review

## Controls

### BP-FORM-007: Make submission reachable from a remote

Give every form a focusable submit action activatable with OK. Enter can submit single-line editing when the platform provides that convention. A multiline editor preserves ordinary line breaks.
Why: A TV remote has no keyboard shortcut.
Check: test

### BP-FORM-008: Receive platform editing changes as messages

Let the OS editor manage its input method, composing range and keyboard surface. Route committed edits and submit or cancel as typed messages. The form’s update owns its draft and focus.
Why: Writing independent state in the renderer can lose composed text.
Check: review

### BP-FORM-009: Keep controls independent of the form host

A control accepts typed value and error state and emits changes with a reason. Adapt it to the parent’s messages at composition.
Why: The same primitive serves inline settings and full forms.
Check: review

### BP-FORM-010: Describe the input purpose to the OS

Advertise the correct content type, keyboard, spellcheck and autofill hints to the OS editor when supported. Mark secret fields appropriately.
Why: Editor behaviour and password managers depend on field semantics.
Check: review

### BP-FORM-011: Keep paste and password managers working

Never block paste or strip what a password manager fills in.
Why: both are how people enter credentials safely.
Check: review

### BP-FORM-012: Make field values readable at viewing distance

Use the theme’s semantic field text style at the active text scale. For a TV baseline of 960 by 540 logical units, use at least a 16-unit body role for entered text.
Why: A readable phone field can be too small from a couch.
Check: review

### BP-FORM-013: Activate a field as one target

Its label and control share one focusable activation target. OK edits or toggles it and pressing its label has the same effect.
Why: The whole row signals the same action.
Check: review

### BP-FORM-014: Overlay input decorations

Icons and prefixes sit over the input with padding and focus the input when clicked; they are not separate siblings.
Why: the whole field behaves as one target.
Check: review

### BP-FORM-015: Choose initial focus without opening the editor

Focus the first meaningful control on entering a subview. Open a text editor or software keyboard only after edit intent from the user.
Why: Auto-opening the keyboard obscures the rest of a TV form.
Check: review

### BP-FORM-016: Prefill from context

Prefill fields with what is already known (the signed-in user, the item being edited).
Why: retyping known data is friction and a source of typos.
Check: review

## Submission and errors

### BP-FORM-017: Return stable codes and field paths

A failed service command returns a stable code and any affected field paths. Update maps the error to a localised field or form-level message.
Why: the form renders errors in place and in the user's language.
Check: review

### BP-FORM-018: Associate errors with fields

Expose each field’s invalid state and error description on the same semantic part. Announce a form-level error once; route focus to a correction or retry action.
Why: A remote user needs a route from a failure to its remedy.
Check: review

### BP-FORM-019: Say how to fix the input

Error text says how to correct the input, not only that it is wrong.
Why: a user who knows the fix completes the form.
Check: review

### BP-FORM-020: Keep values after a failure

A failed submission keeps everything the user entered.
Why: retyping after an error is how forms get abandoned.
Check: review

### BP-FORM-021: Prevent duplicate submission

Model pending submission explicitly and ignore duplicate activation. Keep Back or a cancel action usable and restore editing on failure.
Why: Repeated OK presses must not duplicate a write.
Check: test

### BP-FORM-022: Confirm or allow undoing destructive actions

A destructive action asks for confirmation in a dialog, or can be undone.
Why: irreversible mistakes are the costliest kind.
Check: review

### BP-FORM-023: Upload files outside the form request

Issue an upload command through the service and submit the returned reference. File bytes stay out of the form model and its messages.
Why: large payloads would block interaction and make replay expensive.
Check: review

### BP-FORM-024: Keep each form’s model and mapping together

Place the form model and its field-to-message mapping together. Share pure schema types with the service. Keep transport in a command behind the service boundary.
Why: A local form edit cannot introduce service or transport work in the view.
Check: review

### BP-FORM-025: Submit through a service command

Issue one cancellable command using the same service entry point as other callers for that resource. Expose its pending, confirmed, cancelled and failed outcomes in the model.
Why: All callers receive consistent validation and recovery.
Check: review

## Covers

- `apps/`, `packages/` (forms, schemas and submit handlers)

## References

- [Impeccable](https://impeccable.style/)
- [Android TV focus](https://developer.android.com/design/ui/tv/guides/styles/focus-system)
