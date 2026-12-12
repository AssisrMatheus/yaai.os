# T-018: Jellyfin playback timeline

- Goal: G3
- Agent: Claude Jellyfin reporter
- Oracle: cargo test -p yaai-jellyfin-source -p yaai-tv and corresponding all-targets Clippy pass
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Add authenticated Jellyfin start, progress and stop reporting to the Rust adapter and TV Jellyfin session, to be bound to the active session by the parent.

## Done when

- [x] Typed offline tests prove correct origin, time conversion, player state, stale stop and redaction.
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: packages/jellyfin-source/src, apps/tv/src/library/jellyfin.rs, docs/specs/jellyfin-source.spec.md, assigned task. No external resources.
- Governing references: docs/specs/jellyfin-source.spec.md#playback-reports, docs/specs/tv-library.spec.md#timeline
- Evidence and artifact locations: packages/jellyfin-source/src/timeline.rs tests; apps/tv/src/library/jellyfin.rs `reports_reach_only_the_active_title_and_stop_clears_it_even_on_failure`

## Questions

Append dated questions, options, recommendations and answers.

## Attempt log

Append attempts, validations, escalations and closure per docs/agents.md.

- 2026-12-12 attempt 1 (implementer, Claude Opus 5.5): DONE pending validation. Added `timeline` module (`PlaybackState`, `Timeline`, `Jellyfin::report`) with pure `next` transition, `SourceId` on `Direct`, no-content `submit` path; TV `Jellyfin::report(state, position_ms, duration_ms, session) -> bool` with `PlaybackState` re-export, stop clears active title even on failure. Spec section `Playback reports` added. Checks: `cargo test -p yaai-jellyfin-source -p yaai-tv` pass (18 + 20), all-targets Clippy `-D warnings` clean, fmt clean, `bin/doc-links check` ok, yaai-code-review 2 findings fixed (BP-RUST-121, BP-RUST-002). Open: parent binds JNI, verifies session UUID, and decides whether report denial (401/403) should revoke the grant; `report` has no store access.

### Validation 2026-12-12, Antigravity Neon, attempt 1, PASS

c9d501e. Independent 38 tests, Clippy, format, rustdoc and doc-links passed. Checked against vendor Jellyfin routes and request fields. No open findings. A denied progress write reports failure without destroying the grant. Restore confirms account rejection separately. Parent bound the provider and UUID in 702294d. Private target/debug 19,283,888 KiB below threshold, kept warm.
