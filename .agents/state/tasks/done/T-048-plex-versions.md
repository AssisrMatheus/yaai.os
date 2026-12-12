# T-048: Plex direct versions

- Goal: G3
- Agent: Claude Opus 5.5
- Oracle: cargo test --offline -p yaai-plex-source and scoped all-target Clippy -D warnings, fmt, doc-links
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Expose PlexServerClient::play_versions(&ItemKey) -> Result<(Item, Vec<(Option<u32>, DirectPlay)>), PlexError>. Same verified parent metadata as play_item. One entry per distinct first-part URL. Preserve original first-playable selection for direct_play and play_item. Each tuple holds optional height in pixels and the complete direct plan for that version. Keep existing APIs working and unchanged. One request, bounded to first 32 eligible versions, omit unusable rows, no foreign endpoints or credentials, no transcoding. Preserve per-version subtitles and audio, upstream order, default first, safe unknown heights. Parent handles TV selection.

## Done when

- [x] Tests cover different sources, duplicates, rejected candidates, height and independent tracks.
- [x] Spec, oracle and self-review pass.

## Notes / evidence

May write packages/plex-source/src/, docs/specs/plex-source.spec.md and this task. Offline. No device, network, browser, commits, cleanup or other files.

## Questions

None.

## Attempt log

### Attempt 1 (Claude Opus 5.5, 2026-12-12): implemented, awaiting validation

- `PlexServerClient::play_versions(&ItemKey) -> Result<(Item, Vec<(Option<u32>, DirectPlay)>), PlexError>` in `packages/plex-source/src/server/versions.rs`. `resolve` was split into `fetch` (one metadata request) and `plan` (one media version's first part). `direct_play` and `play_item` behave as before.
- Versions keep provider order, skip rows without a safe first part, keep the first row per stream URL and stop at 32. `wire::Media.height` is an unvalidated `Value`. A missing, zero, negative, non-integer or larger-than-`u32` height is `None` and never rejects a row. Errors and row verification match `play_item`.
- Tests in `server/versions/tests.rs` cover distinct sources with separate tracks, a duplicate part, an empty part list, a foreign key and a traversal key, heights, the 32 bound and shared failures.
- Spec: new `### Direct versions` section, summary line and accepted coupling (`height`) in `docs/specs/plex-source.spec.md`.
- Oracle: `cargo test --offline -p yaai-plex-source` (52 passed); package all-target Clippy with `-D warnings`; `cargo fmt --check`; `bin/doc-links check`; and oxfmt on the spec all pass. The yaai-code-review self-review found one strengthened test (the duplicate now has a different height). BP-RUST-002/009 do not apply because the task fixes the bare `Option<u32>` in the API.
- The unrelated jellyfin-source working-tree changes were left untouched.

### Validation 2026-12-12, Codex Astra, attempt 1 PASS

6418d55. 52 tests, Clippy, fmt, spec format, links clean. One request, parent key, safe URLs, independent tracks, order, deduplication and limit verified.
