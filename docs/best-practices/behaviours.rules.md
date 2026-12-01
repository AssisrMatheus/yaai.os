---
description: How to name, port, test and adapt a renderer-free behaviour or primitive.
tags: [best-practices, behaviours, ui]
---

# Behaviours and primitives

Apply these rules before composing a theme component. See [[research/ui-sdk]], [[invariants/ui.invariants]] and [[specs/ui-kernel.spec]].

### BP-BEH-001: Keep the shared interaction core renderer-free

Restrict the dependencies of kernel, behaviour and primitive packages to the allowed pure layers. Exclude GPUI, platform input and accessibility bridges, theme components, token values and message catalogues.
Why: every theme and renderer must be able to reuse the same interaction.
Check: lint

### BP-BEH-002: Check the upstream behaviour before designing a new one

Read the upstream foundation and its consuming primitive at the recorded licence, revision and date. Test the proposed name against neighbouring concepts without its description. Keep the upstream function, options, reason and part names in Rust casing where the interaction is the same. Document deliberate subset boundaries.
Why: a second implementation of roving focus with a new name makes upstream updates hard to discover.
Check: review

### BP-BEH-003: Propose changes with reasons

The owning model supplies the controlled value or initial default. A behaviour returns a typed change and reason as a message. Only the owner’s update commits it. Test both acceptance and refusal, including the resulting reported parts.
Why: focus, assistive activation and selection must still agree after a refused change.
Check: test

### BP-BEH-004: Test each behaviour through a small client

Write the spec before its code, then exercise the behaviour through a minimal test primitive and include a runnable example. Break the tested guarantee locally, observe the particular failing assertion and restore the implementation. Repeat the check when changing the guarantee.
Why: an end-to-end screen test can pass while two interacting behaviours mask each other’s failures.
Check: test

### BP-BEH-005: Expose named semantic parts through the adapter

A primitive defines state, API and named slots as plain data. The renderer adapter binds those parts to render and accessibility surfaces. A component supplies its own localised text and accessible names. Test that requesting a part changes no model state.
Why: accessibility, input and appearance must refer to the same control identity.
Check: test

### BP-BEH-006: Pass reading direction and modality into directional behaviours

Receive physical direction and reading direction explicitly. Reverse inline ordering once in right-to-left layouts; vertical order stays the same. Forward a direction the primitive cannot handle to its parent.
Why: double reversal and swallowed edge presses can strand a remote user.
Check: test

## Covers

- `packages/` (UI kernel, behaviours, control primitives and renderer adapters)

## References

- [UI SDK core](https://ui-sdk.dev/docs)
- [UI SDK foundation at the reviewed revision](https://github.com/vercel-labs/ui/tree/941398eca5e21ec443cfa6083d3e0c106e4ebc1b/packages/core/src/foundation)
- [UI SDK authoring skills](https://github.com/vercel-labs/ui/tree/941398eca5e21ec443cfa6083d3e0c106e4ebc1b/.agents/skills)
