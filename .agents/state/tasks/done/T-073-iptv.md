# T-073: iptv

- Goal: G3
- Agent: iptv implementer
- Oracle: cargo test -p yaai-tv and Android debug build, exercise guide on emulator
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Implement iptv per live TV contract below.

## Done when

- [x] Contract exercised with synthetic provider data
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: TV iptv module, TV Cargo manifest, Cargo.lock and this log only.
- Governing references: docs/specs/live-tv.spec.md#sources, docs/best-practices/SKILL.md.
- Evidence and artifact locations: reproducible offline Rust tests in the iptv module.

## Questions

Append dated questions, options, recommendations and answers.

## Attempt log

Append attempts, validations, escalations and closure per docs/agents.md.
Own apps/tv/src/iptv.rs and iptv/, apps/tv/Cargo.toml and Cargo.lock. Load M3U/Xtream, grouped variants, XMLTV, VOD, errors. Tests.

2026-12-12 attempt 1, Codex Astra implementation. Added apps/tv/src/iptv.rs and iptv/{lineup,xmltv,xtream,tests}.rs, apps/tv/Cargo.toml and Cargo.lock. Reused locked HTTP, serde, gzip, XML and date libraries. Private requests return only failure keys at the shell boundary. The orchestrator supplies UTC seconds to schedule to avoid ambient time (BP-RUST-075). The Xtream query exception is documented in the source contract. The provider adapter does not log URLs, send a referer or follow TLS downgrades.

An initial integrated compile encountered other incomplete modules. After integration, a 3,000-stream fixture caught bare channel 720 being misclassified as resolution. Fixed by preserving bare numbers and tested 2,000 distinct stations. Verified reducing the schedule horizon before evicting current shows under a small test budget. cargo test --locked -p yaai-tv iptv passed 9/9 and cargo test --locked -p yaai-tv passed 80/80. rustfmt --edition 2024 --check apps/tv/src/iptv.rs, scoped bin/doc-links check and cargo clippy --locked -p yaai-tv --lib -- -D warnings passed. All-target Clippy reported two formatting findings in live.rs only, routed to the orchestrator. yaai-code-review covered BP-SEC-007/019, BP-RUST-059/075, BP-DEPS-001/014, BP-PERF-005/012 and BP-TEST-002/019. No provider findings remain. Orchestrator owns device and real-source verification. No account access by this worker.

2026-12-12 continuation of attempt 1, filters and large catalogues. Preserved provider headings and display-title handling. Expanded iptv.rs, lineup.rs, titles.rs, xtream.rs and tests.rs. Region prefers explicit country, then provider prefixes. Language requires metadata. Category prefers the active heading. The 150,000-stream ceiling excluded the observed 162,593-entry catalogue. Raised to 250,000 per collection with separate retained-text accounting (128 MiB), retained the 512 MiB decoded response bound, and removed the movie grouping map. Explicit gzip negotiation and split signature reads are covered. cargo test --locked -p yaai-tv iptv -- --include-ignored passed 13/13 including the synthetic 162,593-row streaming regression. Provider rustfmt, diff and scoped doc-links checks clean. All-target Clippy reported only live.rs:286/314/315 outside this scope. Review BP-DATA-001/014, BP-PERF-005/012 and BP-RUST-060 found no outstanding provider issues. Device tests belong to the orchestrator.

### Validation 2026-12-12, Codex Astra, attempt 1, PASS

- From a5405be, independent validation passed the provider, guide and native view checks. See T-072 for the session issues and corrections. Cargo TV tests include the large synthetic movie fixture. Integrated Android debug build and unit tests passed. See work/live/build6.log, restored12.png, expanded12.png, compact12.png and simple12.png. No physical playback claims.
