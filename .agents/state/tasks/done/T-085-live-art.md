# T-085: live-art

- Goal: G3
- Agent: Codex TV team
- Oracle: cargo test -p yaai-tv, Gradle testDebugUnitTest and Shield Live checks below
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Fill visible YouTube preview frames without black padding or cropping game covers.

## Done when

- [x] Fill visible YouTube preview frames without black padding or cropping game covers.
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: TV and matching contracts only.
- Governing references: docs/screens/livestreams.screen.md and docs/specs/twitch.spec.md.
- Evidence and artifact locations: work/streams.

## Questions

## Attempt log

2026-12-12 · Attempt 1 · Codex · live-art in apps/tv. See work/streams/shield and Live handoff.

2026-12-12 · Codex independent validation PASS. Vision padded-frame detection on the artwork worker. Publiclive capture and emulator bitmap fixture passed. Evidence under work/streams.
