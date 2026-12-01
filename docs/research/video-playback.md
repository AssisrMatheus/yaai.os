---
description: Research notes on how surveyed media clients play video; engine, surface, overlay, output, subtitles, remote input and state shape.
tags: [research, media, playback]
---

# Video playback in surveyed clients

Research only: nothing here is a decision. It records how the clients from the owner's brief play video, read from
each project's own repository or wiki on 2026-12-01. A paragraph marked **Inference** is a reading of the evidence,
not a statement by the source. Where the media comes from is in [[research/media-sources]]; extension mechanisms are
in [[research/plugin-systems]].

## Engines and surfaces

| Client        | Player, surface and controls                                                                                                                                                                                                       | Primary evidence                                                                                                                                                                                                                                                                                                                                                                                                                                         |
| ------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Rivulet       | Aether selects the backend. SwiftUI embeds its bound platform view. Captions have a dedicated view.                                                                                                                                | [Aether surface binding](https://github.com/l984-451/Rivulet/blob/de00a5eb79f5/Rivulet/Views/Player/Aether/AetherVideoSurfaceView.swift), [caption view](https://github.com/l984-451/Rivulet/blob/de00a5eb79f5/Rivulet/Views/Player/UIKit/CaptionOverlayView.swift)                                                                                                                                                                                      |
| Moonfin       | Android Media3, Apple Aether and desktop mpv. On Windows a separate transparent control window can sit above native HDR playback.                                                                                                  | [Android host](https://github.com/Moonfin-Client/Moonfin-Core/blob/b01c2501e82a/packages/moonfin_native_video/android/src/main/kotlin/org/moonfin/nativevideo/Media3PlayerActivity.kt), [Win32 overlay](https://github.com/Moonfin-Client/Moonfin-Core/blob/b01c2501e82a/windows/runner/hdr_overlay_window.cpp), [backend contract](https://github.com/Moonfin-Client/Moonfin-Core/blob/b01c2501e82a/packages/playback_core/lib/src/player_backend.dart) |
| Swiftfin      | mpv and AVPlayer have distinct device profiles. Native Dolby Vision presentation with mpv uses an app text overlay.                                                                                                                | [engine and format matrix](https://github.com/jellyfin/Swiftfin/blob/f73445de9be2/Documentation/players.md)                                                                                                                                                                                                                                                                                                                                              |
| Silo Android  | Media3 PlayerView takes the active player. Compose controls own TV focus and the transport.                                                                                                                                        | [TV player and focus owner](https://github.com/Silo-Server/silo-android/blob/9a443da16dc3/androidTvApp/src/androidMain/kotlin/org/siloserver/silo/tv/ui/screens/player/TvPlayerScreen.kt), [feature matrix](https://github.com/Silo-Server/silo-android/blob/9a443da16dc3/FEATURES.md)                                                                                                                                                                   |
| Silo Apple    | AetherEngine owns decoding. The app overlays decoded public cues, including ASS and bitmap images.                                                                                                                                 | [engine cues and overlay](https://github.com/Silo-Server/silo-apple/blob/199deab110b6/iosApp/iosApp/Screens/Player/AetherSubtitleOverlay.swift), [engine and notices](https://github.com/Silo-Server/silo-apple/blob/199deab110b6/README.md)                                                                                                                                                                                                             |
| Invidious     | HTML video and video.js; the browser composites text tracks with the picture. Provider formats include DASH and alternative source URLs.                                                                                           | [browser player template](https://github.com/iv-org/invidious/blob/577e6e6d7fad/src/invidious/views/components/player.ecr)                                                                                                                                                                                                                                                                                                                               |
| SmartTube     | Bundled ExoPlayer fork. A SurfaceView is the default; an explicit texture setting or rotation selects TextureView. The Leanback layout positions the subtitle view separately.                                                     | [surface selection](https://github.com/yuliskov/SmartTube/blob/1b7f90c29a04/smarttubetv/src/main/java/com/liskovsoft/smartyoutubetv2/tv/ui/playback/mod/surface/SurfacePlaybackFragment.java), [layout](https://github.com/yuliskov/SmartTube/blob/1b7f90c29a04/smarttubetv/src/main/res/layout/lb_playback_fragment.xml)                                                                                                                                |
| Juno          | YouTube's web player, with the site presented in a visionOS web view. The provider can disallow embedding.                                                                                                                         | [author’s account](https://christianselig.com/2024/02/introducing-juno/)                                                                                                                                                                                                                                                                                                                                                                                 |
| S0undTV       | The developer's historical release notes identify ExoPlayer 2.15.0 and direct HLS. Preview and multiview failed on devices that could sustain fewer simultaneous streams. The current beta's renderer and surface are unpublished. | [developer changelog](https://github.com/S0und/S0undTV-Changelog/blob/c98587e00af05da813ca7ebd73014f8fcbb3cb06/index.html), [build feed](https://github.com/S0und/S0undTV/blob/0312e3c4671a/update.json)                                                                                                                                                                                                                                                 |
| SmartTwitchTV | Native Android player views beneath a web UI. The host includes texture views for multiview and a Media3 HLS media source.                                                                                                         | [Android player activity](https://github.com/fgl27/SmartTwitchTV/blob/7ca7b76249b4/apk/app/src/main/java/com/fgl27/twitch/PlayerActivity.java), [player factories](https://github.com/fgl27/SmartTwitchTV/blob/7ca7b76249b4/apk/app/src/main/java/com/fgl27/twitch/Tools.java)                                                                                                                                                                           |

The reference licences are listed per client in [[research/media-sources]]. These descriptions concern publicly documented implementations.

## Surface

Where the picture is drawn decides what else can share the screen.

- Rivulet requires video to render through the engine's surface view and never through a system player layer on the
  same player.
- Moonfin on Windows draws in mpv's own window by default, because that sends HDR to the display untouched. Keeping
  the picture inside the app's texture converts HDR to SDR. The native window serves the full player only; Live TV and
  the mini player stay on the in-app path.
- Swiftfin's MPV engine presents Dolby Vision natively for two HEVC profiles, and in that mode only text subtitles
  can be shown, through Swiftfin's own overlay.
- SmartTwitchTV splits the screen between two owners: a web view holds the interface and most logic, and a native
  activity holds the players. They talk through a named bridge of mirrored functions in each direction.

**Inference**: the highest-fidelity output path and the "everything in one scene" path are different paths in these
projects. A home OS that draws its own interface over video has to choose, per platform, which one a given screen
gets.

## Overlay

- Rivulet treats the player's render layers as part of its primary interface. Its caption overlay was ported from a
  declarative layer to a plain view because the declarative text had no stroke (the outline was drawn eight times),
  could not be measured without a layout pass, and had to be rebuilt from five call sites since nothing observed the
  player. Non-interactive overlays had survived only because they did not fight the focus engine.
- Moonfin offers trickplay as a single thumbnail, a filmstrip or full screen, and a playback information view with
  measured against reported frame rate.
- Silo Android TV adds an info HUD, a chapter scrubber and D-pad transport over one media session.
- Rivulet opens trivia and cast "insights" from a row of buttons during playback.
- Skip controls for intro and credits appear in Rivulet, Moonfin, Silo and Swiftfin, fed by server markers or a
  marker service.

## Output

| Concern          | What the sources report                                                                                       |
| ---------------- | ------------------------------------------------------------------------------------------------------------- |
| HDR              | Rivulet: HDR10, HDR10+, HLG, Dolby Vision profiles 5, 8.1, 8.4; profile 7 played as 8.1 on a Dolby Vision TV  |
| Dolby Vision 7   | Moonfin rewrites the metadata as the stream arrives instead of transcoding; the result depends on the decoder |
| Audio            | Rivulet: Apple TV cannot bitstream, so lossless formats are decoded first and the receiver shows PCM          |
| Passthrough      | Silo Android probes the audio sink for Atmos, TrueHD and DTS-HD passthrough                                   |
| Refresh rate     | Moonfin on Android TV reads the frame rate from the stream, picks a mode in the same family, waits for HDMI   |
| Capability       | Silo Android enumerates hardware decoders and panel HDR; its server validates claims against that evidence    |
| Runtime fallback | Silo Android can fall back to transcode mid-stream, for example when a receiver is unplugged                  |
| Software decode  | Rivulet and Moonfin decode AV1, VP9, MPEG-2 and VC-1 in software where no hardware decoder exists             |

Moonfin keeps device-specific switches: one for devices that play Dolby Vision with HDR10+ as sound with a black
picture, and one that always takes the HDR10 path. Its playback reports record which route was taken so a problem
file can be diagnosed from a log alone.

Android documents device-dependent decoding and recommends SurfaceView for HDR; TextureView can convert it to SDR. Apple's HLS examples provide test content, not evidence that a specific shell preserves the signal. For Linux and Windows an embedding API alone supplies no evidence for desktop HDR10+, Dolby Vision profiles or TrueHD passthrough. Compare the reported TV input and receiver output before and after controls appear.

**Inference**: output correctness is per device, discovered at run time, and reported back. "The device said it could
and could not" is a normal event in every project that documents its output path.

## Subtitles

| Project  | Text                                                                                           | Image                                            |
| -------- | ---------------------------------------------------------------------------------------------- | ------------------------------------------------ |
| Rivulet  | SRT, ASS/SSA, WebVTT, CEA-608, teletext; libass with fonts                                     | PGS, DVB, DVD/VobSub                             |
| Swiftfin | MPV loads text directly; the system player gets WebVTT in HLS                                  | Embedded only; an external file needs burn-in    |
| Silo     | Android has an ASS bridge. The Apple overlay uses decoded Aether cues and the video rectangle. | Apple draws located bitmap cues in its overlay.  |
| Moonfin  | Primary and secondary track, delay, position, size, colour                                     | A flag marks a bitmap track when one is selected |

- Swiftfin: text converted for the system player loses its styling, and the conversion forces the server to remux or
  transcode the video.
- Moonfin's backend interface exposes subtitle abilities as separate optional interfaces (loading state, secondary
  delay, secondary position, secondary size, secondary colour), so a backend advertises exactly what it supports.
- Rivulet persists the chosen audio and subtitle track on the server per user, and can search and download subtitles
  through the server.
- Silo adds provider search and download, and AI transcription and translation with quota tracking.
- Rivulet can mute language and skip scenes from the title's subtitles or an imported list, without touching the file.

- SmartTube registers a text-output listener with ExoPlayer, receives cue lists and passes the styled cues to SubtitleView. This establishes client-rendered captions. It does not establish which bitmap formats YouTube delivers. [subtitle manager](https://github.com/yuliskov/SmartTube/blob/1b7f90c29a04/common/src/main/java/com/liskovsoft/smartyoutubetv2/common/exoplayer/other/SubtitleManager.java)
- Invidious publishes text/vtt, converting timed text or transcripts into WebVTT where needed. Its video template emits one HTML captions track per language. A configured companion can serve those tracks. [caption endpoint](https://github.com/iv-org/invidious/blob/577e6e6d7fad/src/invidious/routes/api/v1/videos.cr), [browser player template](https://github.com/iv-org/invidious/blob/577e6e6d7fad/src/invidious/views/components/player.ecr)
- S0undTV's public readme and historical changelog do not identify a caption format or renderer. SmartTwitchTV's HLS player factory proves transport support; the subtitle-selection UI and supported cue formats remain unverified. Juno delegates playback to the provider and its author did not document a separate caption renderer.

**Inference.** Negotiate text delivery independently of video and audio. Swiftfin documents that preserving a Dolby Vision presentation can restrict which subtitle overlays work. A server returning a reachable stream URL is insufficient evidence that its plan respects the household's requested output.

## Remote input

- Silo's tvOS guidance: every interactive zone needs exactly one focus owner. Either the system focus engine moves
  through a stable graph of focusable controls, or one custom composite control owns focus; the two are never mixed.
- Moonfin ships TV builds from the same code with D-pad navigation, a quick channel changer and remote shortcuts. A
  phone hands a client certificate to the TV, and a TV shows a QR code where a phone would open a link.
- SmartTube does not allow segment submission because "TVs and TV remotes aren't great devices for such precise
  operations".
- S0undTV offers remote shortcuts for frequent functions and a browse-while-watching view.
- Moonfin's in-game menu opens on a held chord (Start and Select), since a game consumes every single button.

**Inference**: these fit an input model of four directions, OK and Back. Text entry, precise scrubbing and account
linking are moved to a phone or reduced to a code, and a chord reaches the system layer when content owns the buttons.

## State shape

- Swiftfin view models declare an `Action` enum, an `Event` enum and, per action, a `transition` (none, to a state,
  or a loop through a state), generated by a macro. The shared code holds 36 such declarations.
- Moonfin's `PlayerBackend` exposes position, duration, buffer, playing, buffering, completed and error as streams,
  and separates `playWhenReady` (intent) from `isPlaying` (derived), because a pause, a starved stream and a lost
  audio focus all read as not playing.
- Moonfin's error events carry a backend-neutral `kind`, and consumers must not infer backend details from it.
- Silo's protocol makes the plan a value with a deterministic identity and recovery a request with a response.

**Inference**: these are message-and-state designs in all but name: user intent as a value, engine facts as a
subscription, failures as typed data. They are compatible with an Elm-style update loop; none of the projects names
that architecture.

## Unknowns

- No project was built or run; every statement is from source text and documentation.
- Latency, start-up time and power figures were not found in the files read.
- The client samples establish no receiver/display measurements for the same clip with subtitles and controls toggled. Juno, S0undTV, SmartTwitchTV and Invidious offer no verified Dolby Vision profile/container or passthrough result in the evidence above.
- DRM-protected playback was not surveyed.
- Audio-only and music playback paths were not surveyed.

## References

- [Rivulet by Gurley Studios](https://gurleystudios.com/rivulet)
- [Android HDR presentation](https://developer.android.com/media/grow/hdr-playback)
- [Media3 ExoPlayer supported formats](https://developer.android.com/media/media3/exoplayer/supported-formats)
- [Apple HLS example streams](https://developer.apple.com/streaming/examples/)
- [LibVLC native player library](https://www.videolan.org/vlc/libvlc.html)

- [Rivulet at de00a5e, 2026-12-01](https://github.com/l984-451/Rivulet/tree/de00a5e)
- [AetherEngine, read 2026-12-01](https://github.com/superuser404notfound/AetherEngine)
- [Moonfin Core at b01c250, 2026-12-01](https://github.com/Moonfin-Client/Moonfin-Core/tree/b01c250)
- [Moonfin wiki: Playback and Codecs](https://raw.githubusercontent.com/wiki/Moonfin-Client/Moonfin-Core/Playback-and-Codecs.md)
- [Moonfin wiki: Retro Games](https://raw.githubusercontent.com/wiki/Moonfin-Client/Moonfin-Core/Retro-Games.md)
- [Swiftfin player differences](https://raw.githubusercontent.com/jellyfin/Swiftfin/f73445d/Documentation/players.md)
- [Swiftfin at f73445d, 2026-12-01](https://github.com/jellyfin/Swiftfin/tree/f73445d)
- [Silo Android at 9a443da, 2026-12-01](https://github.com/Silo-Server/silo-android/tree/9a443da)
- [Silo Apple tvOS focus guidance](https://raw.githubusercontent.com/Silo-Server/silo-apple/199deab/docs/tvos-focus.md)
- [Silo playback protocol v3](https://raw.githubusercontent.com/Silo-Server/silo-server/866af59/docs/architecture/playback-protocol-v3.md)
- [Invidious at 577e6e6, 2026-11-29](https://github.com/iv-org/invidious/tree/577e6e6)
- [SmartTube at 1b7f90c, 2026-12-01](https://github.com/yuliskov/SmartTube/tree/1b7f90c)
- [S0undTV at 0312e3c, 2026-11-19](https://github.com/S0und/S0undTV/tree/0312e3c)
- [SmartTwitchTV at 7ca7b76, 2026-06-05](https://github.com/fgl27/SmartTwitchTV/tree/7ca7b76)
- [Introducing Juno, February 2024](https://christianselig.com/2024/02/introducing-juno/)
