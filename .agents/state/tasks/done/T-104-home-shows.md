# T-104: Open shows from Home

- Goal: G3
- Agent: main Codex
- Oracle: cargo test -p yaai-tv -p yaai-plex-source -p yaai-jellyfin-source and Gradle testDebugUnitTest
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Open a Home show at the next episode with series artwork.

## Done when

- [x] Recently added and suggestions open verified shows across seasons in numbered order.
- [x] Series artwork replaces arbitrary episode stills. Focus resumes or selects first unwatched.
- [x] Source tests, TV checks and docs pass.

## Notes / evidence

Scope TV library, source adapters, TV show and library contracts. Preserve Continue watching and explicit episode playback.

## Attempt log

2026-12-13 main Codex attempt 1. Reuse provider episode listings behind opaque Home paths and focus after reconciliation.

6469452. cargo fmt --all -- --check, cargo clippy --workspace --all-targets -- -D warnings, cargo test --workspace, pnpm format:check, pnpm typecheck, pnpm test, bin/doc-links check and Gradle testDebugUnitTest passed. TV 112 passed, one ignored. pnpm lint found 175 unrelated .claude skill script issues. Staged lint passed. Code review covered Rust, testing, data boundaries, UI state and navigation. Fixed missing fallback focus (BP-TEST-005) and split presentation ordering (BP-RUST-038). No open findings.

Owner requested deployment. Gradle assembleDebug, certificate match, ADB install -r -t, launch and installed SHA-256 d7e727f8a6cbe0219c8879f68500d99e5342e7433ba3cefbd8fe632f0a88f89f verified on Shield sif. work/show104/lost.png shows S1E1 first, transition.png shows S1E23 to S2E1, back.png restores the series card. Both Only Murders cards opened S6E1 and S6E2 (onlyrecent.png, suggestion.png). No playback or history edits. Private target/debug 18493860 KiB retained.

### Validation 2026-12-13, Claude Opus 5.5, attempt 1, PASS

Independent review and TV tests passed for verified series routes, artwork, ordering and progress. Main addressed minor formatting feedback and extended local folder coverage. Live watch state changes tested only with fixtures.
