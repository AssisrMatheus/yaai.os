# T-087: twitch-badges

- Goal: G3
- Agent: Codex TV team
- Oracle: cargo test -p yaai-tv, Gradle testDebugUnitTest and Shield Live checks below
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Display matching channel and account badges in the Twitch reader.

## Done when

- [x] Display matching channel and account badges in the Twitch reader.
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: TV and matching contracts only.
- Governing references: docs/screens/livestreams.screen.md and docs/specs/twitch.spec.md.
- Evidence and artifact locations: work/streams.

## Questions

## Attempt log

2026-12-12 · Attempt 1 · Codex · twitch-badges in apps/tv. See work/streams/shield and Live handoff.

2026-12-12 · Codex independent validation PASS. Helix channel and global badge merge, bounded visible image loading. Rust precedence and Android badge tests passed. Badgeproof capture. Evidence under work/streams.
