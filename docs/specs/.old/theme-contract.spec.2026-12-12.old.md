---
description: How a theme discovers contributions, hosts a pure screen and maps its logical parts into its own design system.
tags: [specs, theme, ui, old]
superseded_by: '[[specs/theme-contract.spec]]'
commit: pending
---

# Theme contract

A theme owns its navigation model, components, tokens and modes. A plugin contributes a renderer-free screen contract. The shared screen page defines the task, input and states, while a theme documents where it can be reached in its own flow. The example is [[screens/sample-library.screen]].

## Rules

- Each bundled theme supplies the release manifest in [[specs/plugin-registry.spec]]. Resolve the initial program from enabled themes before opening a window. Build the theme switcher's focus and activation order from the enabled alternatives. With a single enabled theme, only its available category and mode can appear on the menu.

- Read registered contributions by their namespaced IDs and capability families. A theme may omit a contribution. Its route is reachable only when its category, supported screen and required parts are available. If a requested part is unavailable, omit the route and restore a valid focus target; never instantiate a partial screen with an unreachable action.
- The hosted screen supplies plain data, logical parts and typed intent/result messages. It can identify a choice, an action, a setting or a status. It cannot name a component, theme, token or visual value. The host supplies a localised accessible name, an accessible part renderer and its own component for every supported part.
- A theme owns its host route and stable screen address. A screen receives remote actions, environment changes and results by that address while it remains live. Back is a request to the host, which decides where to return and restores the entry target. Closing a screen instance cancels its owned work. Hiding a live instance preserves its pending results.
- Hearth can enter the registered collection directly. Orbit first selects its category and enters with OK. Both forward the same screen messages and can present entirely different parts. Neither imports the other. Each theme’s update owns its transitions to and from the contribution.
- Map remote, keyboard, gamepad, touch, pointer and accessibility activation into the same logical operations. Focus a visible region independently of selection. The collection exposes a bounded range. A focus change inside the viewport updates only the previous and current item projections.
- Propagate locale intents from the screen as environment messages to the whole UI. The sample supports en, fr-CA and pt-BR. A pending task, failed action and locale switch are reachable without an additional remote key.

## Covers

- `packages/sample-library/`
- `packages/library-control/`
- `packages/hearth-components/src/lib.rs`
- `packages/orbit-components/src/lib.rs`
