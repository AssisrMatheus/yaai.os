# T-097: shelf-order

- Goal: G3
- Agent: Codex orchestrator
- Oracle: Gradle TV tests and debug APK build pass
- Attempts: 2/3
- Depends on: none
- Children: none

## Objective

Save independent shelf order for each Home scope in Settings and restore it per viewer.

## Done when

- [x] Save independent shelf order for each Home scope in Settings and restore it per viewer.
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions:
- Governing references:
- Evidence and artifact locations:

## Questions

Append dated questions, options, recommendations and answers.

## Attempt log

2026-12-13 Codex attempt 1. Update governing docs, implement and verify in TV and associated packages.
2026-12-13 Codex attempt 2. Fixed first-row navigation, source and art anchor, Library return, Live removal and bounded dynamic keys after validation.

Independent attempt 2 PASS. 133 Rust tests passed, one ignored. Gradle tests, debug build and emulator browse instrumentation passed. Verified move on emulator. IDs compacted for dynamic labels. Workspace lint has unrelated skill errors.

Debug cleanup pass 20635276 KiB, retained below threshold.
