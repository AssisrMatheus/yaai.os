# T-041: Portable Matroska sync sample

- Goal: G3
- Agent: implementation
- Oracle: cargo test --offline -p yaai-player and scoped all-target Clippy
- Attempts: 1/3
- Depends on: T-038
- Children: none

## Objective

Create packages/player/src/preview.rs with pub fn clip(track: &[u8], number: u32, cluster: &[u8]) -> Option<Vec<u8>>. Given one exact Matroska video TrackEntry payload (no element ID or size), its matching track number and a prefix of one Cluster starting at the Cluster ID, produce a minimal valid in-memory Matroska video with a single original sync SimpleBlock for that track. No decoding. Caller finds cluster via Media3 track seek map. Accept truncated cluster after the first complete eligible block. Rebase cluster and block timestamps to 0. Keep original track entry payload including codec initialization. Ordinary 1 ms time unit. Allow typical AVC, HEVC, VP9. Reject encrypted tracks, non-video, lacing, non-sync, mismatched number, invalid bounds or absent eligible sample. Max 256 KiB track entry and 8 MiB cluster input. No dependencies, unsafe or I/O. Pure checked EBML. Parent owns JNI, host and validation.

## Done when

- [x] Deterministic tests cover valid clips and malformed, truncated, mixed tracks and non-key blocks. Include exact structure and original sample byte preservation. Spec first and review.
- [x] May write only packages/player/src/{preview,lib}.rs, docs/specs/player.spec.md and this log. No device, network, credentials, browser, cleanup, commits or other edits.

## Attempt 1/3

- Added `### Matroska sync sample` to `docs/specs/player.spec.md` before implementation.
- Implemented pure checked-EBML `yaai_player::preview::clip(track, number, cluster) -> Option<Vec<u8>>` in `packages/player/src/preview.rs` and exported `pub mod preview` in `packages/player/src/lib.rs` with zero dependencies, unsafe code or I/O.
- Added deterministic tests covering AVC/HEVC/VP9, multi-byte track numbers, mixed tracks/BlockGroups/non-key/invisible blocks, truncated cluster tails, unknown-size and known-size cluster bounds, clear compression vs encrypted rejection, lacing/malformed/oversized rejections and an independent byte-for-byte RFC 9559 golden check.
- Self-reviewed against `rust.rules`, `rust-errors.rules`, `rust-ownership.rules`, `module-design.rules` and `testing.rules`: fixed 3 findings (replaced `rposition`+`saturating_add` with `strip_suffix` loop and graphic ASCII bounds for `CodecID`; deduplicated `VINT_ALL_ONES` and named `SIMPLE_BLOCK_TIMECODE_BYTES`; added an independent wire-byte golden test and aligned `Info` app tags in spec). 0 open findings.
- Checks: `cargo fmt --all -- --check` (exit 0), `cargo clippy --offline -p yaai-player --all-targets -- -D warnings` (exit 0), `cargo test --offline -p yaai-player` (40 passed, exit 0), `RUSTDOCFLAGS="-D warnings" cargo doc --offline -p yaai-player --no-deps --document-private-items` (exit 0), `bin/doc-links check` (exit 0).

### Validation 2026-12-12 Antigravity Gemini 4 Neon High attempt 1 PASS

3845c04 plus 25d5d4c. Reviewer reproduced 40 tests including 11 sample tests, scoped Clippy, fmt, rustdoc and doc-links. Checked EBML bounds, clear video identity, sample preservation, malformed/truncated input, redaction. Non-target numbers above u32 rejected conservatively. Parent reran 40 tests and verified actual HEVC clips in T-003. Debug 20800196 KiB retained.
