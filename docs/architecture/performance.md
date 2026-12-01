---
description: Which measurements qualify a cached region, a virtual viewport or a custom element.
tags: [architecture]
---

# Budget focus, scroll and rendering separately

Count live rendered elements per region and track p95 input-to-presentation separately for focus and scroll. A move inside the viewport has a hard structural budget of zero collection renders. Crossing its edge may render a new visible range. Bound overscan, avoid one-step mounts and give each animated part its own small view.

The Linux regional fixture uses a 60 Hz compositor on a Ryzen 7 7800X3D and GeForce RTX 3070. The repeatable synthetic collection budget is 529 live elements at 60 Hz. At that size, focus and scroll p95 were 14.639 and 14.642 ms with no missed refreshes. At 6,161 elements scroll reached 31.260 ms and missed seven refreshes in a valid run. Use the full trace in [[research/rendering-performance]]. The isolated focus reducer has a zero-allocation budget measured for 1,000 moves; GPUI's frame arena is a separate rendering cost. A logical item count is never a live-element budget.

For the 10,000-title product slice, the measured Linux ceiling is 37 live elements in the sample-library window. At 1920 × 1080 and 3840 × 2160, the responsive theme showed 12 rows. At 1080p the p95 input-to-presentation was 14.609 ms for focus and 14.614 ms for scroll. At 4K it was 14.613 and 14.618 ms. Each phase had 24 inputs and zero missed eligible refreshes. All 24 in-viewport moves rendered only the indicator. Each scroll at the viewport edge rendered the collection once. This ceiling applies to the measured app, workstation and compositor configuration.

Gate a comparable run at one 60 Hz period (16,666,667 ns), zero eligible misses over each 24-input phase and at most 37 live elements. Keep invalid compositor sessions as diagnostic evidence. The capture method and independent size sweeps are in [[research/sample-library-performance]] and [[tooling/ui-bench.tool]]. A custom element requires a benchmark showing the generic virtualised path misses its budget and an equivalent accessibility path. Measure Android TV on its slowest supported device before setting a separate limit.
