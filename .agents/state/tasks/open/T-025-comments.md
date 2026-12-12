# T-025: YouTube replies and comment votes

- Goal: G3
- Agent: Antigravity
- Oracle: cargo test --offline -p yaai-youtube-source and scoped Clippy
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Extend the signed Rust TV comments adapter with reply pagination, modern comment shapes and provider-issued like and unlike actions. Preserve existing callers. Prefer explicit provider evidence to guessing endpoints. Do not send mutations live.

## Done when

- [ ] Rust exposes reply cursor and safe vote capability on comments and replies. Opaque tokens stay out of Debug. Validate provider responses, handle unsupported states and failures.
- [ ] Offline tests, docs and review. Consult vendor/MediaServiceCore as reference only.

## Notes / evidence

May write packages/youtube-source/src/tv.rs and src/tv/comments.rs, tests/fixtures/comments* and docs/specs/youtube-source.spec.md comments section and this log. No other edits, network, devices, auth or browsers.

## Questions

## Attempt log
