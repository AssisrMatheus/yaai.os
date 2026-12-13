# T-088: live-audience

- Goal: G3
- Agent: Codex TV team
- Oracle: cargo test -p yaai-tv, Gradle testDebugUnitTest and Shield Live checks below
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Update the viewer count during playback and show only currently confirmed live returns.

## Done when

- [x] Update the viewer count during playback and show only currently confirmed live returns.
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: TV and matching contracts only.
- Governing references: docs/screens/livestreams.screen.md and docs/specs/twitch.spec.md.
- Evidence and artifact locations: work/streams.

## Questions

## Attempt log

2026-12-12 · Attempt 1 · Codex · live-audience in apps/tv. See work/streams/shield and Live handoff.

2026-12-12 · Codex independent validation PASS. 30-second playback counts, 60-second Home checks and live-only joins. Shield countfirst to countthird changed from 5895 to 5913. Review caught stale selection, fixed by carrying origin feed and testing conflicting titles. YouTube count refresh not independently verified on hardware. Evidence under work/streams.
