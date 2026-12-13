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

Package armeabi-v7a and arm64-v8a together for 32-bit and 64-bit Android systems. Install both Rust targets before building. On Android projectors, support standard Launcher and Home resolution even without Leanback. Offer the system Home chooser. Keep the vendor launcher installed and enabled. Include regular launchable apps on non-Leanback devices. See [[screens/tv-settings.screen#Projector and inputs]].

Android TV takes its interface text from the host-owned `tv` bundle in [[specs/message-catalogue.spec]]. Generate platform resources for the catalogue locales during the build. Negotiate the device language at activity entry, including language-only matches and the catalogue default. Preserve provider titles and names. Keep playback times and rate digits locale-aware.

The Shield host starts Rust and forwards lifecycle and input. Rust controls focus and projects [[screens/tv-home.screen]] onto Android system controls through the platform boundary. Keep the original Home handler enabled. Opening another app always requires an explicit selection. Discover installed TV activities off the interaction thread.

For an already provisioned development Shield, make a non-debuggable household build with the same local installation key so it can update in place without clearing data. Keep that build private to the test household. Distribution builds use a separate release signing process. Omit the development pipe reader at compile time outside debug and verify this in the packaged DEX.

The Netflix sequence keeps top navigation stationary while selection changes below. Use that anchor and reserve a contrasting material for the active control. Avoid live background filtering until measured on the 32-bit Shield.

## Paired account exchange

Use [[specs/television-oauth.spec]] for installed TVs. The dedicated client replaces the OpenSSL trust store with only the installation CA and supplies its own client certificate. Use tokio-openssl for asynchronous TLS and Hyper for a single bounded HTTP request on the authenticated connection. The Android native TLS backend loads system roots even when built-in roots are disabled. Keep the normal provider transport separate. The private configuration has no client secret. An existing proof-of-concept refresh grant can enter the original viewer once through a private provisioning channel. Other viewers require their own sign-in.

## Development account handoff

For a local Shield verification build, the owner can supply the proof-of-concept YouTube refresh grant and public client identifier through an app-private, one-use pipe on the authorized test device. Use only in a debuggable installation. Read the grant on the account worker, never the UI thread. Check the client identifier against the installation, authorize the grant through the paired host and save it only for the explicitly assigned original viewer when no grant exists. Never import a client secret, overwrite another grant or log the handoff. A restart restores the grant from the profile store.

## Android extraction

Resolve public recordings in the shared Rust source. A cold Android extraction using packaged Python and QuickJS took about 63 seconds to first picture on the Shield. Compare direct playback with the same title in SmartTube Beta. Keep Media3 for Android decoder negotiation, synchronization and transport. Keep provider protocol changes inside [[specs/tv-streams.spec]]. Do not package a script runtime on Android. An unsupported provider response must fail visibly.

## Covers

- `apps/tv/build.gradle.kts`

## References

- [Netflix TV interaction](https://downloads.ctfassets.net/4cd45et68cgf/61IUzZnwqhPnnjpf5OhOmf/400fcfd2c00744f7375bac0b584cd8b4/Wednesday-slide16.gif?w=2000)
- [Glass renderer](https://github.com/SaMaili/liquid-glass-renderer)
- [Apple materials](https://developer.apple.com/design/human-interface-guidelines/materials)
- [Android Media3](https://developer.android.com/jetpack/androidx/releases/media3)
