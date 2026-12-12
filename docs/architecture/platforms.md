---
description: Separate Rust composition and native video surfaces from OS-specific startup.
tags: [architecture]
---

# Platform shells and native playback

Linux and macOS start Rust directly. Android TV may require a thin Kotlin Activity to host surfaces and forward lifecycle and input. Swift or C# are allowed only where the target OS requires them. Shared code never assumes Unix. Treat a native TV UI fallback beyond that boundary as an owner decision.

Native video occupies a separate surface, with interactive controls composited above. The player renders selected text tracks and rejects plans with burned subtitles. Select Media3 SurfaceView on Android, AVPlayerLayer on Apple and investigate LibVLC on desktop. On Apple TV, AVKit supplies native focusable controls over shared Rust player state. Native decoder support alone establishes neither output format nor passthrough.

Use the same HDR10, HDR10+ and Dolby Vision fixtures on each target, documenting profile, container, audio, device, display, receiver and OS. Compare the reported output with subtitles off, then on, then controls visible. Record untested combinations. See [[specs/player.spec]], [[invariants/playback.invariants]] and [[architecture/layers]].

The Android TV emulator result and Linux native overlay evidence are in [[research/platform-spikes]]. Review [[adr/0020-native-android-tv.adr]] before extending the shell.

## TV Home surface

The Shield host starts Rust and forwards lifecycle and input. Rust controls focus and projects [[screens/tv-home.screen]] onto Android system controls through the platform boundary. Keep the original Home handler enabled. Opening another app always requires an explicit selection. Discover installed TV activities off the interaction thread.

The Netflix sequence keeps top navigation stationary while selection changes below. Use that anchor and reserve a contrasting material for the active control. Avoid live background filtering until measured on the 32-bit Shield.

## Development account handoff

For a local Shield verification build, the owner can supply the proof-of-concept YouTube grant and client configuration through an app-private, one-use pipe on the authorized test device. Use only in a debuggable installation. Read the grant on the account worker, never the UI thread. Keep the client secret and short-lived session in memory. Do not include either in the APK, logs, UI state or saved instance data. A process restart requires another handoff. This tests the Android source independently of permanent profile onboarding.

## Android extraction

Use the same version of yt-dlp as [[tooling/playback-runtime.tool]] with its published SHA-256. The Android packaging library provides the native runtime. Only the public watch address goes to that process. Ignore ambient configuration and limit resolution to one requested item. Use the native player contract in [[specs/player.spec]] before Media3 opens a stream.

## Covers

- `apps/tv/build.gradle.kts`

## References

- [Netflix TV interaction](https://downloads.ctfassets.net/4cd45et68cgf/61IUzZnwqhPnnjpf5OhOmf/400fcfd2c00744f7375bac0b584cd8b4/Wednesday-slide16.gif?w=2000)
- [Glass renderer](https://github.com/SaMaili/liquid-glass-renderer)
- [Apple materials](https://developer.apple.com/design/human-interface-guidelines/materials)
- [Android Media3](https://developer.android.com/jetpack/androidx/releases/media3)
- [Android extractor packaging](https://github.com/yausername/youtubedl-android)
- [Pinned release checksums](https://github.com/yt-dlp/yt-dlp/releases/download/2026.11.23/SHA2-256SUMS)
