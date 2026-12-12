# T-035: YouTube discovery metadata

- Goal: G3
- Agent: Codex
- Oracle: cargo test --offline -p yaai-youtube-source, cargo check --offline -p yaai-native, scoped Clippy
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Provide presenter-ready metadata from signed YouTube TV tiles without an additional network call. On Video add public optional String fields channel, published, views, duration. Keep Video::new compatible. Do not show unrelated or guessed labels. Consult upstream vendor MediaServiceCore and existing fixtures, preserve Unicode, filter badges/untrusted text and test missing or ambiguous forms. Document exact coupling.

## Done when

- [x] Fields mapped and tested from realistic TV fixtures, no extra calls or copied provider data.
- [x] Scoped checks, doc links and self-review clean.

## Notes / evidence

Own only packages/youtube-source/src/{tv,lib}.rs, packages/youtube-source/tests/fixtures/tile*.json, docs/specs/youtube-source.spec.md and this task file. No Git writes, device, browser, credentials, network, cleanup or other files. Report any downstream build breaks to me.

### 2026-12-12 · Attempt 1 · Codex worker (OpenAI GPT-6)

Plan: document the two-line TV layout, implement optional display labels, verify synthetic fixtures and scoped checks. MediaServiceCore V2 Metadata treats these as generic lines, so require structural evidence and keep unknown combinations absent.

Changed `docs/specs/youtube-source.spec.md`, `packages/youtube-source/src/{lib,tv}.rs`, `packages/youtube-source/tests/fixtures/tile.json` and this record. Video now has public channel, views, published and duration display labels as optional strings. The synthetic fixture and tests cover localized text, badges, missing and malformed options, live counters and invalid clocks. No additional requests. Unknown layouts lose optional metadata.

Evidence from the working tree at 28bee04, after correcting unused result diagnostics in the optional text checks:

- `cargo test --offline -p yaai-youtube-source --quiet` exited 0, 79 passed. `cargo check --offline -p yaai-native` and `cargo fmt -p yaai-youtube-source -- --check` exited 0.
- `cargo clippy --offline -p yaai-youtube-source --all-targets --no-deps -- -D warnings` exited 0. Including dependencies encountered a concurrent player edit in ass.rs:982 (manual_range_contains), routed to the orchestrator.
- `bin/doc-links check docs/` and `bin/doc-links check` returned zero findings. `node_modules/.bin/oxfmt --check docs/specs/youtube-source.spec.md packages/youtube-source/tests/fixtures/tile.json` passed for the spec. Fixtures are excluded by configuration and parsed by the tests. `RUSTDOCFLAGS="-D warnings" cargo doc --offline -p yaai-youtube-source --no-deps --document-private-items` and scoped `git diff --check` exited 0.
- yaai-code-review changes, Rust, errors, ownership, module design, data boundaries and testing. Checked BP-RUST-004/059/060/062/064, BP-MOD-016/024, BP-DATA-001/016 and BP-TEST-006/007/013. No open findings. Next step is independent validation.

### Validation 2026-12-12 Claude Opus 5.5 attempt 1 PASS

eb65100 equivalent diff on b0f7558. 79 tests, native check, scoped Clippy, fmt, links clean. Compared 159 upstream tiles, 111 complete and 15 without age. Ambiguous badges, live counters and unsupported layouts omit fields. Integrated 69621ef on Shield. Shared debug 9284316 KiB retained.
