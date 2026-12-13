# T-081: twitch

- Goal: G3
- Agent: twitch implementation
- Oracle: cargo test -p yaai-tv and Android unit tests, see objective
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Integrate Twitch device grants, followed streams, game directories and recently watched channel lookups for Vision Live.

## Done when

- [x] Offline fixtures demonstrate grants, failure isolation, pagination and feed mapping per docs/specs/twitch.spec.md
- [x] cargo test -p yaai-profile-store verifies migrations, isolated Twitch grants, rotation and removal.
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: apps/tv/src/twitch.rs, twitch/, docs/specs/twitch.spec.md, own records, packages/profile-store, docs/specs/profile-store.spec.md and its history only.
- Governing references: ADR 0021, Twitch API reference, docs/specs/twitch.spec.md.
- Evidence and artifact locations: work/streams and the Live handoff.

## Questions

## Attempt log

2026-12-12 attempt 1, implementation, Codex gpt-6.3-astra. Document, implement and test a worker-only Helix adapter. Public device authorization keeps secrets off the device build. Request only user:read:follows because T-083 uses anonymous chat.

2026-12-12 attempt 1 continued. T-080 extended scope to per-profile Twitch grants. Added migration 20261212000004, exact-key load, replace and removal, and restart, upgrade, validation and provider isolation cases. Code review fixed the discarded byte count flagged by the compiler and aligned the artwork path checks and fixtures with the TV loader (BP-DATA-003, BP-SEC-017). Data review matched profile-store Provider grants and BP-STORE-004, 005, 010, 011, 017, 023, 025. Single indexed lookup and atomic upsert on the worker, no per-item storage calls. No open findings in assigned scope.

Evidence: cargo test -p yaai-profile-store -p yaai-tv --quiet passed 23 and 102, one existing TV test ignored. cargo clippy -p yaai-tv --all-targets -- -D warnings and equivalent yaai-profile-store check passed. rustfmt --edition 2024 --check apps/tv/src/twitch.rs, cargo fmt -p yaai-profile-store -- --check, scoped oxfmt and bin/doc-links check docs/specs/twitch.spec.md docs/specs/profile-store.spec.md passed. No real grant used. Next: integrated TV testing and independent review by T-080. Orchestrator owns combined cleanup. target/debug measured 18,315,420 KiB during integration.

2026-12-12 independent validation PASS, Codex, attempt 1. Offline profile-store and TV tests passed for migration, isolation and pagination. See ffc5c59 and work/streams/activation.log. The emulator received a real challenge. Account approval and real token rotation remain unverified. Combined cleanup in T-080.
