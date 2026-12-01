---
description: How the GPUI rendering experiments measure focus, scrolling, view caching and the live-element budget on Linux.
tags: [research, performance, rendering]
---

# GPUI rendering measurements

Checked 2026-12-01. A release-mode GPUI experiment and the published comparison answer different questions. [[research/gpui]] identifies the code and its dependency gate. [[research/platform-spikes]] records the Android TV launch result.

## Published comparison

The author of zgui compared an analytics dashboard across frameworks using a purpose-built headless Wayland compositor. Input is injected, the changed pixels are detected and the GPU fence is observed. The article's response-time table excludes waiting for refresh. The default scenario mounts actual elements, 558 through 33,228, so it can expose element-count costs independently of backing data size.

| Published result                                   |     GPUI |    Iced |
| -------------------------------------------------- | -------: | ------: |
| Median row-hover response near 3,500 live elements |  11.7 ms |  1.4 ms |
| Median near 33,000                                 | 118.9 ms |  3.2 ms |
| Slope per 1,000 elements                           |  3.57 ms | 0.06 ms |
| Restore 3,000 rows after clearing a filter         |   143 ms |   30 ms |

Caching the sidebar and table independently cut isolated sidebar hover from 118.9 to 6.0 ms at the largest size. Hovering inside the table still cost 118.9 ms. On the same work, the gpui-fast variant reduced table hover to 55.5 ms. At one million virtual rows, every framework recorded zero missed refreshes on a glide. The study used one desktop, a synthetic 144 Hz output and the author's implementations. Its hover numbers do not establish an Android TV remote-focus budget or that swapping frameworks solves native video composition.

## Linux method

The local test uses GPUI's measured 0.3.14 snapshot, release mode, an AMD Ryzen 7 7800X3D and an NVIDIA GeForce RTX 3070 on driver 620.73.04 and CachyOS Linux 7.3.6. Fakeland owns an isolated 800 × 480, 60 Hz Wayland output. It injects alternating Right/Left into a focus indicator and Down/Up into a collection. It compares a bounded pixel region for each keypress. Its time base includes compositor scheduling and the simulated presentation. It cannot measure HDMI scanout, input-device latency or physical display processing.

The collection presents 16 rows of a one-million-item logical sequence. Only the visible rows are instantiated. Adjusting the number of elements in each visible row varies live work without changing the data length. The focus indicator and collection occupy sibling cached GPUI entities. A focus update invalidates the indicator, a one-row scroll invalidates the collection. Paint instrumentation counts invocations of each region's render function. This is a renderer fixture made of flat rectangles. It excludes text shaping, image decoding, themes and the proposed product screen.

## Controls and limits

A preliminary run of the published dashboard at 558 elements recorded 19.02 ms p95 input-to-presentation on 24 responding hovers and one timeout. The upstream runner stopped the larger cells as designed. This workstation's CPU governor was `powersave`. The governor and concurrent activity can disturb measurements. Repeat on the slowest physical target with its actual resolution, release build, asset mix, animations and accessibility configuration before setting a shipping limit.

A separate rendering budget is needed for full-screen composition, per-frame GPUI arena growth and app-side heap allocations. A virtual collection limits rows; it cannot by itself limit the number of parts in one visible row.

## References

- [Benchmarking GUI Frameworks, measurement and disclosure](https://blog.zortax.de/posts/benchmarking-gui-frameworks)
- [Benchmark runner, cases and method](https://github.com/zortax/gui-bench/tree/09e4a1f269d30d9da650fa128af787999839e935)
- [Fakeland compositor and event measurement](https://github.com/zortax/fakeland/tree/e374fc0ad1190f081cddf498bbe8fe96fdb94902)
- [GPUI cached entity implementation](https://github.com/zed-industries/zed/blob/e09d1f018fca98faff8e8eb3c8beddf9d29e2231/crates/gpui/src/view.rs)
- [Iced's Elm-inspired architecture and supported platforms](https://github.com/iced-rs/iced/blob/280cd8f8a6e6478417872597800131e8cbd2bfa6/README.md)
