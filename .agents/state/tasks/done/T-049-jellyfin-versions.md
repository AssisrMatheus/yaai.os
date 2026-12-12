# T-049: Jellyfin direct versions

- Goal: G3
- Agent: Claude Opus 5.5
- Oracle: cargo test --offline -p yaai-jellyfin-source and scoped all-target Clippy -D warnings, fmt, doc-links
- Attempts: 2/3
- Depends on: none
- Children: none

## Objective

Expose Jellyfin::play_versions(&Item) -> Result<Vec<(Option<u32>, Direct)>, Error>. One entry per distinct eligible source id, preserve existing playback() selection. Each tuple holds optional height in pixels and the complete direct plan for that version. Keep existing APIs working and unchanged. One request, bounded to first 32 eligible versions, omit unusable rows, no foreign endpoints or credentials, no transcoding. Preserve per-version subtitles and audio, upstream order, default first, safe unknown heights. Parent handles TV selection.

## Done when

- [x] Tests cover different sources, duplicates, rejected candidates, height and independent tracks.
- [x] Spec, oracle and self-review pass.

## Notes / evidence

May write packages/jellyfin-source/src/, docs/specs/jellyfin-source.spec.md and this task. Offline. No device, network, browser, commits, cleanup or other files.

## Questions

None.

## Attempt log

### Attempt 1 (2026-12-12, Claude Opus 5.5): DONE

- `packages/jellyfin-source/src/playback.rs`: added `Jellyfin::play_versions(&Item) -> Result<Vec<(Option<u32>, Direct)>, Error>`; `playback()` now delegates to the shared private `versions(item, limit)` with limit 1 (same selection, same errors). One `PlaybackInfo` read, `MAX_VERSIONS = 32`, first occurrence per source id wins (ASCII case-insensitive), unusable rows omitted, per-version tracks, height from the first video stream's positive `Height` (None for missing, zero, negative, >u32, or audio items), `Unavailable` when no version qualifies. `Direct`, `Track`, `SourceId` unchanged.
- `packages/jellyfin-source/src/lib.rs` tests: `inv_playback_001_versions_keep_distinct_sources_heights_and_own_tracks`, `versions_are_bounded_and_refuse_items_without_a_direct_source`, plus a `playable` item builder.
- Spec: one bullet in `docs/specs/jellyfin-source.spec.md#direct-playback`.
- Oracle: `cargo test --offline -p yaai-jellyfin-source` 51 passed; clippy all-targets -D warnings clean; fmt clean; spec oxfmt clean; rustdoc no warnings. `bin/doc-links check` blocked only by 2 E_CITE in `packages/plex-source/src/server/versions.rs` (`plex-source.spec.md#direct-versions`), another task's unowned work; no jellyfin findings.
- Self-review (yaai-code-review; rust, rust-errors, module-design, testing, data-boundaries): 1 finding fixed (BP-TEST-009, the INV test now includes a bitmap track and asserts it is excluded). Justified: BP-RUST-009, the `Option<u32>` pixel height is the API shape the task requires; BP-RUST-063, skipped rows stay unlogged like the existing `playback()` path.

### Validation 2026-12-12, Codex Astra, attempt 1 FAIL

5f273ae passed 51 tests but skipped a 2160-line first video without codec and borrowed 1080 from another stream. Reproduced in work/g3-first93.

### Attempt 2, Codex Astra

Bind height, codec and range together to first internal video, even if codec is unknown. Pin with regression.

### Validation 2026-12-12, Codex Astra, attempt 2 PASS

e4048e5, 52 tests, Clippy and format clean. A codec-less first picture retains 2160 and its own range. No open findings.
