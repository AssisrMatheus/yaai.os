# T-072: live-tv

- Goal: G3
- Agent: live-tv implementer
- Oracle: cargo test -p yaai-tv and Android debug build, exercise guide on emulator
- Attempts: 4/4
- Depends on: none
- Children: T-073, T-074, T-075

## Objective

Implement live-tv per live TV contract below.

## Done when

- [x] Contract exercised with synthetic provider data
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Scope includes TV entry, guide, playback, source forms and reminders. Excludes recording.
- Governing references are docs/screens/live-tv.screen.md and docs/specs/live-tv.spec.md.
- Evidence under work/live.

## Questions

Append dated questions, options, recommendations and answers.

## Attempt log

Append attempts, validations, escalations and closure per docs/agents.md.
Integrate navbar, player, profile setup and reminders. Down keeps video playing. Accept reminder switches, dismiss preserves.

### Validation 2026-12-12, Codex Astra, attempt 1, FAIL

- Base a5405be. Independent validation found cold reminder loss, premature source replacement, wrong retry collection and cancel losing the previous guide.

### Attempt 2, 2026-12-12, Codex Astra

- Preserve the last working provider through validation, defer reminders while loading, retry the requested collection. Exercise with live session tests, including source replacement.
- Revised screen contract. Scroll navbar and feature separately. Keep the toolbar, seven rows while browsing and three with preview. Reuse Vision controls and ease. See work/live/all6.log, build6.log and emulator captures under work/live.

### Validation 2026-12-12, Codex Astra, attempt 2, FAIL

- Base a5405be. Synthetic cases passed but a replaced account retained the previous preview. Retrying after a failed stream lost the station ID and reminder suppression.

### Attempt 3, 2026-12-12, Codex Astra

- Emit a replacement event only after persistence, release the prior player and let the guide schedule a new preview. Hold a failed station separately until ready, stop, retune or replacement. Added both regression cases. work/live/test10.log and build6.log. CBC News HD renders in preview9, watch9, compact9 and simple9. Emulator 4K decoding is unreliable.

### Validation 2026-12-12, Codex Astra, attempt 3, FAIL

- T-073 to T-075 passed. Both prior fixes and 94 tests passed. A movie request made on the old account while validating a replacement could finish after source commit and publish to the new profile. Independent review identified the race while integration continued. Move to blocked for architecture review. Proposed boundary is the successful source save, with a delayed movie regression in live/tests.rs.

### Architecture decision 2026-12-12, Codex Astra

- The old movie request shared the candidate generation until save. The architecture reviewer authorized one focused independent revalidation of the correction. Preserve all three failures. Advance generation after save and before schedule loading. Failed saves roll back. Obsolete workers retain a bounded slot until drained.
- Added a late movie result to the replacement regression. work/live/race.log and final-tv.log passed. BP-RUST-092 and BP-STATE-025.

### Focused revalidation, attempt 4

- Review only the account boundary and delayed-result case against a5405be and the prior findings.

### Validation 2026-12-12, Codex Astra, attempt 4, PASS

- Independent reviewer checked the staged account transition against a5405be. All seven session tests passed offline. Successful replacement advances generation before schedule load, failed save restores prior guide and late movies cannot populate the new account. Accepted c75134f.
- Self-review covered BP-MOTION-002/005/010/011, BP-NAV-012, BP-STATE-025, BP-PERF-014, BP-RUST-060/092 and BP-SEC-019. Reused collection motion, disabled automatic preview in reduced motion, muted initial preview, bound scrolling to one surface and guarded stale results. Source transport exception is documented in the TV spec. No open findings in scope.
- Rust workspace tests, Clippy with warnings denied, rustfmt, Android debug and unit tests, pnpm format check, typecheck and test, scoped lint and doc-links passed. pnpm lint still reports 175 existing findings under .claude skills. See handoff for limitations.

- Combined T-072 to T-075 cleanup. Private target/debug measured 21,653,068 KiB. Checked dry run, cleaned disposable dev artifacts to zero and rebuilt commit tooling. Final measured size 371,808 KiB.
