---
description: Record the distribution and runtime activation decision.
tags: [adr]
status: accepted
---

# Bundle executable plugins and themes

On 2026-12-01 the owner approved compiled-in plugins and themes with versioned manifests and runtime enable/disable. The shipped set establishes the upper bound of executable capabilities. Disabling a plugin removes its contributions after validating active dependants. See [[specs/plugin-registry.spec]].

## Considered options

Downloaded native code conflicts with store distribution constraints. A WASM component can isolate a guest but still requires a supported runtime, a host interface, and store-specific review. Its presence alone establishes no right to distribute executable themes.

## Consequences

Shipping a new executable plugin requires an app update. Capability families evolve independently of release versions. Review the compared mechanisms in [[research/plugin-systems]].
