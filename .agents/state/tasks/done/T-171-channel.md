# T-171: Channel pages from Search

- Goal: G1
- Agent: main Codex
- Oracle: inspect both entry points, run source and TV tests and verify signed TV release.
- Attempts: 3/3
- Depends on: none
- Children: none

## Objective

Open the detailed channel page from Search and give each public channel playlist its own playable shelf.

## Done when

- [x] Search retains its results and focus. Both paths use the same channel page and playlist rows.
- [x] Show the TV banner above the avatar and dim the channel background behind the shelves when available.
- [x] Only the selected channel supplies rows. Preserve uploads and verified controls. Check docs and regression tests.

## Notes / evidence

Scope is TV, YouTube source, screen and source docs, TV patch release. Logs in work/t171.

## Questions

None.

## Attempt log

1. Share channel data and UI, then load playlists independently.

Validation 1, Codex Astra, FAIL. Repeated subscription action consumed the confirmed owner. Emulator opened Veritasium from Search but lacked artwork and playlists. Use signed TV header and playlist shelf, guard duplicate edits and verify again.

Validation 2, Claude Opus 5.6, FAIL. The subscription fix, both routes, playlist and artwork presentation passed. Search must propagate a failed browse for renewal and error feedback. Add offline unauthorized and transport checks. Main owns final emulator and release checks.

### Validation 3, 2026-12-24, Codex Astra, PASS

Reviewed against 0a26fafd. c64c29bd and c1dde06 share the page, keep the owner on rejected updates and propagate failed browse requests. Main used the Android TV emulator. Search > Veritasium > OK showed banner, avatar, softened background, featured upload and recommendations. Down through Videos to Computing, Right and Down to Biology, then further playlists. Back restored the avatar. Videos > hold OK > Channel on alanzoka showed the same layout and playlist rows. No live account edits. Captures in work/t171.

cargo test --locked -p yaai-tv -p yaai-youtube-source passed 312, ignored 2. Host Clippy with --all-targets -- -D warnings, cargo fmt --all -- --check, bin/doc-links check, x86_64 Android build, Gradle testDebugUnitTest and assembleDebug passed. Android Clippy reported 32 pre-existing findings outside touched files. Review against Rust, errors, ownership, boundaries, testing, navigation, UI and assets fixed pending edits, browse errors and focus insets (BP-DATA-019, BP-TEST-005, BP-NAV-012, BP-UI-021). No open findings on changed lines. Private debug directory measured 3119820 KiB and stays warm.
