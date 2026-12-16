# T-129: Dusk

- Goal: G1
- Agent: main
- Oracle: cargo run -p yaai-native --example dusk
- Attempts: 2/3
- Depends on: none
- Children: none

## Objective

Explore procedural light and colour in a native GPUI example.

## Done when

- [x] Mac opens directly with editable nonempty palette, adjustable effects and regeneration.
- [x] One deterministic shader animates slowly, freezes particles by seed and preserves pure blacks. Pause redraws only on edits. Normal launch cannot reach the example.
- [x] Review, checks and screen doc cover the change.

## Notes / evidence

Native example, dev dependencies, messages and screen docs. Captures in work/dusk.

## Questions

None.

## Attempt log

2026-12-16 Started with 42 references.
2026-12-16 Neon and Astra inspecting originals 10–42 independently. Read only.

Both reviews covered 10–42 individually. Added two plane references. User superseded static idle with slow motion. Original validation identified explicit zero bypass loss. Closed both initial windows before rebuilding.

2026-12-16 Attempt 2 PASS. Opus reviewed the changed contract independently, verified resize1.png and reproduced four GPU and model tests. Added a fifth test to resolve the reviewer's seed concern. Grain, stars and dust each change with seed on a flat field and remain fixed across phase changes. The earlier bypass issue now has a regression test. Observed 60 completed fps in the active resized Mac window. User exercised generation, controls and resizing. Did not independently verify all cursor shapes or other operating systems.

Self-review covered BP-RUST-075, BP-RUST-095, BP-STATE-001, BP-MOTION-006 and BP-TEST-005. Fixed clock injection and worker shutdown. Workspace tests, five example tests including hardware cases, workspace Clippy, formatting, typecheck, lint and doc links passed. Preserved obsolete ignored Hearth and Orbit workspace caches in work/dusk/old-caches to avoid the gallery scan treating them as packages. No changes to the lint rules.

Cleanup confirmed private target and build directories. Measured 27,333,976 KiB, inspected the dry run and cleaned the dev profile. Restored the playback runtime, leaving 254,024 KiB before commit hooks.
