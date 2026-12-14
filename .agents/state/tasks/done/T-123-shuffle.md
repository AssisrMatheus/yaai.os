# T-123: TV library shuffle

- Goal: G1
- Agent: main
- Oracle: cargo test -p yaai-tv and Gradle testDebugUnitTest
- Attempts: 2/3
- Depends on: none
- Children: none

## Objective

Keep playback inside a shuffled library selection.

## Done when

- [x] Include later pages and nested titles alongside direct members, once per title.
- [x] Previous, Next and completion follow the same permutation without wrapping or editing the saved queue.

## Notes / evidence

Scope is TV catalog, playback, tests and governing docs. No publication.

## Attempt log

Found a single random pick followed by normal direct playback.

Attempt 1, independent FAIL. Home show shortcuts bypassed key deduplication and cancellation between pages. Attempt 2 routes both through the paged folder walker. Added tests for normal versus shuffled Home routes and a scripted Plex collection and season.

### Validation 2026-12-14, Codex, attempt 2, PASS

Independent review of 81b3a28e through the changes committed as dc2b3abb verified Home routing, cancellation, nested and paged Plex membership, season boundaries, Previous, Next, completion and queue isolation. Cargo tests passed 130 with one ignored. Gradle passed 180 unit tests. No device or live account verification.

Self-review resolved duplicate Home keys and missing cancellation (BP-TEST-005, BP-TEST-007). No open findings. cargo fmt --all -- --check, cargo clippy --locked -p yaai-tv --all-targets -- -D warnings, cargo test --locked -p yaai-tv, bin/lint apps/tv, bin/doc-links check and gradle -p apps/tv assembleDebug testDebugUnitTest --offline passed. Logs in work/t123-*.log. Private Cargo debug output 20,668,652 KiB retained below threshold.
