---
description: Separate Rust composition and native video surfaces from OS-specific startup.
tags: [architecture]
---

# Platform shells and native playback

Linux and macOS start Rust directly. Android TV may require a thin Kotlin Activity to host surfaces and forward lifecycle and input. Swift or C# are allowed only where the target OS requires them. Shared code never assumes Unix. Treat a native TV UI fallback beyond that boundary as an owner decision.

Native video occupies a separate surface, with interactive controls composited above. The player renders selected text tracks and rejects plans with burned subtitles. Select Media3 SurfaceView on Android, AVPlayerLayer on Apple and investigate LibVLC on desktop. On Apple TV, AVKit supplies native focusable controls over shared Rust player state. Native decoder support alone establishes neither output format nor passthrough.

Use the same HDR10, HDR10+ and Dolby Vision fixtures on each target, documenting profile, container, audio, device, display, receiver and OS. Compare the reported output with subtitles off, then on, then controls visible. Record untested combinations. See [[specs/player.spec]], [[invariants/playback.invariants]] and [[architecture/layers]].

The Android TV emulator result and Linux native overlay evidence are in [[research/platform-spikes]]. Review [[adr/0020-native-android-tv.adr]] before extending the shell.
