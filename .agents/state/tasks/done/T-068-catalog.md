# T-068: Expose cancellable merged category discovery and paged content via Rust search bridge including collections

- Goal: G3
- Agent: TV implementation
- Oracle: Scoped unit tests and TV remote walkthrough of objective
- Attempts: 2/3
- Depends on: none
- Children: none

## Objective

Expose cancellable merged category discovery and paged content via Rust search bridge including collections.

## Done when

- [x] Expose cancellable merged category discovery and paged content via Rust search bridge including collections
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: Rust TV library, provider adapters and corresponding specs only.
- Governing references: tv-library, identity, plex-source, jellyfin-source.
- Evidence and artifact locations: work/t69/ and handoff/2026-12-12-unified-library.md

## Questions

Append dated questions, options, recommendations and answers.

## Attempt log

Append attempts, validations, escalations and closure per docs/agents.md.
2026-12-12 attempt 1, Codex Astra worker. Extend the generation-scoped search slots for dynamic merged browsing and authenticated folder handles. Run cargo test and clippy on yaai-tv and both providers and cross-check Android.

2026-12-12 attempt 1 evidence. Rust changes in apps/tv/src/library.rs and library/{bridge,catalog,jellyfin,plex,search}.rs, packages/jellyfin-source/src/{catalogue,lib}.rs, packages/plex-source/src/server.rs and server/tests.rs. Updated the three governing source and worker specs first. Existing identity policy retains ambiguous or unsupported releases individually. Category names follow configured provider order with discovered Collections last. Prefer a valid resume, then known higher picture height, then duration. Preserve original source offsets for switching. In-flight blocking HTTP calls finish under existing deadlines. Cancellation suppresses their results and skips further reads.

The initial disconnected fixture lacked a profile and failed its expected Connect result. Created a disposable profile before testing the no-grant path. Changes review against Rust, errors, async, ownership, modules, data boundaries, security, performance and testing fixed BP-RUST-092 (an older loan could replace an absent branch), BP-DATA-006 (grant changes and paging require scoped handles) and BP-TEST-007 (coverage for stale responses, branches, collection membership and nested paths). No outstanding review findings. cargo fmt --all -- --check, cargo clippy -p yaai-tv -p yaai-plex-source -p yaai-jellyfin-source --all-targets -- -D warnings, cargo clippy --target x86_64-linux-android -p yaai-tv -- -D warnings, cargo test -p yaai-tv -p yaai-plex-source -p yaai-jellyfin-source (57 TV, 59 Plex, 54 Jellyfin) and bin/doc-links check docs/specs/{tv-library,plex-source,jellyfin-source}.spec.md succeeded. target/debug 20634236 KiB. Ready for independent validation. No device or authenticated network checks in worker scope.

2026-12-12 validation failed. Paginating could discard an earlier page after timeout. Distinct same-name shows were grouped before validating the series ID and continuation requests skipped cancellation. Attempt 2, Codex Astra worker. Test merged partial continuation, same-title series and interrupted pagination. Retain the prior response across the loan, group within the provider by series ID and gate continuation reads on cancellation. Scope extended to mixed.rs.

Attempt 2 evidence. BEFORE cargo test -p yaai-tv --lib reproduced all three regressions. The partial failure reported “Plex rows lost”, a cancelled continuation consumed one unexpected request and the two verified shows plus a local group collapsed into one Delta. AFTER fixes in catalog.rs, mixed.rs, jellyfin.rs, plex.rs and search.rs, the same tests and access-denial coverage passed. Updated tv-library.spec and archived its prior Discovery paragraph. BP-TEST-005/007, BP-RUST-092, BP-DATA-006/033/034 reviewed. A continuation retains the authenticated prior page only on a retryable error, never on denial or after disconnect. Cancellation checked in the loan. Title and series ID gate folder and suggestion grouping. No open self-review findings.

cargo fmt --all -- --check, cargo clippy -p yaai-tv -p yaai-plex-source -p yaai-jellyfin-source --all-targets -- -D warnings, cargo clippy --target x86_64-linux-android -p yaai-tv -- -D warnings, cargo test -p yaai-tv -p yaai-plex-source -p yaai-jellyfin-source (61 + 59 + 54), git diff --check on scope, and bin/doc-links check on all three specs and archived paragraph succeeded. work/t69/lint.log has no Rust findings, only unrelated .claude script lint. target/debug 21019252 KiB above threshold, orchestrator notified to clean at idle. Ready for independent recheck.

2026-12-12 independent Codex GPT-6 validation. Attempt 2 PASS. All 174 TV and provider tests passed including retry, cancellation and series identity.
Combined Rust cleanup at handoff measured 21007272 KiB before and 0 KiB after dev cleanup.
