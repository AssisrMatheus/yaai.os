# T-060: Vision Home library shelves

- Goal: G3
- Agent: Home library shelves implementer
- Oracle: TV unit tests and interaction review against the assignment
- Attempts: 2/3
- Depends on: none
- Children: none

## Objective

Vision Home library shelves per assignment in mailbox.

## Done when

- [x] All assigned interactions meet mailbox criteria
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions:
- Governing references:
- Evidence and artifact locations:

## Questions

Append dated questions, options, recommendations and answers.

## Attempt log

Append attempts, validations, escalations and closure per docs/agents.md.
2026-12-12 Codex, implementation attempt 1 continuation assigned by orchestrator. Extend Plex and Jellyfin play replies with optional provider year and logo plan. Preserve shelf changes. Verify direct and queued resolution with focused Rust tests. Parent owns Android build and device checks.
2026-12-12 Codex, metadata slice READY FOR VALIDATION at e96c61b plus working edits. Updated docs/specs/tv-library.spec.md and apps/tv/src/library.rs, library/{bridge,plex,jellyfin}.rs. Fresh Plex data falls back to same-item card year and logo. Jellyfin uses its resolved provider item. Both support direct and queued play. Missing fields are null. No added network reads. Host checks passed cargo test --locked -p yaai-tv (45), cargo clippy --locked -p yaai-tv --all-targets -- -D warnings (after fixing the fake origin lifetime), scoped rustfmt --check, bin/doc-links check docs/ and scoped git diff --check. yaai-code-review changes mode checked BP-RUST-004/049/064, BP-MOD-007, BP-DATA-006, BP-SEC-019 and BP-TEST-006, no open findings. Android bridge compilation, hardware and separate shelf acceptance remain with parent.

2026-12-12 Codex implementation attempt 2 READY FOR VALIDATION at e96c61b plus working edits. Parent validation found attempt 1 omitted mixed discovery. Changed docs/specs/tv-library.spec.md#discovery, apps/tv/src/library.rs, library/{mixed,bridge,search,plex,jellyfin}.rs. Default Home mixed merges first pages by shelf while retaining source indices. Exact provider show titles group recent episodes into local folders. Same-name series may share a folder because episode metadata lacks a series key. Suggestions use recent episodes from shows present on the same server’s resume or recent history pages, excluding exact known keys. Empty shelves are omitted.

cargo test --locked -p yaai-tv passed 50 including mixed playback, folders, queue rejection, cross-provider mapping, partial and revoked access. cargo clippy --locked -p yaai-tv --all-targets -- -D warnings, scoped rustfmt --check, bin/doc-links check docs/ and scoped code links, git diff --check passed. yaai-code-review changes mode checked rust, rust-errors, rust-ownership, module-design, data-boundaries, security and testing. BP-RUST-017 replaced internal shelf strings with Group, BP-TEST-007 added denial and recovery coverage. BP-MOD-007, BP-RUST-005, BP-DATA-006, BP-SEC-019 reviewed, zero open findings. Parent owns Android build, Kotlin visibility/selection, device checks and acceptance.

2026-12-12 PASS and closed by Codex. Acceptance reviewer passed the corrected mixed shelf and metadata paths. See ec208b7, cargo test --workspace and work/vision/viewer75.png. Physical season image fallback still needs a missing-art fixture.
