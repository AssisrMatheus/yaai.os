# T-038: Bounded direct video preview frames

- Goal: G3
- Agent: Claude Opus 5.5
- Oracle: gradle -p apps/tv testDebugUnitTest -x buildRust -x stageRust (coordinate with parent), targeted pure JVM tests of bounded reads
- Attempts: 0/3
- Depends on: T-011
- Children: none

## Objective

Implement Android fallback for real seek preview frames on direct original videos, using MediaMetadataRetriever from a custom MediaDataSource backed by the already secured Media3 DataSource.Factory (including cache when provided). No second network stack or independent redirects, no direct URL sent to retriever. Bounded random reads with efficient reuse, cancellation, known length and deadline, prevent excessive bytes. Reference Rivulet player for intent only. No new deps. Provide internal class PreviewFrames(factory: DataSource.Factory, uri: android.net.Uri) : java.io.Closeable with fun frame(positionMs: Long, current: () -> Boolean): android.graphics.Bitmap? (at most 384x216, preserve aspect, closest sync, silent null on failure) and close(). Parent calls both methods only on one serial background executor. Support reuse while scrubbing. Do not throw on unavailable network, decoder or invalid reads. No user data or network error text in diagnostics.

## Done when

- [ ] Safe seek bounds, failure and cancellation, worker-only, bounded reads and resources. Offline unit tests and self-review.
- [ ] Parent integrates VideoSurface, actual playback and screen testing.

May write apps/tv/src/main/kotlin/os/yaai/tv/PreviewFrames.kt, apps/tv/src/test/kotlin/os/yaai/tv/PreviewFramesTest.kt and this log. Parent owns docs and all other paths. No network, browser, device, credentials, commits or cleanup. Use SDK at ~/.cache/yaai-render-spikes/sdk. If concurrent Kotlin compilation blocks, leave parent to run checks.
