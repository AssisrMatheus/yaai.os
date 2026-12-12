# T-013: search

- Goal: G3
- Agent: search worker
- Oracle: cargo test and clippy for owned package, inspect real implementation and deterministic edge tests
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Extend real signed-in YouTube source with search and subscriptions, continuation support and provider fixtures. Own packages/youtube-source/src and docs/specs/youtube-source.spec.md.

## Done when

- [x] Objective covered by deterministic tests and governing spec
- [x] Scoped checks and self-review pass

## Notes / evidence

Parent T-003 owns workspace registration, lockfile, spec index, live checks and integration. Follow docs/architecture/layers.md. No hardware, server, credentials or browser access.

## Questions

None pending.

## Attempt log

2026-12-12 worker Codex Astra medium attempt 1. Follow SmartTube MediaServiceCore SearchApiHelper, SearchResultHelper, BrowseHelper and upstream TV fixtures. Restrict search to the main shelf and subscriptions to the upload grid or untitled three-wide upload shelves. Follow only the requested list's own cursor.

2026-12-12 attempt 1 continued. Changed `packages/youtube-source/src/{lib.rs,tv.rs,tv/feeds.rs}` and `docs/specs/youtube-source.spec.md`. The new signed-in methods return VideoPage and report InvalidQuery for blank input. Filtered feeds retain only list-owned cursors.

- `cargo test --locked --offline -p yaai-youtube-source` passed all 29 host tests, including four new fixture tests in `src/tv/feeds.rs`. `cargo clippy --locked --offline -p yaai-youtube-source --all-targets -- -D warnings` passed on the host and with `--target armv7-linux-androideabi`. `cargo build --offline --locked -p yaai-youtube-source --target armv7-linux-androideabi` passed with the T-010 toolchain. Scoped fmt, rustdoc with warnings denied, doc-links and spec oxfmt exited 0.
- Extra local replay using a temporary offline test against `vendor/MediaServiceCore/youtubeapi/src/test/resources/` passed. `search/2023.12.2_search.json` returned 7 video results from the first shelf. `browse/tv/` samples 2023.02.12_browse_subs_tv, 2025.08.22_subscriptions, 2025.08.22_subscriptions_continuation and 2026.02.21_subscriptions returned 15 uploads each. All five returned feed cursors. Kept only reduced synthetic fixtures in code to avoid requiring vendor checkouts.
- Self-review found no open issues against Rust, errors, ownership, modules, security, layers, boundaries and testing. Checked INV-PRODUCT-001, BP-RUST-044/059/064, BP-MOD-016/024, BP-DATA-013/018/019/032 and BP-TEST-006/013. Filters depend on TV layouts and may omit uploads if provider rows change. T-003 owns integration, fresh validation and live checks. No live access used.

### Validation 2026-12-12, Codex Astra, attempt 1, PASS

Independent review of 4b80521 at e9e1c5a. All 43 source tests and clippy passed. Confirmed search and subscription continuation, filtering, blank input and error behavior. T-003 owns account and TV integration. Debug build retained at 3191612 KiB.
