# T-045: Plex server alternatives

- Goal: G3
- Agent: Claude Opus 5.5
- Oracle: cargo test --offline -p yaai-plex-source and scoped all-target Clippy
- Attempts: 2/3
- Depends on: T-043
- Children: none

## Objective

Add PlexServerClient::alternative(&ItemKey, session: &str, delivery: Delivery) -> Result<String, PlexError> and stop_encoding(&str) for one exact UUID. Use first media part only when identical to direct (reject other indices). Delivery::{Remux,ConvertAudio,ConvertVideo}. Decision then validated HLS address, no credential query, burn-in, global state changes or implicit conversion. Stop rejected decisions if needed. Parent owns app and manifests. Follow T-043 and upstream.

## Done when

- [x] Typed safe URLs and response validation, fail closed against unexpected decisions, deterministic offline tests, unchanged direct calls and documented coupling.
- [x] Only packages/plex-source/src/ and docs/specs/plex-source.spec.md and this attempt log. No external dependencies, devices, network, credentials or commits.

## Attempt 1

Implementation sub-agent (Claude Opus 5.5). Spec first: docs/specs/plex-source.spec.md gains `### Server alternatives`, a Direct playback scoping sentence, an unavailable-alternative error and a universal-transcoder coupling. Code: new src/server/alternative.rs (`Delivery`, `PlexServerClient::alternative`, `PlexServerClient::stop_encoding`), decision wire types in wire.rs, `PlexError::NoAlternative` in lib.rs, test helpers in server/tests.rs widened to `pub(super)`, tests in src/server/alternative/tests.rs. Upstream followed: Moonfin b01c250 plex_playback_api.dart (decision then start.m3u8 on one query, `subtitles=none`, `X-Plex-Platform=Generic`, `add-transcode-target` profile, `%20` encoding, stop by `session`) and Rivulet de00a5e (decision before playlist, per-stream `decision`/`codec`). Decisions: fresh metadata read; only media 0 part 0 when it is the safe direct part with a video track, else `NoAlternative` without a decision; session is a hyphenated UUID sent verbatim; one shared token-free query; decision accepted only for the requested rating key, part `transcode`, video present, audio present exactly when the part has audio, copy/transcode per delivery with converted codecs `h264`/`aac`, and no subtitle stream at all (fail closed against burn-in); any rejected, malformed or failed decision triggers one best-effort stop and returns the original error. No PUT of part selections, no credentials in URLs. Checks: `cargo test --offline -p yaai-plex-source` 35 passed (8 new); scoped all-target Clippy `-D warnings` clean; `cargo fmt -p yaai-plex-source --check` clean; rustdoc clean; `bin/doc-links check` 0 findings; yaai-code-review 2 findings fixed (BP-TEST-009 INV id on the burn-in test; fail-closed dropped-audio decision), discard comments added (BP-RUST-051). Open for parent: TV worker wiring and fallback order, attempt cancellation and `stop_encoding` for every abandoned session, device verification that PMS answers with the expected stream decisions and accepts header-only auth on the child playlist and segments (T-003).

### Validation 2026-12-12, Codex Astra, attempt 1, FAIL

35 tests, Clippy and doc-links passed. Malformed original rows could hide audio, general decision code ignored, stop reads bounded body contrary to description.

## Attempt 2

Parent checks general success and strictly decodes every stream. Tests cover refusal with otherwise valid decision and malformed audio alongside video. Document bounded discard. 35 passed, Clippy and links clean.

### Validation 2026-12-12, Gemini 4 Neon High, attempt 2, PASS

37a58a5, all 35 tests, scoped Clippy and doc-links passed. Verified strict original audio rows, refusal despite valid streams, stop contract, handling of credential-free addresses and failed decisions. Parent follow-up b4f4199 permits explicit ignore only and tested burn, copy, unknown and empty. 36 passed.
