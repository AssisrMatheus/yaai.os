# T-067: Add YouTube Lives and place clock after profile name

- Goal: G3
- Agent: TV implementation
- Oracle: Scoped unit tests and TV remote walkthrough of objective
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Add YouTube Lives and place clock after profile name.

## Done when

- [x] Add YouTube Lives and place clock after profile name
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: YouTube TV feed and adapter, sidebar, header, gallery and localized messages. Integration owns device checks and shared Library edits.
- Governing references: docs/screens/youtube-home.screen.md, docs/specs/youtube-source.spec.md and docs/screens/tv-home.screen.md.
- Evidence and artifact locations: work/t69/ and handoff/2026-12-12-unified-library.md

## Questions

None.

## Attempt log

2026-12-12 attempt 1, Codex Astra. Reuse TV Home shelves for the native Live destination confirmed by MediaServiceCore. Keep the top left name and clock together with room for tabs. Scope covers YouTube TV adapter, collection routing, TV catalogues and header layout. See docs/screens/youtube-home.screen.md, docs/screens/tv-home.screen.md and docs/specs/youtube-source.spec.md. Device checks owned by integration.

Checks passed for `cargo test --locked -p yaai-youtube-source -p yaai-i18n --all-targets` (155 tests), the same packages with clippy and warnings denied, cargo fmt, bin/lint on both, scoped bin/doc-links check, AAPT2 home layout compilation, all three generated TV locale resources and cargo check --locked --target x86_64-linux-android -p yaai-youtube-source. During parallel edits the Android yaai-tv cargo check reported only unused Library items awaiting integration. Review covered BP-NAV-003/012/013, BP-I18N-001/010, BP-DATA-015/029, BP-TEST-006 and INV-UI-006. No open findings on this slice. Check the collection-loading gallery, long names, Lives preview, grid entry, Back, and Search after Lives on the integrated build.

2026-12-12 independent Codex GPT-6 validation. Attempt 1 PASS. Shield Lives preview, entry, Back and Search. Follow-up aligned clock and profile baselines, checked in BrowseCheck and sh-aligned.png.
Combined Rust cleanup at handoff measured 21007272 KiB before and 0 KiB after dev cleanup.
