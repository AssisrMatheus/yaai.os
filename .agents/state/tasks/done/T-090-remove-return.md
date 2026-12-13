# T-090: remove-return

- Goal: G3
- Agent: Codex TV team
- Oracle: cargo test -p yaai-tv, Gradle testDebugUnitTest and Shield Live checks below
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Hold OK on a return card to remove it for this viewer without starting playback or changing follows.

## Done when

- [x] Hold OK on a return card to remove it for this viewer without starting playback or changing follows.
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: TV and matching contracts only.
- Governing references: docs/screens/livestreams.screen.md and docs/specs/twitch.spec.md.
- Evidence and artifact locations: work/streams.

## Questions

## Attempt log

2026-12-12 · Attempt 1 · Codex · remove-return in apps/tv. See work/streams/shield and Live handoff.

2026-12-12 · Codex independent validation PASS. Long OK using the platform timeout. Initial native forwarding failed short gamepad activation. Explicit press tracking passed the emulator and Shield. Holdmenu, holdcancel, holdremoved, holdpersist, holdtap and rewatchreturns2 show cancel, removal after restart, normal playback and reinsertion. Evidence under work/streams.
