# T-131: Dusk nebulae

- Goal: G1
- Agent: main
- Oracle: release Dusk GPU tests and Mac visual check
- Attempts: 1/3
- Depends on: T-130
- Children: none

## Objective

Add seeded, palette-driven nebulae to the Dusk shader.

## Done when

- [x] Preset, overlay, reversible controls, deterministic motion and deep blacks
- [x] Independent camera position, zoom and rotation speeds
- [x] Direct presentation and existing presets preserved

## Notes / evidence

Scope is the Dusk example, screen and translations. Evidence in work/dusk.

## Questions

None.

## Attempt log

2026-12-16 Main, Codex. Use a warped density field sampled once per pixel across colour channels.

2026-12-16 Nebula review passed at da0ba98. User added independent camera speeds. Make Speed the initial group, share the camera transform and prove channel isolation.

2026-12-16 Main accepted da0ba98 and fd57cf7 after two independent PASS verdicts. Mac preview nebula-final.png shows tuned highlights and user edits. The earlier presets at phase zero matched original pixels at 1882 × 1362 and 899 × 761 in nebcheck/output. Eight release tests passed including independent camera clocks, zero range across five styles and nebula bypass. No CPU frame copy added. Current window has edits, so kept it on da0ba98. New camera build installed on disk. No live check of the updated labels. The inspector currently renders English only.

Self-review in changes mode covered Rust, ownership, errors, module design, UI state, motion, performance and tests. Checked BP-RUST-075/095, BP-STATE-001, BP-MOTION-006, BP-PERF-002/008 and BP-TEST-005/019. Removed the residual roll term outside the camera transform and pinned range bypass. French and English share Filaments, registered as a cognate. No open findings. Workspace tests, Clippy, formatting, lint, typecheck, pnpm tests with physical TMPDIR and link checks passed. Private target/debug measured 12537524 KiB, below cleanup threshold.

2026-12-16 User approved the restart. Verified the updated Speed controls in work/dusk/camera-live.png. The private debug build measured 12537524 KiB, under the cleanup threshold, and was kept. See the [restart handoff](../../handoff/2026-12-16-dusk-restart.md).
