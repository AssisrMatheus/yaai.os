# T-044: Jellyfin video alternatives

- Goal: G3
- Agent: implementation
- Oracle: cargo test --offline -p yaai-jellyfin-source and scoped all-target Clippy
- Attempts: 1/3
- Depends on: T-042
- Children: none

## Objective

Add public Delivery { Remux, ConvertAudio, ConvertVideo } in yaai_jellyfin_source. Jellyfin::alternative(&self, timeline: &mut Timeline, session: &str, mode: Delivery, audio: Option<TrackIndex>) -> Result<String, Error> validates a fresh session UUID, uses timeline item/source plus client device ID, returns the VOD URL without network, binds the timeline to that new session and resets its phase for reports (DirectStream on Remux, Transcode otherwise). Jellyfin::stop_encoding(&self, session: &str) -> Result<(), Error> DELETE own device and exact validated session. Preserve current direct API, default direct reporting. Parent owns TV worker and application, previous attempt cancellation, retained original audio index and separate text. No external dependencies.

## Done when

- [x] Read T-042 and upstream first. Verify URLs under prefix, no unsafe options, no credentials, isolated cancellation, UUID, reporting with deterministic tests, spec first, review. Do not accept server URLs or pass subtitle selection.
- [x] May write only packages/jellyfin-source/src/{lib,timeline,alternative}.rs, docs/specs/jellyfin-source.spec.md and this log. No device, network, credentials, browser, cleanup or commits.

## Attempt 1

Implementation sub-agent (Claude Opus 5.5). Spec first: docs/specs/jellyfin-source.spec.md gains `### Video alternatives`, Playback reports rebinding/method wording and DynamicHls/HlsSegment/PlayMethod couplings. Code: new src/alternative.rs (`Delivery`, `Jellyfin::alternative`, `Jellyfin::stop_encoding`, UUID validation `8-4-4-4-12` hex), timeline.rs (`Method` reported per session, default DirectPlay; crate-only `can_rebind`/`rebind`), lib.rs (module, validated device ID on `Server`). Upstream checked at jellyfin 9514e36: DynamicHlsController.cs:745 query names incl. `alwaysBurnInSubtitleWhenTranscoding`, HlsSegmentController.cs:103 DELETE by deviceId+playSessionId, EncodingHelper.cs:7292 permission-forced copy (documented, player validates), PlayMethod.cs. Decisions: ConvertVideo also converts audio to stereo AAC (last resort maximises compatibility); `alternative` rejects a Started timeline so the caller stops the previous session first; reused or malformed session leaves timeline unchanged; no subtitle selection passed (index -1, External). Checks: `cargo test --offline -p yaai-jellyfin-source` 47 passed; scoped all-target Clippy `-D warnings` clean; `cargo fmt --all --check` clean; `bin/doc-links check` 0 findings; yaai-code-review 0 findings. Open for parent: TV worker wiring, attempt cancellation, retained original audio index, separate text endpoints, calling `stop_encoding` for every abandoned alternative session.

### Validation 2026-12-12, Gemini 4 Neon High, attempt 1, PASS

ddad96f..0018a82 plus 3ab4c18. 47 tests, Clippy, fmt, rustdoc and doc-links passed. Reviewed upstream DynamicHlsController, EncodingHelper and HlsSegmentController. Hardened mixed-case reuse in f46387b. Parent fixed cancellation on replacement, missing duration, selected audio and host tests in 422417e.
