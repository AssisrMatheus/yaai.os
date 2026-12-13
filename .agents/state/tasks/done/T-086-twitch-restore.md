# T-086: twitch-restore

- Goal: G3
- Agent: Codex TV team
- Oracle: cargo test -p yaai-tv, Gradle testDebugUnitTest and Shield Live checks below
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Restore the paired Twitch viewer across a Shield restart.

## Done when

- [x] Restore the paired Twitch viewer across a Shield restart.
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: TV and matching contracts only.
- Governing references: docs/screens/livestreams.screen.md and docs/specs/twitch.spec.md.
- Evidence and artifact locations: work/streams.

## Questions

## Attempt log

2026-12-12 · Attempt 1 · Codex · twitch-restore in apps/tv. See work/streams/shield and Live handoff.

2026-12-12 · Codex independent validation PASS. Shield diagnostic identified a confidential client. Public client paired and restored after multiple app force stops. No device reboot. Publicrestored capture. Evidence under work/streams.
