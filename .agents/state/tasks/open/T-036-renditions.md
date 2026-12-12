# T-036: Recording quality choices

- Goal: G3
- Agent: Antigravity Neon
- Oracle: cargo test --offline -p yaai-youtube-source, scoped Clippy -D warnings, fmt, bin/doc-links check
- Attempts: 0/3
- Depends on: T-012
- Children: none

## Objective

Return alternative native video qualities from the same public player response in Rust. Add a public streams::recording_choices(id: &str) -> Result<(Resolved, Vec<CaptionTrack>, Vec<(u32, Resolved)>), ResolveError>. The first value is the current default. The third is descending distinct heights including the default's height for recordings only. Each choice must win the existing ranking restricted to its height, retaining eligible audio. Keep the existing APIs. Live choices remain empty. No additional requests or dependency. Prefer one shared ranking pass. No secret-bearing debug.

## Done when

- [ ] Prove via offline tests that all normal security and codec rules, best ranking, paired audio and order apply even with unsafe or duplicate rows. No change to live.
- [ ] Document the contract and pass oracle and self-review.

## Notes / evidence

May write packages/youtube-source/src/streams.rs, packages/youtube-source/src/streams/public.rs, docs/specs/tv-streams.spec.md and this log. No other edits. No network, browser, device, account, cleanup or commits. Parent owns TV wire and controls.
