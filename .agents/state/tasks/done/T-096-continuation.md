# T-096: continuation

- Goal: G3
- Agent: Codex orchestrator
- Oracle: cargo test -p yaai-tv and Gradle debug build and tests pass
- Attempts: 3/3
- Depends on: none
- Children: none

## Objective

Previous, Next and autoplay use the queue first, then the originating YouTube shelf, episode order across seasons or movie collection order.

## Done when

- [x] Previous, Next and autoplay use the queue first, then the originating YouTube shelf, episode order across seasons or movie collection order.
- [x] Applicable regression checks and docs are current

## Notes / evidence

- TV player controls and queue, library providers and ordering tests.
- TV queue, playback controls and TV Library queue spec.
- work/t96gradle, work/t96queue, work/t96strip.

## Questions

None.

## Attempt log

2026-12-13 Codex attempt 1. Update governing docs, implement and verify in TV and associated packages.

2026-12-13 Codex validation found retry used an absent grid index, deferred shelf reads could be dropped and a dedicated-key sentence was stale. TV tests passed. First instrumentation run used the default Android theme and could not inflate PlaybackWait. Running with the app theme passed in work/t96strip.

2026-12-13 Codex attempt 2. Keep a session-bound retry callback for a library step, resume deferred reads before completion and align dedicated keys with the strip.

Second independent Kotlin and queue review passed. Codex integrated the partial provider work directly. Rivulet PlexNetworkManager.swift documents a collection tag as an index distinct from the rating key. Resolve it via type 18, then check the playing movie in the returned collection. Jellyfin uses a unique box set. Bounded season-spanning reads and nonwrapping adjacency passed fixtures. Stop the old session only after resolving its successor. Emulator browse instrumentation passed at 110% with the app theme. Final household checks tracked under T-003.
2026-12-13 Attempt 3 after independent provider review found unnumbered episodes before a new season. Require both coordinates and test missing episode numbers on Plex and Jellyfin.

Fresh provider review passed missing-coordinate fixtures. Gradle build, TV tests, scoped Clippy, doc-links and 229 Rust tests passed, one ignored. Debug 20607568 KiB retained.
