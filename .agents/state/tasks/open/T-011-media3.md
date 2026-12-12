# T-011: media3

- Goal: G3
- Agent: media3 worker
- Oracle: cargo test and clippy for owned package, inspect real implementation and deterministic edge tests
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Host Media3 SurfaceView, original streams and disk read-ahead on Android TV. Expose engine facts and transport to Rust, no player UI. Own apps/tv/src/main/kotlin/os/yaai/tv/VideoSurface.kt and docs/specs/android-video.spec.md.

## Done when

- [ ] Objective covered by deterministic tests and governing spec
- [ ] Scoped checks and self-review pass

## Notes / evidence

Parent T-003 owns workspace registration, lockfile, spec index, live checks and integration. Follow docs/architecture/layers.md. No hardware, server, credentials or browser access.

## Questions

None pending.

## Attempt log

2026-12-12 attempt 1, media3 worker, Codex Astra medium. Implement one Android surface host per activity with private playback sessions and cancellable read-ahead. Parent T-003 substitutes Gradle compileDebugKotlin for the Rust oracle on this Kotlin-only task and owns device observations. The prefilled completion boxes await actual verification.

Changed `apps/tv/src/main/kotlin/os/yaai/tv/VideoSurface.kt`, `docs/specs/android-video.spec.md` and this log. Each open owns its player, network calls, private cache and up to two recording readers. Direct playback reads the cache without holding the full-file write lock. A cancelled worker retires its cache after termination so the next open can proceed. Only engine positions and complete direct downloads establish known buffered times. Partial disk ranges can extend past the reported engine buffer.

- `ANDROID_HOME="$HOME/.cache/yaai-render-spikes/sdk" ~/.gradle/wrapper/dists/gradle-9.4.1-bin/*/gradle-9.4.1/bin/gradle -p apps/tv compileDebugKotlin lintDebug -x buildRust -x stageRust` exited 0. Initial Android lint Range error resolved with a finite, positive speed guard. Final report `apps/tv/build/intermediates/lint_intermediate_text_report/debug/lintReportDebug/lint-results-debug.txt` had zero errors and ten warnings outside VideoSurface.kt.
- `bin/doc-links check docs/`, `bin/doc-links check apps/tv/src/main/kotlin/os/yaai/tv/VideoSurface.kt`, `bin/doc-links refs docs/specs/android-video.spec.md` and `pnpm exec oxfmt --check docs/specs/android-video.spec.md` exited 0.
- JShell against compiled VideoSurfaceKt, Android 36 stubs, Media3 1.11.1 API jars, Kotlin stdlib 2.3.0, OkHttp 4.12.0 and Okio 3.6.0 returned 11 true conditions. `permitted` accepted same HTTPS origin at port 9443 and Google Video sibling domains, rejected deceptive suffix, near-match domain, downgrade, port change, unrelated origin, embedded username and nonstandard Google redirect port. `diskReserve(1)` returned 536870912 and `diskReserve(10000000000L)` returned 1000000000. No network or device calls in these policy checks.

Changes review checked module design, layers, data boundaries, security, caching, cache invalidation, dependencies and testing. BP-MOD-010, BP-LAYER-002, BP-DATA-013, BP-SEC-005/017/019, BP-CACHE-003/008/011/012/024, BP-DEPS-023, BP-TEST-007/013. Resolved foreground lock contention and live manifest metadata reuse. Zero open findings in scope.

Ready for independent validation. Device tests of actual media, disconnects, disk pressure, seek, subtitles and cancellation remain with T-003. The host relies on Rust to validate initial source identity and reject burn-in. The policy checks were local JVM observations, not a persistent Android test suite.
