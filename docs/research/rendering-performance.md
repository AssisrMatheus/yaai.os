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

## Local renderer comparison

The same workstation ran the reference dashboard's stock release configurations, GPUI Kit 0.11.0 over GPUI 0.3.14 and Iced 0.14.0. The viewport was 1280 × 800 at 60 Hz. Both clients drew the same analytics dashboard. At each size, the compositor measured 32 hover responses over the same visible order row. Input-to-commit measures the responding client frame. Input-to-presentation also includes GPU and display scheduling. These are pooled p95 values in milliseconds.

| Live elements | GPUI commit / present | Iced commit / present | Compositor validity                               |
| ------------: | --------------------: | --------------------: | ------------------------------------------------- |
|           558 |        3.838 / 19.696 |        3.282 / 19.510 | GPUI valid, Iced exceeded wake-lateness tolerance |
|         3,528 |       17.434 / 31.912 |        0.994 / 18.052 | Both valid                                        |
|        11,228 |      90.037 / 102.035 |        4.617 / 19.671 | GPUI valid, Iced exceeded wake-lateness tolerance |

The matched, valid 3,528-element result supports independent cached views for GPUI. A full-table interaction crossed a refresh period before the GPUI client even submitted its p95 frame. The two invalid Iced cells cannot establish a cross-framework scaling slope. This test did not exercise either renderer on a TV.

To repeat, build the locked `apps/gpui-kit` and `apps/iced` release binaries from the reference benchmark revision below without the `tuned` feature. With Fakeland at the cited revision use its `hover-latency` preset and two measured iterations after one warmup. Run each binary with `--scenario app --rows N` for 30, 300 and 1,000. The output is 1280 × 800 at 60 Hz. Set position (760,674), away (760,778), region (264,648,992,52), pixel detection, 16 repeats per iteration and 350 ms timeout. Compare the pooled p95 for the two metrics and check report validity.

## Linux method

The local test uses GPUI's measured 0.3.14 snapshot, release mode, an AMD Ryzen 7 7800X3D and an NVIDIA GeForce RTX 3070 on driver 620.73.04 and CachyOS Linux 7.3.6. Fakeland owns an isolated 800 × 480, 60 Hz Wayland output. It injects alternating Right/Left into a focus indicator and Down/Up into a collection. It compares a bounded pixel region for each keypress. Its time base includes compositor scheduling and the simulated presentation. It cannot measure HDMI scanout, input-device latency or physical display processing.

The collection presents 16 rows of a one-million-item logical sequence. Only the visible rows are instantiated. Adjusting the number of elements in each visible row varies live work without changing the data length. The focus indicator and collection occupy sibling cached GPUI entities. A focus update invalidates the indicator, a one-row scroll invalidates the collection. Paint instrumentation counts invocations of each region's render function. This is a renderer fixture made of flat rectangles. It excludes text shaping, image decoding, themes and the proposed product screen.

## Workstation results

Each cell below contains 108 alternating D-pad inputs. The clean cells passed the compositor's checks for wake latency, host load, GPU synchronization and sample completeness. Latency is input to presented pixels. Counters measure GPUI render invocations separately. All measured focus series rendered the indicator 108 times and the collection zero times. Scroll series with complete samples rendered the collection 108 times and the indicator zero times.

| Live collection elements | Focus p95 (ms) | Focus missed refreshes | Scroll p95 (ms) | Scroll missed refreshes | Validity                                            |
| -----------------------: | -------------: | ---------------------: | --------------: | ----------------------: | --------------------------------------------------- |
|                       49 |         14.639 |                      0 |          14.638 |                       0 | Both valid                                          |
|                      145 |         14.639 |                      0 |          14.639 |                       0 | Both valid                                          |
|                      529 |         14.640 |                      0 |          14.642 |                       0 | Both valid                                          |
|                    1,553 |         14.637 |                      0 |          31.248 |                      33 | Scroll host-invalid after retries                   |
|                    6,161 |         44.702 |                    101 |         Timeout |                       — | Focus host-invalid after retries, incomplete scroll |

At 529 elements the three measured runs averaged 0.703 ms p95 input-to-commit on focus and 1.835 ms on scroll. Repeating that size with a background readout of counters between timed samples again passed at 14.639 ms and 14.642 ms input-to-presentation, with zero misses in both cases. Waiting for the next refresh accounts for most of the presented latency. An earlier series also passed at 1,553 elements, with 14.641 and 14.642 ms respectively and zero misses. At 6,161 it missed 24 refreshes on scroll. The second series did not reproduce the 1,553 result. The host-invalid readings describe failures of those runs and cannot isolate the renderer's contribution. A later host-valid run at 6,161 supplies stronger evidence: focus p95 was 14.638 ms with zero misses while scroll reached 31.260 ms and missed seven refreshes.

**Inference.** Use 529 live collection elements as a provisional ceiling for this flat-colour fixture on this workstation. The acceptance criteria are p95 at most 16.67 ms, at most one missed refresh per hundred inputs, host-valid samples and zero unrelated renders. Re-measure a developed screen with text and artwork on the target before assigning its budget. Input focus should remain on its own cached region even when the collection is virtualised.

## Reproduction

The research fixtures use detached, locked manifests. The display fixture depends directly on GPUI and its platform crate, with the same feature selection as the licence audit. The meter runs Fakeland at the revision cited below. The setup command copies the repository's current lint rules to both manifests. Use a newly created directory outside the repository. Both executables build in release mode. Select a Linux session with access to a DRM render node. The compositor needs no desktop window.

```sh
scratch=$(mktemp -d)
sh tooling/ui-bench/probes/prepare.sh "$scratch"
cargo build --release --locked --manifest-path "$scratch/display/Cargo.toml"
cargo build --release --locked --manifest-path "$scratch/meter/Cargo.toml"
env -u DISPLAY -u WAYLAND_DISPLAY "$scratch/meter/target/release/region-meter" \
  "$scratch/display/target/release/regions" "$scratch/reports" "$(date -u +%F)" 2 8 32 96 384
```

The final arguments are cells per visible row. There are 16 rows and one container per row, plus one outer collection element. Each action has 108 measured inputs. They are issued 2 ms after a simulated vblank to hold the scheduling opportunity constant. The meter counts presentations after the next expected refresh as misses. A late wake invalidates an attempt under Fakeland's validity checks. The meter retries invalid attempts up to twice and saves each report. Each final action also writes a version-1 capture with the actual input and presentation timestamps for `bin/ui-bench capture`. Idle gaps between isolated keypresses are excluded from missed-refresh accounting. It exits 2 if a retained measurement is invalid, if the wrong region renders, if p95 exceeds one 60 Hz period, or if misses exceed one per hundred inputs. Fixture results from a powered workstation cannot establish a physical TV limit.

## Controls and limits

A preliminary run of the published dashboard at 558 elements recorded 19.02 ms p95 input-to-presentation on 24 responding hovers and one timeout. The upstream runner stopped the larger cells as designed. This workstation's CPU governor was `powersave`. The governor and concurrent activity can disturb measurements. Repeat on the slowest physical target with its actual resolution, release build, asset mix, animations and accessibility configuration before setting a shipping limit.

A separate rendering budget is needed for full-screen composition, per-frame GPUI arena growth and app-side heap allocations. A virtual collection limits rows; it cannot by itself limit the number of parts in one visible row.

## Covers

- `tooling/ui-bench/probes/prepare.sh`
- `tooling/ui-bench/probes/display/Cargo.toml.in`
- `tooling/ui-bench/probes/display/Cargo.lock`
- `tooling/ui-bench/probes/display/regions.rs`
- `tooling/ui-bench/probes/display/model.rs`
- `tooling/ui-bench/probes/meter/`

## References

- [Benchmarking GUI Frameworks, measurement and disclosure](https://blog.zortax.de/posts/benchmarking-gui-frameworks)
- [Benchmark runner, cases and method](https://github.com/zortax/gui-bench/tree/09e4a1f269d30d9da650fa128af787999839e935)
- [Fakeland compositor and event measurement](https://github.com/zortax/fakeland/tree/e374fc0ad1190f081cddf498bbe8fe96fdb94902)
- [GPUI cached entity implementation](https://github.com/zed-industries/zed/blob/e09d1f018fca98faff8e8eb3c8beddf9d29e2231/crates/gpui/src/view.rs)
- [Iced's Elm-inspired architecture and supported platforms](https://github.com/iced-rs/iced/blob/280cd8f8a6e6478417872597800131e8cbd2bfa6/README.md)
