# T-047: Recording audio choices

- Goal: G3
- Agent: Antigravity Neon
- Oracle: cargo test --offline -p yaai-youtube-source, scoped Clippy -D warnings, fmt, bin/doc-links check
- Attempts: 0/3
- Depends on: T-036, T-037
- Children: none

## Objective

Expose safe recording audio alternatives in the portable selector. Keep recording_with_previews unchanged. Add public streams::recording_inventory(id: &str) -> Result<RecordingInventory, ResolveError> from the same single player response. Public fields presentation: Resolved, captions: Vec<CaptionTrack>, choices: Vec<(u32, Resolved)>, storyboard: Option<Storyboard>, audio: Vec<RecordingAudio>. RecordingAudio public fields name: String, url: String. Only expose choices when multiple distinct validated audioTrack ids are available for direct recordings, first must match default presentation audio. Keep best eligible audio per track (including dubbed alternatives), use short safe provider displayName or language fallback, skip ambiguous/unsupported. No new requests or dependency. No secret-bearing Debug.

## Done when

- [ ] Prove via offline tests same eligibility, default correspondence, malformed handling, order and duplicates, no change to live or unsafe formats.
- [ ] Document contract and pass oracle and self-review.

## Notes / evidence

May write packages/youtube-source/src/streams.rs, packages/youtube-source/src/streams/public.rs, packages/youtube-source/src/streams/public/audio.rs, docs/specs/tv-streams.spec.md and this task. No network, browser, device, account, cleanup or commits. Parent owns TV wire and UI.

## Questions

None.

## Attempt log
