# T-045: Plex server alternatives

- Goal: G3
- Agent: Claude Opus 5.5
- Oracle: cargo test --offline -p yaai-plex-source and scoped all-target Clippy
- Attempts: 0/3
- Depends on: T-043
- Children: none

## Objective

Add PlexServerClient::alternative(&ItemKey, session: &str, delivery: Delivery) -> Result<String, PlexError> and stop_encoding(&str) for one exact UUID. Use first media part only when identical to direct (reject other indices). Delivery::{Remux,ConvertAudio,ConvertVideo}. Decision then validated HLS address, no credential query, burn-in, global state changes or implicit conversion. Stop rejected decisions if needed. Parent owns app and manifests. Follow T-043 and upstream.

## Done when

- [ ] Typed safe URLs and response validation, fail closed against unexpected decisions, deterministic offline tests, unchanged direct calls and documented coupling.
- [ ] Only packages/plex-source/src/ and docs/specs/plex-source.spec.md and this attempt log. No external dependencies, devices, network, credentials or commits.
