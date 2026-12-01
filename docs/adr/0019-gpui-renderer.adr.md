---
description: Compare GPUI and Iced for the home OS renderer.
tags: [adr]
status: proposed
---

# Pin the measured Linux GPUI snapshot

Proposed on 2026-12-01. Use paired gpui-pre and gpui-pre-platform 0.3.14 on Linux, keeping TEA independent of the renderer. Source stability and dependencies are documented in [[research/gpui]]. The owner authorised exact GPUI dependency exceptions.

## Considered options

| Question       | GPUI                                                                                                                                                                                    | Iced                                                                                                                                                 |
| -------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------- |
| Update cost    | Caching isolates unrelated updates. On a Ryzen 7 7800X3D and RTX 3070 the regional probe reported mean run p95 input-to-commit of 0.85 ms for focus and 1.56 ms for scroll at width 32. | TEA-native. The published desktop comparison measured 0.06 ms per 1,000 elements for Iced against 3.57 ms for GPUI. A local Iced run is outstanding. |
| Android TV     | No upstream backend. Community APK exited during Vulkan startup on the TV emulator.                                                                                                     | Mobile windowing support does not establish six-button TV operation. No local TV run.                                                                |
| Native surface | Unpatched interactive X11 overlay over LibVLC demonstrated. Wayland video verification outstanding.                                                                                     | Native surface composition and input require a separate experiment.                                                                                  |
| Licence        | Principal crates Apache-2.0, with additional transitive licences and version conflicts.                                                                                                 | Iced is MIT. Its complete target dependency closure would need a separate audit.                                                                     |

## Consequences

Pin each Linux crate exactly and repeat the gate and measurements on upgrade. The TV startup failure establishes no element budget. Revisit the renderer if virtualisation and cached regions cannot meet a measured target-device budget.
