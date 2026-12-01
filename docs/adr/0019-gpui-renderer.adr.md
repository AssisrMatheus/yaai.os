---
description: Compare GPUI and Iced for the home OS renderer.
tags: [adr]
status: proposed
---

# Pin the measured Linux GPUI snapshot

Proposed on 2026-12-01. Use paired gpui-pre and gpui-pre-platform 0.3.14 on Linux, keeping TEA independent of the renderer. Source stability and dependencies are documented in [[research/gpui]]. The owner authorised exact GPUI dependency exceptions.

## Considered options

| Question       | GPUI                                                                                                                                                                                                                                                                                                                             | Iced                                                                                                                                                                                                                                                           |
| -------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Update cost    | Caching isolates unrelated updates. On a Ryzen 7 7800X3D and RTX 3070 the locked regional fixture repeated 529 live elements at p95 14.639 ms for focus and 14.642 ms for scroll, with zero missed refreshes. At 6,161 elements scroll missed seven refreshes in a compositor-valid run. See [[research/rendering-performance]]. | TEA-native. The published desktop comparison measured 0.06 ms per 1,000 elements for Iced against 3.57 ms for GPUI. In a matched 3,528-element dashboard locally, input-to-present p95 was 18.052 ms for Iced and 31.912 ms for GPUI (32 inputs per renderer). |
| Android TV     | No upstream backend. Community APK exited during Vulkan startup on the TV emulator.                                                                                                                                                                                                                                              | Mobile windowing support does not establish six-button TV operation. No local TV run.                                                                                                                                                                          |
| Native surface | Unpatched interactive X11 overlay over LibVLC demonstrated. Wayland video verification outstanding.                                                                                                                                                                                                                              | Native surface composition and input require a separate experiment.                                                                                                                                                                                            |
| Licence        | Principal crates Apache-2.0, with additional transitive licences and version conflicts.                                                                                                                                                                                                                                          | Iced is MIT. Its complete target dependency closure would need a separate audit.                                                                                                                                                                               |

## Consequences

In the actual 10,000-title slice, a responsive 4K window with 37 live elements measured 14.613 ms focus and 14.618 ms scroll p95 over 24 inputs per phase with zero missed eligible refreshes. In-viewport focus left the collection untouched. See [[research/sample-library-performance]] and [[architecture/performance]].

Pin each Linux crate exactly and repeat the gate and measurements on upgrade. The TV startup failure establishes no element budget. Revisit the renderer if virtualisation and cached regions cannot meet a measured target-device budget.
