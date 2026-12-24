# T-172: Return to the channel video after playback

- Goal: G1
- Agent: main Codex
- Oracle: compare focused card and shelf coordinates before playback and after Back on Android TV.
- Attempts: 3/3
- Depends on: none
- Children: none

## Objective

Return from playback to the exact video on the originating channel shelf or Videos collection. Keep grids and carousels responsive on lower-end TVs.

## Done when

- [x] Preserve the card, row and scroll offsets across playback. Back again returns to the channel's source.
- [x] Discard the return target on navigation away. Keep ordinary playback intact.
- [x] Limit mounted video cards to nearby grid rows and carousel windows across Videos and channels.

## Notes / evidence

Scope is TV playback, channel navigation and the YouTube Home screen contract. Evidence in work/t172.

## Questions

None.

## Attempt log

1. Replaced the temporary hidden dialog with a data-only visit. Virtualize channel and Videos rows. Drive real playback on the emulator and check remote navigation, view counts, memory and rendering. See work/t172/before4.png, after4.png, grid6c.png, backgrid.png, search6.png, advanced.png, aftersearch.png and check11.

Validation 1, Claude Opus 5.5, FAIL. Channel return, Videos return, teardown and bounded views passed. Second Back from a channel launched by Videos lacked explicit remote focus restoration and a deep-grid check.

2. Main Codex, 2026-12-24. Explicitly restore the source on channel dismissal. Defer rebuilding the hidden page until resume and restore Videos artwork on channel exit. Test a deep grid, hold OK, Channel, play and Back twice.

Validation 2, Claude Opus 5.6, FAIL. Deep grid, both Back presses and deferred return passed. Retire a second channel on player exit and reload artwork after cancelled or failed queue starts. Rerun instrumentation.

3. Main Codex, 2026-12-24. Recycle recording buffers and font variants. Fix nested navigation and queue cleanup. Profile the release candidate, rerun all affected checks and verify publication and Shield installation.

### Validation 2026-12-24, Claude Opus 5.6, attempt 3, PASS

Reviewed the application diff 7e2bbc89 from 8601aa9d, committed as 269abd0 with docs in f5863730. The final review found no open issues. The nested page and empty queue exits were checked in code. Emulator captures deep-source through deep-restored show both Back presses after Videos > Watch later > hold OK > Channel. YouTube search returned to its source card after Next. Search returned to the avatar. All Videos categories navigated on the Android TV 36 emulator. See work/t172.

Main ran Gradle testDebugUnitTest (250 tests), assembleDebug, assembleDebugAndroidTest, assembleRelease, cargo build --locked --release --target x86_64-linux-android -p yaai-tv, Android DialogueCheck browse, details and queue, bin/lint apps/tv, bin/doc-links check and git diff --check. Passed. The 2400-item tests check mounted cards, total allocations, offsets, duplicate video IDs, larger type, reduced motion and reuse of Media3 blocks. Review against BP-NAV-012, BP-STATE-002, BP-PERF-014/015/019, BP-ASSET-003/004 and BP-A11Y-017 fixed lost focus, hidden artwork work, pool trimming, nested channel dismissal and queue fallback. No outstanding findings.

Android TV 36 x86_64, SwiftShader, 1920×1080, 2 GB emulator. In release builds use Search > Veritasium > Biology, seventh card. Press OK, record adb shell dumpsys meminfo os.yaai.tv after 4.8 s, Back and record again after 2 s. Repeat 16 times. First run before font sharing and sample reuse paused between cycles 6 and 7. Native allocations grew from 153.6 to 196.5 MiB. Perfetto heapprofd on a debuggable build found repeated font variations. The first heap trace overran, heap2.trace completed at 64 KiB sampling. After pooling, native allocations grew from 135.4 to 137.8 MiB. PSS after return ranged from 262 to 265.5 MiB. 16 ExoPlayer starts and releases. One root and 333 views during playback, two roots and 382 views on return. All 16 pooled return captures match. See round*, long*, pooled*, check-final, lint-final.log and release.log.

Perfetto FrameTimeline using work/t169/frames.pbtxt at 16.5 s and frames.sql on the optimized APK 44333677. Three sets of ten D-pad inputs 200 ms apart. Channel left four, up, down and right four. 30 frames, p95 7.77 ms, no app or compositor misses. Exclude grid-final.trace because navigation went to Live TV. Rapid input batches in earlier gfxinfo runs missed deadlines under software rendering. No general hardware speed claim.

Verified Watch later with down four, right, up four, left, repeated three times. The same card held focus at both ends. Perfetto grid-verified.trace had 100 frames, p95 6.96 ms and zero app or compositor misses. The debug target measured 3119820 KiB and stays warm.
