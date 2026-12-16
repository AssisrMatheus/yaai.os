# T-130: Dusk direct Metal presentation

- Goal: G1
- Agent: main
- Oracle: focused 120 Hz Mac, 1882 × 1362 preview, seed 1 frozen RGB checksum
- Attempts: 1/3
- Depends on: T-129
- Children: none

## Objective

Avoid Mac preview readback and explain debug versus release throughput.

## Done when

- [x] Mac presents full-resolution shader results without CPU pixel copies.
- [x] Compare pixels and focused cadence at equal dimensions, check resize, pause and shutdown.
- [x] Verify isolated example, review, tests and docs.

## Notes / evidence

Scope is Dusk, dev dependencies, screen and launch notes. See work/dusk.

## Questions

User approved restarting and asked for one window at a time.

## Attempt log

Odyssey 120 Hz. Focused debug 60 and release 119–120. Both seed 1 RGB crops ee8c9fd2209e209b7ae31745d68d1ba7.

2026-12-16 Accepted at 8793d26. The independent review found no implementation blocker and requested lifecycle evidence. The Mac window resized from 1260 × 793 to 2244 × 1391. Closing the first Metal window via AXPress ended PID 52164 before the next launch. Focused captures direct6 and direct7 show 120 and 118 submissions per second. Background measured 29–30. CPU samples were about 30–34% against 43–47% with the previous release. This counts submissions, not scanout.

The isolated Metal check in work/dusk/idle-log ran the worker with a CAMetalLayer, changing 1882 × 1362 to 899 × 761 and back. No image returned, no extra frame after 200 ms at each stop, clean join. The model rate tests cover pausing. Did not interrupt active edits for a new paused screenshot. In parity-log, seed 1 old and new shader outputs matched byte for byte in all four styles at all three steps. Other systems were not tested and require BGRA storage.

Code review in changes mode covered Rust, errors, ownership, async, unsafe, module design, performance and tests. Checked BP-RUST-075/095/103–106/116, BP-PERF-002/008 and BP-TEST-005. Fixed transient drawable loss that could skip a paused edit by retaining the last request until presentation or replacement. No open findings. Workspace Clippy, Rust tests, five release example tests including GPU, formatting, lint and doc links passed. Typecheck had no tasks. Hook tests passed with TMPDIR resolved to its physical path after three failures under the Mac /var alias. Private target/debug measured 11838052 KiB, below cleanup threshold.
