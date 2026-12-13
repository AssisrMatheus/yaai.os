# T-095: watched

- Goal: G3
- Agent: Codex orchestrator
- Oracle: cargo test -p yaai-tv -p yaai-plex-source -p yaai-jellyfin-source and TV debug build pass
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Set and clear movie, episode and season watched state from Library details and refresh affected shelves in place.

## Done when

- [x] Set and clear movie, episode and season watched state from Library details and refresh affected shelves in place.
- [x] Applicable regression checks and docs are current

## Notes / evidence

- TV Library, Plex and Jellyfin provider adapters, TV translations and tests.
- TV Library spec, TV Home and show screens, provider watched-state rules.
- work/t95build, work/t95details, work/t95all and work/features.

## Questions

None.

## Attempt log

2026-12-13 Codex attempt 1. Update governing docs, implement and verify in TV and associated packages.

The viewer chooses either state explicitly, including for partially watched seasons. Save to each resolved server copy. Keep the grid visible until fresh results arrive. The Rust worker rejects obsolete targets and excludes synthetic show folders. TV details instrumentation on emulator-5554 selected both commands by D-pad and OK and passed. No media accounts on that emulator. Final Shield check pending under T-003.

Self-review caught a stale-write cancellation on navigation and a stale catalog selection risk. Keep confirmed writes ordered ahead of navigation and validate each source generation. Extracted profile listing to keep the handler within the Clippy limit. Host workspace tests, typecheck and format pass. Workspace lint has existing .claude issues and Android Clippy has existing Live diagnostics. No changes to those files.

Independent validation by Codex passed after Jellyfin test correction. 222 passed, one ignored, scoped Clippy and Gradle debug build and tests passed. Debug 20330688 KiB retained.
