# T-038: Bounded direct video preview frames

- Goal: G3
- Agent: Claude Opus 5.5
- Oracle: gradle -p apps/tv testDebugUnitTest -x buildRust -x stageRust (coordinate with parent), targeted pure JVM tests of bounded reads
- Attempts: 2/3
- Depends on: T-011
- Children: none

## Objective

Implement Android fallback for real seek preview frames on direct original videos, using MediaMetadataRetriever from a custom MediaDataSource backed by the already secured Media3 DataSource.Factory (including cache when provided). No second network stack or independent redirects, no direct URL sent to retriever. Bounded random reads with efficient reuse, cancellation, known length and deadline, prevent excessive bytes. Reference Rivulet player for intent only. No new deps. Provide internal class PreviewFrames(factory: DataSource.Factory, uri: android.net.Uri) : java.io.Closeable with fun frame(positionMs: Long, current: () -> Boolean): android.graphics.Bitmap? (at most 384x216, preserve aspect, closest sync, silent null on failure) and close(). Parent calls both methods only on one serial background executor. Support reuse while scrubbing. Do not throw on unavailable network, decoder or invalid reads. No user data or network error text in diagnostics.

## Done when

- [x] Safe seek bounds, failure and cancellation, worker-only, bounded reads and resources. Offline unit tests and self-review.
- [x] Parent integrates VideoSurface, actual playback and screen testing.

May write apps/tv/src/main/kotlin/os/yaai/tv/PreviewFrames.kt, apps/tv/src/test/kotlin/os/yaai/tv/PreviewFramesTest.kt and this log. Parent owns docs and all other paths. No network, browser, device, credentials, commits or cleanup. Use SDK at ~/.cache/yaai-render-spikes/sdk. If concurrent Kotlin compilation blocks, leave parent to run checks.

## Attempt 1 (2026-12-12, Claude Opus 5.5 sub-agent)

- Added `PreviewFrames` (retriever over a no-URL `MediaDataSource`), pure `PreviewBytes` (synchronized for decoder binder threads; one reused connection, 64 KiB block, 256 KiB forward skip, known length required, per-request 24 MiB and 4 s, lifetime 256 MiB, cancellation through `current`, fixed-text `Refused` errors without causes), `previewSize` and the `ByteWindow` port.
- Frames come from `getScaledFrameAtTime(OPTION_CLOSEST_SYNC, 384, 216)`, are checked again against the bounds, and are recycled when stale. The retriever is released after an interrupted read. A failed uninterrupted setup marks the source unsupported and logs one fixed debug line.
- In the shared tree, `compileDebugKotlin` failed only on the parent's in-progress `HomeActivity.kt` (unresolved `SeekPreview`). In an isolated copy (`git archive HEAD apps/tv` to /tmp/t038-tv plus these two files), `testDebugUnitTest -x buildRust -x stageRust --offline` passed: PreviewFramesTest 11/11, VideoSurfaceTest 13/13, StyledDialogueTest 5/5, none skipped. `lintDebug` reported nothing for PreviewFrames.
- Self-review (yaai-code-review): one BP-MOD-003 finding (threading and limits undocumented), fixed. ByteWindow satisfies BP-MOD-009 (production plus fake).
- Not verified: decoding on device, the actual binder threading of MediaDataSource on the Shield, and whether the retriever honours the 384×216 hint for 4K HEVC. Parent integration remains.

### Validation 2026-12-12, Codex Astra, attempt 1, FAIL

Cached reads bypassed deadlines and cancellation. Over-budget retries could continue reading. Partial opens and release failures could leak resources. A full HTTP response to a nonzero range could cause an unbounded skip.

### Attempt 2

Check validity on cached reads and after I/O. Enforce both byte budgets before opening or pulling and clamp request length. Close partial opens, isolate cleanup failures and reject ignored range responses. Add JVM regression checks for each boundary.

### Validation 2026-12-12, Codex Astra, attempt 2, PASS offline

35a1ea7. Shared JVM 13 preview, 14 player, 5 dialogue tests all passed. Guarded cache hits, bounded retries, closed partial opens and ignored Range handling checked. Parent guarded the constructor as well. Shield Plan 75 Plex paused 02:02, saw 02:07 frame, Back restored 02:02. A Silent Voice Jellyfin falls back to time after 24 MiB or four seconds. 0131c44 added 4 MiB recent window and 16 KiB skip with 33 JVM tests. Follow-up in T-003.
