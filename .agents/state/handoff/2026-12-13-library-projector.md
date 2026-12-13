# Library, playback, shelves and projectors

The remaining owner action is to enable network ADB on the projector when available. T-099 firmware verification is blocked. Keep the original launcher enabled and preserve calibration.

T-095 a3684d4, T-096 8113b30, T-097 9cc2086 and T-098 260f56a landed on main. T-099 05c0f74 and e6f1bff add dual ARM packaging, Home selection, device settings and capability-based projection controls. bf87fa7 extends Shield playback tests.

The Shield runs the signed household APK, verified by matching SHA-256 digests in work/features/shield/installed.log. The original profile is on Home, the Library order was reset, the native Home chooser was cancelled, and the test package and temporary device binaries were removed. The emulator is stopped. No remaining jobs or unowned edits. Two open tasks, one blocked, 96 done.

- work/features/shield/yaai_*.log records ARMv7 tests on Shield. 254 passed. The host-only large VOD allocation case was ignored. Tests used isolated fixtures for Plex and Jellyfin writes, series and movie ordering, group edits and persistence.
- finalbrowse, finaldetails, finalstreams and finalscopes logs passed. Browse uses mounted cards for YouTube continuation and queue precedence. The household queue was nonempty and Guest had no services. Real playback showed Next beside Pause. No live queue mutation or full end-to-end autoplay run.
- Elgato captures show episode, season and movie actions, Library reordering and reset, the rename editor and cancel, Video and Live menus, native settings and the fixed chooser. No household watched flags were toggled.
- Gradle unit tests, household build, targeted Clippy, formatting and doc links passed. Existing lint findings in .claude skills and Android-only Clippy findings in live TV remain outside scope.

Next, verify T-099 on the actual model using the checklist in docs/screens/tv-settings.screen.md. Record firmware access, active inputs, signal changes, latency and correction retention. Continue T-003 and T-051 separately. Private target/debug measured 20667040 KiB, below cleanup threshold.
