---
description: Which measurements qualify a cached region, a virtual viewport or a custom element.
tags: [architecture]
---

# Budget focus, scroll and rendering separately

Count live rendered elements per region and track p95 input-to-presentation separately for focus and scroll. A move inside the viewport has a hard structural budget of zero collection renders. Crossing its edge may render a new visible range. Bound overscan, avoid one-step mounts and give each animated part its own small view.

The Linux regional fixture uses a 60 Hz compositor on a Ryzen 7 7800X3D and GeForce RTX 3070. Use its measured live-element and missed-refresh results in [[research/rendering-performance]]. The isolated focus reducer has a zero-allocation budget measured for 1,000 moves; GPUI's frame arena is a separate rendering cost. A logical item count is never a live-element budget.

For the product slice, capture actual display timestamps, viewport size, device, refresh period and release revision. Target p95 within two refresh periods and less than one missed refresh per hundred during a sustained scroll. These are acceptance targets until measured on the target. Compare matching configurations using [[tooling/ui-bench.tool]]. A custom element requires a benchmark showing the generic virtualised path misses its budget and an equivalent accessibility path. No Android TV limit is established by an emulator startup failure.
