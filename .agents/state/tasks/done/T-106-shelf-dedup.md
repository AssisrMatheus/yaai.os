# T-106: Deduplicate shelves

- Goal: G3
- Agent: main Codex
- Oracle: TV Rust and Gradle unit tests plus Shield Home inspection
- Attempts: 2/3
- Depends on: none
- Children: none

## Objective

Show each identified title once across visible shelves.

## Done when

- [x] One Home card per verified show or movie, respecting hidden shelves and original indices.
- [x] Matching YouTube and Twitch broadcasts share a card and offer both original sources before playback.
- [x] Repeated video, station and stream IDs suppressed. No empty headings.
- [x] Tests pass and Shield shows deduplicated shelves. Verify Only Murders once on both Home views using a fixture if absent on Shield.

## Notes / evidence

TV library, YouTube Home and Live shelf projection. Preserve standalone collections.

## Attempt log

2026-12-13 main Codex attempt 1. Filter by scoped identities before publishing shelves.

Validation 1 FAIL. Independent Codex review found same-named Twitch, YouTube and game category grouped. Rust 112 passed, one ignored. Shield showed no extra suggestions row, but the current feed omitted Only Murders entirely. Use the original two-shelf case as an offline regression, inspect current physical shelves separately.

2026-12-13 main Codex attempt 2. Limit matching to provider broadcasts, cover the three-way collision and the original series case.

### Validation 2026-12-13, Claude Opus 5.5, attempt 2, PASS

Independent review passed matching, source choice, category exclusion and focus. Target enum variants already scope Plex and Jellyfin keys separately. Main review under Rust, tests, data boundaries and UI rules fixed the category case (BP-TEST-005), no open findings. Also verified optional year suffix handling for unique show folder pairs and conflicts. Playback identity unchanged.

78bd331. cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings, cargo test --workspace (TV 114 passed, one ignored), pnpm format:check, pnpm typecheck, pnpm test, bin/doc-links check and staged lint passed. pnpm lint reports 175 unrelated .claude findings. Gradle testDebugUnitTest, assembleDebug, assembleDebugAndroidTest and assembleHousehold passed. Emulator browse and streams instrumentation returned -1 passed, including cancel and both picker callbacks. Emulator stopped.

Shield household APK signed with matching certificate, installed and launched. Local and installed SHA-256 2d4d7230ead719f63cd4fcedbb8c16e756d3d3a9dc58db3ccd95e3a5b483bc7c. See work/shelves106/labelsrecent2.png for Only Murders once, returned.png for one Good Partner. Feed varied between refreshes. merged.png shows two S1E3 titles with the same runtime. No match under the playable identity rules. No live simulcast playback tested. Private target/debug retained at 18573276 KiB.
