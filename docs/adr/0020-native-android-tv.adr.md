---
description: Propose a scoped native TV UI after the emulator startup failure.
tags: [adr]
status: proposed
---

# Render Android TV with a native adapter over Rust TEA

Proposed at the owner's request on 2026-12-01. Rust owns the registry, TEA models, behaviours, catalogue and command runner. A Kotlin renderer would translate named parts and semantic presentation data into native controls and accessibility nodes. It forwards four directions, OK, Back and accessibility actions into the Rust bus. Rust update owns focus, selection and navigation. Android hosts the Media3 SurfaceView under the controls. This needs a specific rendering exception to INV-STRUCTURE-002.

## Considered options

A GPUI platform crate would preserve one renderer but must implement lifecycle, input, Vulkan, accessibility and composition. A matching-ABI emulator build or physical TV could retest the community implementation. SDL can supply windows and input but cannot by itself supply a GPUI backend.

## Consequences

Replay the same message sequences against both adapters and verify semantic roles, names, focus and cancellation. Keep native handles and frame resources outside model state. Measure sustained scroll on the slow TV and repeat the overlay hardware plan. Keep the platform-language amendment pending until the owner accepts this proposal.
