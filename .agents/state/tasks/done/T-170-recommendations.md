# T-170: Personalized running time shelves

- Goal: G1
- Agent: main Codex
- Oracle: cargo test -p yaai-tv lengths and inspect action 56 from the signed account through registration.
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Group the viewer’s YouTube suggestions by running time on Videos.

## Done when

- [x] Only signed Home recommendations feed the three shelves in provider order within each duration.
- [x] Keep the bounds, exclusions, deduplication and independent browsing cursors. Update the screen and spec.

## Notes / evidence

Scope is the TV worker, running time tests, YouTube Home screen and source contract. No change to subscriptions or layout.

## Questions

None.

## Attempt log

2026-12-24 main Codex Astra attempt 1. Read beyond the visible Home page with a bounded budget. Base 8676d6aa.

cc9474d1 documented the source. ac46a9d changed apps/tv/src/lengths.rs and apps/tv/src/youtube/home.rs.
cargo test --locked -p yaai-tv -p yaai-youtube-source passed 309 with one unrelated ignored test. cargo build --locked --target x86_64-linux-android -p yaai-tv, host cargo clippy -p yaai-tv --all-targets -- -D warnings, cargo fmt --all -- --check and bin/doc-links check passed. Android Clippy reported 33 errors on unchanged lines, including the existing tile assignment. Logs in work/t170. Self-review against Rust, ownership, errors, module design, boundaries and testing found no new issues (BP-RUST-064, BP-RUST-071, BP-TEST-005). Private debug output measured 21108092 KiB. Checked dry run and cleaned dev profile to zero.

### Validation 2026-12-24, Codex Astra, attempt 1, PASS

Independent reviewer checked the diff from 8676d6aa, reproduced cargo test -p yaai-tv lengths (3 passed) and traced action 56. Signed Home only, stable grouping and exclusions, independent cursors and no fallback. No device or live account check.
