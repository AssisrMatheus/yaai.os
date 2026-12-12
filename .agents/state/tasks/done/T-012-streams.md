# T-012: streams

- Goal: G3
- Agent: streams worker
- Oracle: cargo test and clippy for owned package, inspect real implementation and deterministic edge tests
- Attempts: 2/3
- Depends on: none
- Children: none

## Objective

Validate and select YouTube direct media outputs from yt-dlp JSON in Rust. Handle paired streams, single streams, manifests, avoid untrusted URLs, test ordering and fail closed. Own packages/youtube-source/src/streams.rs and docs/specs/tv-streams.spec.md.

## Done when

- [x] Objective covered by deterministic tests and governing spec
- [x] Scoped checks and self-review pass

## Notes / evidence

Parent T-003 owns workspace registration, lockfile, spec index, live checks and integration. Follow docs/architecture/layers.md. No hardware, server, credentials or browser access.

## Questions

None pending.

## Attempt log

2026-12-12 attempt 1, OpenAI GPT-6, streams worker. Specify endpoint validation and ranking, implement and test offline. Choose compatible direct pairs or complete tracks before manifest fallbacks. Keep native capability checks and covered routes explicit because a generic player locator only requires nonblank input.

Changed `packages/youtube-source/src/streams.rs`, `docs/specs/tv-streams.spec.md` and this log. Consulted SmartTube Utils.isFormatSupported and VideoLoaderController.processFormatInfo plus installed yt-dlp extractor field handling. Rust selects compatible direct recordings, HLS variants or common DASH manifests and validates the candidate via yaai-player. The worker must check request identity and authority. Endpoint metadata cannot establish actual ad absence or decoder support.

All final commands exited 0. Fixed initial tuple inference, indexing lint, extension comparison and rustdoc issues. An earlier unrelated missing VideoSurface.kt link resolved during concurrent work.

- `rustfmt --edition 2024 --check packages/youtube-source/src/streams.rs`, `cargo check -p yaai-tv --all-targets`, `cargo clippy -p yaai-tv --all-targets -- -D warnings`, `RUSTDOCFLAGS="-D warnings" cargo doc -p yaai-tv --no-deps --document-private-items`
- `cargo test -p yaai-tv` passed 12, none ignored, including eight stream tests for original audio, fallback, ordering, untrusted endpoints, malformed data, Shield selection policy, live manifests, ad and DRM flags and redaction.
- `pnpm exec oxfmt --check docs/specs/tv-streams.spec.md`, `bin/doc-links check docs/specs/tv-streams.spec.md packages/youtube-source/src/streams.rs`, `bin/doc-links check docs/`

Changes review against rust, rust-errors, rust-ownership, module-design, layers, data-boundaries, code-organization, testing and security. Checked BP-RUST-044/045/056/059/062/064/076, BP-MOD-003/006/011/016, BP-LAYER-002, BP-DATA-001/002/013, BP-ORG-004, BP-TEST-002/006/007/013 and BP-SEC-017/019. Fixed BP-DATA-002 by blocking a shared DASH manifest with an excluded representation. BP-RUST-045 justified by the no-dependency brief, with Display and Error implemented locally. Zero open findings.

Ready for independent validation. T-003 owns caller, authorised live checks and Shield output verification. No accounts, server or device accessed.

### Validation 2026-12-12, Antigravity Neon high, attempt 1, FAIL

4195a62. All 37 source tests passed. Gaps in encoded path traversal, extended VP9 SDR strings, thiserror use and audio language preference. Original commands ran before relocation to yaai-youtube-source.

### Attempt 2

Test and fix the above in yaai-youtube-source. Exercise native worker contract, especially real HLS paths with encoded URL components.

2026-12-12 attempt 2, OpenAI GPT-6, streams worker. Changed `packages/youtube-source/src/streams.rs`, `docs/specs/tv-streams.spec.md` and this log. Retained resolve's signature. Check dot segments at each of up to two percent decoding layers, preserve original signed strings, support extended SDR VP9, lower descriptive and dubbed priorities before checking original markers and use the existing thiserror dependency.

Before the fixes, `cargo test -p yaai-youtube-source streams::tests` failed the new signed path, VP9 and language checks. The isolated `cargo test -p yaai-youtube-source rejects_encoded_traversal` returned a presentation for a rejected path. Encoded delimiters require checking segment boundaries after decoding. A blanket ban on encoded characters also rejects valid HLS paths.

Final commands exited 0.

- `cargo fmt -p yaai-youtube-source -- --check`, `cargo check -p yaai-youtube-source --all-targets`, `cargo clippy -p yaai-youtube-source --all-targets -- -D warnings`, `RUSTDOCFLAGS="-D warnings" cargo doc -p yaai-youtube-source --no-deps --document-private-items`
- `cargo test -p yaai-youtube-source` passed all 41 tests, including 12 stream tests, none ignored.
- `pnpm exec oxfmt --check docs/specs/tv-streams.spec.md`, `bin/doc-links check docs/specs/tv-streams.spec.md packages/youtube-source/src/streams.rs`, `bin/doc-links check docs/`, `git diff --check -- docs/specs/tv-streams.spec.md packages/youtube-source/src/streams.rs`

Changes review against rust, rust-errors, rust-ownership, module-design, security, code-organization, layers, data-boundaries and testing. Resolved BP-RUST-045/059/062, BP-DATA-002 and BP-SEC-016/017 with regression cases per BP-TEST-005/007. Checked BP-RUST-064, BP-ORG-004, BP-MOD-006 and BP-LAYER-002. Zero open findings. Ready for fresh independent validation. Real device and account checks remain with T-003.

### Validation 2026-12-12, Antigravity Gemini 4 Neon high, attempt 2, PASS

daab721. All 12 selector tests, clippy, formatting, rustdoc and doc-links passed. Prior four findings resolved. Subsequent public worker in 82c9004 belongs to T-003. Debug build retained at 3189568 KiB.
