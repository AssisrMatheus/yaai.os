# T-030: YouTube playlist and channel controls

- Goal: G3
- Agent: Codex
- Oracle: cargo test --offline -p yaai-youtube-source, scoped Clippy with -D warnings, fmt, doc-links
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Extend the existing YouTubeClient for signed TV video playlist membership, adding and removing via a real picker, and for subscription state and subscribe/unsubscribe for the exact channel of a video. Consult vendor/MediaServiceCore and SmartTube only as references. Expose channel and available publication/view metadata from the same response. Verify changes by readback, reject ambiguous identity and absent state, never leak opaque tokens. Keep prior API compatibility and use no new dependencies.

## Done when

- [x] Typed API, truthful failure behaviour, identity isolation and offline tests.
- [x] Spec updated, oracle clean, self-review completed.

## Notes / evidence

May write packages/youtube-source/src/{lib,tv}.rs, src/tv/actions.rs and tests/fixtures/actions* under that package, docs/specs/youtube-source.spec.md and this task log only. No other edits, network, devices, auth, browsers or commits.

### 2026-12-12 attempt 1 — implementation, OpenAI Codex GPT-6

Plan: extend the source spec, implement typed options and channel reads, check edits against fresh reads with an offline transport fake. Bind each returned item to the video and target so a caller cannot supply a different ID on mutation.

Changed `docs/specs/youtube-source.spec.md` first, then `packages/youtube-source/src/{lib.rs,tv.rs,tv/actions.rs}`. SmartTube's VideoMenuPresenter uses a channel ID. MediaServiceCore's ActionsApiHelper uses empty parameters when no notifications are requested. Its get_add_to_playlist and next/v2 fixtures identify direct playlist commands, primary video metadata and owner. No external payloads copied.

Evidence in `packages/youtube-source/src/tv/actions.rs` tests. Initial compilation caught an unconsumed mutation response and a fixture delimiter. Clippy caught assertions in Result-returning tests. Fixed all three before final checks. With CARGO_NET_OFFLINE=true all commands below exited 0.

- `cargo test --offline -p yaai-youtube-source` passed 77 tests including four action cases, 0 failed.
- `cargo clippy --offline -p yaai-youtube-source --all-targets -- -D warnings`, `cargo fmt -p yaai-youtube-source -- --check` and `RUSTDOCFLAGS="-D warnings" cargo doc --offline -p yaai-youtube-source --no-deps --document-private-items` passed.
- `bin/doc-links refs docs/specs/youtube-source.spec.md`, `bin/doc-links check docs/` and `bin/doc-links check` each found zero issues.

Code review (changes) covered Rust, errors, ownership, module design, data boundaries, security, testing and code organisation. Checked BP-RUST-002/044/059/062/064/075, BP-MOD-006/016, BP-DATA-001/013/019, BP-SEC-017/019, BP-TEST-006/013/016 and BP-ORG-004. One finding fixed (BP-DATA-001, confidence 100). A playlist command containing both addedVideoId and removedVideoId could previously pass the one-field check. validate_edit now compares all three action fields with the generated command, with a regression case in rejects_ambiguous_picker. Zero open findings.

Next: independent validation and parent UI integration. Offline evidence cannot establish that the current signed provider still uses the reference layout. No live account or device checks in this scope.

### Validation 2026-12-12 Antigravity Gemini 4 Neon High attempt 1 PASS

eff8566. Independent offline 77 tests, Clippy, fmt, rustdoc, links and diff checks passed. Checked private video-bound targets, duplicate IDs, conflicting endpoints, ambiguous state, readback, TV fixture layout. Music-specific metadata layout outside supported scope. Parent observed signed primary channel and 65 playlists, no mutation.
