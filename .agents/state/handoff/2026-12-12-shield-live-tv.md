# Shield Live TV

T-076 through T-079 accepted. T-003 and T-051 remain open. No workers or device jobs pending.

Installed the signed household build of 1083fbd on the non-Pro Shield in place. Local and installed APK SHA-256 e46399ab72691b0c9eafb77313fe081c922b63137e266f4110f4c3ef284600de. Existing profile restored the private TV account. This source uses cleartext HTTP. Do not publish credentials or capture setup. Left Home selected. Temporary test group removed. Original surround setting restored.

Evidence under work/live/shield. See final-installed.txt, final-buffer.png and final-playing.png for YouTube feedback placement and recovery. See final-confirm.png for the compact guide needle, groups-filtered.png and final-restored.png for group membership, final-renamed.png, groups-confirm.png and final-deleted.png for cleanup. See T-076 for stream formats and PCM evidence. Earlier screenshots with centered text predate the requested change.

Independent review confirmed the grouping model and shared feedback. Resolved the additional touch guard by making PlaybackClock check seekability on TV for every refresh. The Android XMLTV row budget is now 32 MiB to reduce peak memory during 4K playback. A prior run exited with signal 9 during memory pressure. Subsequent runs completed.

132 Android tests, 97 TV tests including the large-lineup case, workspace Rust tests, Clippy, fmt, scoped lint, documentation links, pnpm format check, typecheck and tests passed. Repository-wide pnpm lint retains 175 unrelated .claude findings. No forced outage, accessibility service, alternate motion or type size tests on hardware. Build outputs below cleanup threshold.
