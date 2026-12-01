---
description: Benchmark remote focus and scrolling through the listbox, and gate captured frame timing against a baseline.
tags: [tooling, ui, performance, rust]
---

# ui-bench

## Synopsis

`bin/ui-bench run [--items N] [--rows N] [--steps N] [--warmup N] [--seed N] [gate options]`

`bin/ui-bench capture --file capture.json [gate options]`

`bin/ui-bench live --app PATH --out NEW-DIRECTORY [--fakeland PATH] [--enter KEY]... [--app-arg ARG]... [--width PX] [--height PX] [--samples N] [--fixed-phase-ms N] [--roi X,Y,W,H] [--budget-p95-ns NS] [--max-missed-refreshes N] [--max-live-elements N] [--json]`

Gate options: `[--baseline report.json] [--max-p95-regression PERCENT] [--budget-p95-ns NS] [--out report.json] [--json]`

`YAAI_RENDER_LAB=1 bin/ui-bench lab` runs the four display configurations on the matched workstation. With the variable unset, the optional lab step exits successfully. The runner and thresholds are documented in [[repo/ci#Renderer lab]].

## Commands

`run` drives a seeded remote script through the shipped listbox of [[specs/listbox.spec]]: bursts of Down, shorter bursts of Up, some OK and some Back. Only six-button input is sent (INV-UI-007). Each step times the listbox's input proposal, the host's pure update, the viewport's scroll-into-view and the projection of the visible rows' parts. The host follows TEA (INV-UI-001): the proposal is a message and only the update changes the model. No renderer runs, so the figure is **reducer latency only** and is never reported as input-to-frame. Plain output says `input_to_frame=unmeasured`.

The virtualised window lives in the tool and is a stand-in: it scrolls the minimum distance that keeps focus visible and projects only visible rows. Swap it for the shared viewport once that package exists. The counters are deterministic for a given workload and seed:

- `focus_moves`: accepted focus proposals.
- `focus_rerenders`: rows visible before and after a focus move whose parts changed. A move inside the window costs 2; a scrolling move costs 1 and mounts 1.
- `scrolls` and `mounted`: viewport scrolls and rows they brought into view.

`capture` reads observed figures from a renderer, such as a GPUI adapter or a converted platform trace. Latency is the time from input receipt to the presentation of the frame that showed it. Frames give the missed refreshes. Each input's `focus_renders` counter gives the focus re-renders. Figures the capture lacks are `null`, never zero.

Both commands then apply the gate. A finding is a regression when:

- p95 exceeds the baseline's by more than `--max-p95-regression` per cent, or exceeds `--budget-p95-ns`.
- Missed refreshes per frame exceed the baseline's rate.
- Focus re-renders per focus move exceed the baseline's rate.

A baseline is an earlier `--json` report of the same measure. Gating reducer latency against an input-to-present baseline, or the reverse, is refused with `E_MEASURE`. A headless baseline must also come from the same workload options, or the run is refused with `E_WORKLOAD`.

The separate renderer fixture and overlay are described in [[research/rendering-performance]] and [[research/platform-spikes]].

The Linux-only `live` command starts the normal app under an isolated headless Fakeland session at 60 Hz. Install the external Fakeland CLI at revision e374fc0ad1190f081cddf498bbe8fe96fdb94902; the app never links it. Supply the release app executable, a new evidence directory and the keys needed to reach the sample list. The app exposes observational counters to the capture through its renderer. The session captures actual pixels before and after a focus move. The focus phase alternates Down and Up inside the viewport. The scroll phase advances to the last visible row, then presses Down repeatedly. A root or collection repaint during in-viewport focus, a changed row count during that move, a missing scroll repaint, a timed-out input or an unpresented pixel change fails the capture.

The probe joins each injected key's compositor timestamp to the presented commit whose pixels changed inside the region of interest. The response timestamp is the compositor's presentation time. Report every simulated refresh crossed while waiting. A missed refresh is a crossed refresh whose one-millisecond compositor latch deadline had not passed when the input was dispatched. An input delivered after that latch could first appear on the following refresh. Idle time between inputs is excluded. Store the full trace and release benchmark report, including warnings about host load. The local capture observes the virtual output; hardware scanout, remote transport and television processing remain unmeasured.

## Options

`--items` (default 1 000 000), `--rows` (9), `--steps` (20 000), `--warmup` (1 000, untimed) and `--seed` (7) shape `run`. `--max-p95-regression` defaults to 10. `--out` writes the JSON report as well as printing the result; use it to refresh a baseline.

A capture is one JSON object, version 1. Unknown keys are rejected.

```json
{
  "version": 1,
  "source": "renderer, device and build that produced the timestamps",
  "captured": "YYYY-MM-DD",
  "refresh_hz": 60,
  "inputs": [{ "received_ns": 1000000, "presented_ns": 17666666, "focus_renders": 2 }],
  "frames": [1000000, 17666666]
}
```

Timestamps are nanoseconds on one monotonic clock. `focus_renders` and `frames` are optional. `presented_ns` must not precede `received_ns`. Frames must strictly increase.

`live` defaults to 800 × 480 and 24 samples per phase. Specify an even sample count so focus returns to its initial row. By default, inputs sample different phases of the refresh period with seed 7. For a controlled comparison against the renderer fixture, use `--fixed-phase-ms 2` to inject each press two milliseconds after a vblank. Record this with the output size and sample count. Set `--roi` to the library's changing pixels when there are unrelated changing regions. `--budget-p95-ns` gates both phases. Set `--max-missed-refreshes` to gate the count of missed refresh opportunities independently in each phase at the same sample count. Use `--max-live-elements` to gate the higher of the instrumented live element counts at either end of each phase. An absent count or count above the limit fails with a phase-specific diagnostic. Each phase writes a version-one input capture that `capture` can read, plus a summary of render counts and busy-interval missed refreshes. Preserve all generated files together. Evidence directories must be new to avoid overwriting a previous measurement.

## Exit codes

0 when the gate holds or for help. 2 for invalid options or input, a capture or baseline that cannot be read or parsed, a baseline of another measure or headless workload, or any regression. With a regression, the report is still printed and stderr carries one `E_REGRESSION` line per finding. 1 when the tool cannot encode or write its report; stdout is then empty.

## Output

Plain output is one line: `ui-bench <command> <ok|regressed> measure=... samples=... p50_ns=... p95_ns=... max_ns=... focus_moves=... focus_rerenders=... frames=... missed_refresh=... scrolls=... mounted=... regressions=N`. Absent figures print `n/a`. A `regression <finding>` line follows for each finding. `--json` prints one object with the keys `version`, `measure` (`reducer-latency` or `input-to-present`), `source`, `samples`, `p50_ns`, `p95_ns`, `max_ns`, `focus_moves`, `focus_rerenders`, `frames`, `missed_refresh`, `scrolls`, `mounted` and `regressions`. `source` is `headless items=N rows=N steps=N warmup=N seed=N`, or the capture's `source` followed by `captured=<date>`.

Percentiles use the nearest-rank method. A frame interval counts as `round(interval / period) - 1` missed refreshes. This rounding, which absorbs jitter below half a period, is the tool's inference rather than a platform definition.

Limits:

- Headless timings include two monotonic clock reads per step. They are per process and host, so gate them only against a baseline from the same host and release build (BP-PERF-008). The counters are host-independent.
- Headless runs measure no layout, painting, compositing, display or input delivery. Use `live` for presentation measurements of the actual GPUI app or `capture` for a previously recorded trace.
- The capture's figures are only as good as its producer's clock and counters. `source` and `captured` record their provenance. The tool does not verify them.

Measured 2026-12-01 on a Linux x86_64 host with a release build, 20 warm runs after 3 discarded runs. `--help` took 1.3 ms median and 1.4 ms p95 to start. A one-step run took 1.3 ms median and 1.4 ms p95. The default 20 000-step run took 4.8 ms median and 4.9 ms p95 and reported 100 ns p50 and 110 to 120 ns p95 reducer latency. The wrapper's `cargo build` check is not included.

Primary sources, read 2026-12-01:

- [`std::time::Instant`](https://doc.rust-lang.org/std/time/struct.Instant.html) never goes backwards but is not steady: it may jump forwards or run slower or faster.
- [Interaction to Next Paint](https://web.dev/articles/inp) measures from an interaction to the next frame the browser presents. `capture` follows the same idea for the inputs it is given.

## Covers

- `tooling/ui-bench/`
- `bin/ui-bench`
