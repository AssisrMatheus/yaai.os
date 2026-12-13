# T-094 Home live shelves

- Goal: G3
- Agent: orchestrator
- Oracle: cargo test -p yaai-tv, Gradle testDebugUnitTest and emulator Home navigation
- Attempts: 2/3
- Depends on: none
- Children: none

## Objective

Show live returns and saved TV groups in the app's Home feed.

## Done when

- [x] For you uses Live's verified returns and one shelf per nonempty named group, scoped to the viewer.
- [x] Cards open their broadcast or station. Other Home content remains navigable.

## Notes / evidence

Scope apps/tv, docs/screens/tv-home.screen.md and T-094 records. Owner requested real Shield verification after emulator checks. Evidence in work/home94.

## Attempt log

2026-12-13 Codex orchestrator attempt 1. Share Live's matching and project saved group membership from the guide.

2026-12-13 Claude Opus 5.5 attempt 1 validation FAIL on missing runtime evidence. Code wiring and profile checks passed. Emulator account unavailable. Owner requested Shield verification, so use the connected household profile for the missing live checks. No change to the criteria.

2026-12-13 Codex attempt 2. Same code, real household sources. work/home94 evidence: build.log, house.log, browse.log, streams.log, Rust workspace tests.log and clippy.log passed. Deployment certificate matched. Both APK SHA-256 values 2d25c851b9cab357bdf92370f9bd258cc36546422d32ea4e83f9ff93629f65da. Shield Elgato frames shield-home, shield-rows, shield-return show live row and remote position. shield-created2, shield-group-home and shield-both show temporary group and live row, shield-play-live and shield-play-back show Twitch playback and return. shield-guest-settled shows empty second profile. After restart shield-cold and shield-cold-groups show both shelves. shield-retuned and shield-guide-return show direct station playback and Back. shield-cleared after deleting only the test group. First opening the full 24,746-station guide encountered a process SIGKILL during memory pressure. No Java crash. Retried successfully and cold Home recheck passed.

2026-12-13 Claude Opus 5.5 independent validation PASS on attempt 2, committed as 05d70e7. Confirmed Twitch return, station tune, group-scoped Back, Guest isolation and restart on Shield. Temporary group removed. Home focused. No outstanding jobs. Self-review covered BP-STATE-013, BP-NAV-012/013, BP-UI-014 and BP-TEST-007. Fixed stale station callbacks, bounded station view preparation and applied dismissals before YouTube reads. cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings, cargo test --workspace (TV 106 passed, 1 ignored), pnpm format:check, typecheck, test and bin/doc-links check passed. pnpm lint retained 175 unrelated .claude findings. Staged lint clean. Private Rust debug 19634420 KiB, retained below threshold. No physical YouTube return or pointer check.
