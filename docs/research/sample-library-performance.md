---
description: How the Linux product capture measures focus and scrolling in the sample library and sets a workstation budget.
tags: [research, performance, linux]
---

# Sample library presentation timing

Method checked 2026-12-01. Use the normal release executable with the Hearth theme and its English catalogue. The nested compositor owns the virtual display and injects D-pad keys. Capturing a real product window includes text, theme components, focus feedback, virtualisation and GPU composition. See [[tooling/ui-bench.tool]] for the capture command and [[research/rendering-performance]] for the separate renderer fixture.

## Measurement

Use a fresh session for each output size. Let it settle, capture the initial pixels, press Down and capture the focused item, then return to the first row. Alternate Down and Up inside the viewport. Next move to the last visible row and send only Down inputs. The unattended session never maps a window onto the user's desktop.

For each key, join the compositor input dispatch, pixel detector's changed surface commit, and the presentation of that commit. A timeout invalidates the measurement. Report nearest-rank p95 across the per-input latencies. Record both raw refresh crossings and missed eligible refreshes. The latter counts crossed refreshes whose compositor latch deadlines were at or after dispatch. The session fixes the latch one millisecond before refresh. A long idle gap between two actions consumes no budget. Renderer counters record root, collection and focus renders per phase. The source trace and PNGs are generated evidence under the requested output directory.

The result is a simulated 60 Hz presentation timestamp for the tested Linux renderer and graphics driver. TV input-device transport, display processing and Android TV frame budgets require separate device measurements.

## Workstation and cache isolation

On 2026-12-01 the release Linux sample library contained 10,000 placeholders. The test host ran Linux 7.3.6-3-cachyos, an AMD Ryzen 7 7800X3D with the powersave governor, and an NVIDIA GeForce RTX 3070 with driver 620.73.04. Fakeland used GLES with explicit synchronisation. The compositor ran with no desktop viewer.

The first 800 × 480 smoke test observed four root renders, four collection renders and four focus renders for four in-viewport moves. Giving the collection and indicator separate cached sibling views yielded zero root renders, zero collection renders and four focus renders for the same inputs. The four scrolling keys rendered the collection four times. **Inference:** splitting independent regions avoids rebuilding the list for focus feedback. This is a structural measurement. The elapsed-time comparison below also includes display scheduling.

## Initial geometry sweep

Release executable SHA-256 `103fd7fe179f9f2e9e25e88029369ef786e1af2f6501e85a7d79fdae6424dc14` used uniform row heights. Each geometry received 24 in-viewport focus moves and 24 scrolls with the seeded pixel probe. Pairs are focus / scroll. A phase with a late compositor wake is excluded from budget setting even when it reported a p95. The stricter workstation experiment gates on 16.667 ms p95 and zero eligible misses per 24 actions. The product targets are in [[architecture/performance]].

| Output      | Rows | Live elements | p95 (ms)        | Missed eligible refreshes | Raw crossings | Valid phases |
| ----------- | ---: | ------------: | --------------- | ------------------------- | ------------- | ------------ |
| 800 × 480   |    7 |            27 | 16.470 / 16.455 | 0 / 0                     | 1 / 1         | yes / yes    |
| 1280 × 720  |   12 |            37 | 16.438 / 16.874 | 0 / 1                     | 1 / 2         | yes / no     |
| 1920 × 1080 |   20 |            53 | 16.425 / 20.180 | 0 / 4                     | 1 / 5         | no / no      |
| 3840 × 2160 |   42 |            97 | 19.042 / 20.161 | 2 / 4                     | 3 / 5         | no / no      |
| 1920 × 720  |   12 |            37 | 16.500 / 16.454 | 1 / 0                     | 1 / 1         | no / no      |
| 800 × 1080  |   20 |            53 | 16.456 / 16.425 | 0 / 0                     | 1 / 1         | yes / yes    |

Across all six geometries the 24 focus moves rendered the indicator 24 times and the collection and root zero times. Each scrolling phase rendered the collection 24 times. Only visible rows were mounted. At 800 × 1080, 53 live elements passed both phases. The same number of elements at 1920 × 1080 produced a different result under greater workstation load. **Inference:** a target's output resolution and workload belong alongside its live-element limit. An element count alone cannot predict input-to-presentation latency.

## Responsive sample library

The responsive release (executable SHA-256 `113d2e9acc247407f7f916a04ef180ba902115bb69ea90953f115b238b9d011d`) increased row and type sizes with viewing distance and reserved a five-percent safe area. Its 800 × 480 projection emitted seven rows and 27 live elements; 1280 × 720, 1920 × 1080 and 3840 × 2160 each emitted twelve rows and 37 live elements. Fixing dispatch two milliseconds after vblank matches the regional fixture's scheduling opportunity. This measures how often each action finishes by the next presentation at a known input phase. The earlier seeded sweep sampled other arrival times.

The following runs passed the compositor validity checks and the product regression gate. Each action has 24 input-to-present samples. Counts include GPUI elements emitted by the instrumented product regions; the renderer may allocate additional internal data. The 720p recheck used the subsequent release executable SHA-256 `424bf6ba330966ccf00404c6a3da119a4b25f7837708eb1bd792b5e1a848c93b`. Each of the 96 in-viewport moves across these four runs rendered only the focus indicator. Each of the 96 scroll keys rendered the collection once.

| Output      | Rows | Live elements | Focus p95 (ms) | Scroll p95 (ms) | Missed eligible refreshes, focus / scroll | Raw crossings, focus / scroll |
| ----------- | ---: | ------------: | -------------: | --------------: | ----------------------------------------- | ----------------------------- |
| 800 × 480   |    7 |            27 |         14.632 |          14.639 | 0 / 0                                     | 0 / 0                         |
| 1280 × 720  |   12 |            37 |         14.620 |          14.642 | 0 / 0                                     | 0 / 0                         |
| 1920 × 1080 |   12 |            37 |         14.609 |          14.614 | 0 / 0                                     | 0 / 0                         |
| 3840 × 2160 |   12 |            37 |         14.613 |          14.618 | 0 / 0                                     | 0 / 0                         |

The first fixed-phase attempts during concurrent compilation were invalidated by compositor wake lateness at all four sizes. Retries retained the invalid reports and repeated both phases. At 720p a separate valid run on the rechecked binary sampled input phase with seed 7. It measured 16.463 ms p95 for focus and 16.460 ms for scroll. Each phase crossed one refresh whose latch had already closed; neither missed an eligible refresh.

**Workstation regression budget:** 37 instrumented live elements for the sample library across the tested sizes (27 observed at 480p), p95 at most 16.667 ms per action at a fixed two-millisecond dispatch phase, zero misses per 24 inputs and zero collection renders for an in-viewport move. This cap pins the measured slice; it does not establish the maximum capacity of the GPU or an Android TV shipping budget.

Install the pinned Fakeland CLI on the development PATH. From the repository root, the following exercises the 720p workstation ceiling, writing the full trace, validity report and pixel captures to a new directory.

```sh
cargo build --release --locked -p yaai-native
bin/ui-bench live --app target/release/yaai-native --width 1280 --height 720 \
  --out "target/product-720p-$(date +%s)" --fixed-phase-ms 2 --roi 67,90,245,145 \
  --samples 24 --budget-p95-ns 16666667 --max-missed-refreshes 0 --max-live-elements 37
```

Use separate evidence directories for every attempt. The other sampled geometries used pixel regions `45,70,220,145` at 480p, `99,140,370,215` at 1080p and `193,280,500,300` at 2160p. The deliberately wrong one-element ceiling returned exit 2 on the seven-row layout, reporting 27 observed elements in each phase. A one-nanosecond p95 ceiling also failed the saved input capture.

## References

- [Fakeland key latency preset at the measurement revision](https://github.com/zortax/fakeland/blob/e374fc0ad1190f081cddf498bbe8fe96fdb94902/crates/fakeland-bench/src/presets/key.rs)
- [Compositor trace event definitions](https://github.com/zortax/fakeland/blob/e374fc0ad1190f081cddf498bbe8fe96fdb94902/crates/fakeland-trace/src/event/kind.rs)
