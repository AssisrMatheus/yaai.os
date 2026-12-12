# T-020-plex: catalogue matching evidence

- Goal: G3
- Agent: plex source worker
- Oracle: cargo test -p yaai-plex-source and all-targets Clippy pass
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Retrieve scoped provider identity evidence for plex library, resume and search item records. Parent owns TV mapping and merging.

## Done when

- [x] Offline tests for provider IDs, ambiguous or invalid evidence, version and edition handling, episode positions, real request parameters.
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: packages/plex-source, docs/specs/plex-source.spec.md and assigned log. No device, services, accounts or credentials.
- Governing references: docs/specs/identity.spec.md and docs/specs/plex-source.spec.md
- Evidence and artifact locations: packages/plex-source/src/server/tests.rs and tests/fixtures, vendor/Rivulet/RivuletCore/{Plex/PlexNetworkManager,Models/Plex/PlexMetadata}.swift

## Questions

Append dated questions, options, recommendations and answers.

## Attempt log

Append attempts, validations, escalations and closure per docs/agents.md.

### 2026-12-12 attempt 1 · Plex worker · OpenAI GPT-6

Document the selection, then extract item evidence in the shared listing path and exercise every request through the scripted transport. Rivulet uses includeGuids=1 and editionTitle. Keep version absent because a local media ID cannot identify a release.

Changed docs/specs/plex-source.spec.md, packages/plex-source/src/{server,wire,server/tests}.rs and tests/fixtures/{search,children,continue-watching}.json. The scripted transport checks real route parameters and item fields. Plex may omit GUIDs or indexEnd. Only the optional indexEnd input was simulated without an example from the local clients. No live server check.

Code review in changes mode covered Rust, errors, ownership, module design, data boundaries and testing (BP-RUST-059/062/064, BP-MOD-006, BP-DATA-021/028, BP-TEST-007/013). One finding fixed, zero open. BP-RUST-062 (100) in ExternalIds::parse previously let `_ => continue` skip a malformed scheme alongside a valid ID. Check syntax first and pin the whitespace case. Also fixed four Clippy rustdoc backtick errors.

Final commands exited 0. `cargo fmt -p yaai-plex-source -- --check`, `cargo test --offline -p yaai-plex-source` (23 passed), `cargo clippy --offline -p yaai-plex-source --all-targets -- -D warnings`, `bin/doc-links check` (zero findings) and scoped `git diff --check`. Ready for independent validation by orchestrator assignment.

### Validation 2026-12-12 Google Gemini 4 Neon attempt 1 PASS

0e700c4 diff. 23 tests, scoped Clippy, fmt, doc-links, diff check passed. Verified includeGuids on all four listing paths, item scope, conflicting and malformed evidence, edition and episode spans. Live GUID coverage remains with T-003. Closed by orchestrator.
