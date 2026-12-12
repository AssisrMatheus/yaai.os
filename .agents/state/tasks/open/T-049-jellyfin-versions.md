# T-049: Jellyfin direct versions

- Goal: G3
- Agent: Claude Opus 5.5
- Oracle: cargo test --offline -p yaai-jellyfin-source and scoped all-target Clippy -D warnings, fmt, doc-links
- Attempts: 0/3
- Depends on: none
- Children: none

## Objective

Expose Jellyfin::play_versions(&Item) -> Result<Vec<(Option<u32>, Direct)>, Error>. One entry per distinct eligible source id, preserve existing playback() selection. Each tuple holds optional height in pixels and the complete direct plan for that version. Keep existing APIs working and unchanged. One request, bounded to first 32 eligible versions, omit unusable rows, no foreign endpoints or credentials, no transcoding. Preserve per-version subtitles and audio, upstream order, default first, safe unknown heights. Parent handles TV selection.

## Done when

- [ ] Tests cover different sources, duplicates, rejected candidates, height and independent tracks.
- [ ] Spec, oracle and self-review pass.

## Notes / evidence

May write packages/jellyfin-source/src/, docs/specs/jellyfin-source.spec.md and this task. Offline. No device, network, browser, commits, cleanup or other files.

## Questions

None.

## Attempt log
