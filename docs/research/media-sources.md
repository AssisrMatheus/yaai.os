---
description: Research notes on where surveyed media clients get their media, how they negotiate a stream, their licences, ads and risks.
tags: [research, media, sources]
---

# Media sources in surveyed clients

Research only: nothing here is a decision. It records how ten media clients from the owner's brief reach their
media, read from each project's own repository or author on 2026-12-01. A line starting with **Inference** is a
reading of the evidence, not a statement by the source. Playback itself is in [[research/video-playback]]; extension
mechanisms are in [[research/plugin-systems]].

## Projects and licences

| Project                                                                                 | Licence (as its repository states)                       | Surface                                                    | Sources it plays                                                      |
| --------------------------------------------------------------------------------------- | -------------------------------------------------------- | ---------------------------------------------------------- | --------------------------------------------------------------------- |
| [Rivulet](https://github.com/l984-451/Rivulet/blob/de00a5eb79f5/LICENSE)                | PolyForm Noncommercial 1.0.0                             | tvOS first (tvOS 26+), iOS, macOS; UIKit                   | Plex, Jellyfin, Emby, Live TV (Dispatcharr, Plex tuners, Xtream, M3U) |
| [Moonfin](https://github.com/Moonfin-Client/Moonfin-Core/blob/b01c2501e82a/LICENSE)     | GPL-3.0                                                  | Flutter: Android, Android TV, Fire TV, Apple, desktop, web | Jellyfin, Emby, Plex, Silo; Live TV; books; retro games               |
| [Swiftfin](https://github.com/jellyfin/Swiftfin/blob/f73445de9be2/LICENSE.md)           | MPL-2.0                                                  | iOS and tvOS, SwiftUI                                      | Jellyfin only                                                         |
| [Silo Android](https://github.com/Silo-Server/silo-android/blob/9a443da16dc3/README.md) | AGPL-3.0-or-later with a platform library exception      | Phone and Android TV, two Compose apps over a shared core  | A Silo server only                                                    |
| [Silo Apple](https://github.com/Silo-Server/silo-apple/blob/199deab110b6/README.md)     | AGPL-3.0-or-later with platform and App Store exceptions | iOS, tvOS, macOS, SwiftUI                                  | A Silo server only                                                    |
| [Invidious](https://github.com/iv-org/invidious/blob/577e6e6d7fad/LICENSE)              | AGPL-3.0                                                 | Self-hosted web front end with an API                      | YouTube, without the official APIs                                    |
| [SmartTube](https://github.com/yuliskov/SmartTube/blob/1b7f90c29a04/LICENSE)            | MIT                                                      | Android TV only, sideloaded; Leanback                      | YouTube (the readme says "various public sources")                    |
| [Juno](https://christianselig.com/2024/02/introducing-juno/)                            | Source not published                                     | visionOS                                                   | YouTube, through the site and the embed player                        |
| [S0undTV](https://github.com/S0und/S0undTV/blob/0312e3c4671a/README.md)                 | No licence file; public readme, images and release feed  | Android TV; Google Play and a standalone build             | Twitch                                                                |
| [SmartTwitchTV](https://github.com/fgl27/SmartTwitchTV/blob/7ca7b76249b4/LICENSE)       | GPL-3.0                                                  | A web app inside an Android TV shell                       | Twitch                                                                |

The engine three of these share, AetherEngine, is LGPL v3 with an App Store / DRM exception and is used by Rivulet,
Silo Apple and Moonfin on Apple platforms.

**Inference**: the copyleft and noncommercial licences above make these projects references to read, not code to
copy. Any reuse is a licence decision for the owner; Rivulet's readme says anything derived from its code inherits the
noncommercial restriction.

## Source negotiation

Three shapes appear for "which bytes will the device receive".

### The server decides

Silo's playback protocol v3 calls itself normative: the document, its JSON Schemas and golden fixtures are the
contract, and a client that disagrees with the document is wrong. Its design invariants:

- The server owns the decision. A client reports what it can do; it does not pick a bitrate, a container or a
  transcode recipe. The returned plan is the whole instruction.
- Plan identity is deterministic, so a replan is idempotent.
- Claims are validated against evidence the client supplies, at a strictness set by an evidence tier.
- Route events (`first_frame`, `plan_failed`, `terminal`) are diagnostics and never change the session. Recovery goes
  through a replan request that has a response.

The capabilities response lists four deliveries: `original_http`, `server_remux_progressive`, `server_remux_hls` and,
when transcoding is on, `server_transcode_hls`. A bandwidth probe sends random bytes so a compressing proxy cannot
inflate the measurement, and its result travels on start only.

### The client describes itself, the server answers per source

Jellyfin exposes `POST Items/{itemId}/PlaybackInfo`; each media source in the answer carries `SupportsDirectPlay`,
`SupportsDirectStream` and `SupportsTranscoding`. Swiftfin keeps a device profile per engine and tells the reader to
check that profile when a format does not play. Moonfin's backend interface has `getDeviceProfile`, and its wiki says
it "tells the server everything your device can decode, so a transcode only happens when something really can't be
played as is".

### A provider seam in the client

Rivulet and Moonfin each put several servers behind one interface.

- Rivulet's `MediaProvider` protocol covers browse, detail, home rows, playback, watch state, subtitle search,
  watchlist, playlists and downloads. Optional abilities default to a refusal, with the comment that "a provider must
  not pretend to filter". Playback is `resolveStream` (direct play, the best version by a ranking when no source is
  named) and `transcodeStream`, plus a progress reporter that needs the source id on every report.
- Moonfin splits each server into a `server_*` package and a `playback_*` package over `server_core` and
  `playback_core`. It hides features a server lacks: with a Silo server active it hides Live TV, music, playlists and
  retro games.
- Rivulet's router always plans the engine first with a server HLS transcode as fallback, and classifies a direct-play
  failure as `unsupportedCodec`, `demuxInit`, `decodeInit`, `runtimeFatal`, `network` or `unknown`. A comment warns
  not to match on the engine's message because much of it is localised.

**Inference**: all three shapes separate "what the device can do" from "what will be sent" and make fallback an
explicit, typed step. That fits a behaviour-first contract and message-driven state: a capability report, a plan and
a failure kind are plain data.

## Server API compatibility

| Server   | Playback request, response and limits                                                                                                                                                                                                                                              | Primary evidence                                                                                                                                                                                                                                                                                                                                           |
| -------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Jellyfin | POST PlaybackInfo accepts device constraints and returns source-specific flags, streams and delivery choices. The client still chooses a permitted source and must inspect subtitle delivery.                                                                                      | [controller](https://github.com/jellyfin/jellyfin/blob/9514e36f7eb6/Jellyfin.Api/Controllers/MediaInfoController.cs), [source DTO](https://github.com/jellyfin/jellyfin/blob/9514e36f7eb6/MediaBrowser.Model/Dto/MediaSourceInfo.cs)                                                                                                                       |
| Emby     | The same route family takes a device profile, stream choices and direct-play/stream/transcode flags. The resulting playback session and source IDs continue into stream requests. Identical names do not prove every implementation selects the same stream.                       | [Emby PlaybackInfo](https://dev.emby.media/reference/RestAPI/MediaInfoService/postItemsByIdPlaybackinfo.html), [video streaming](https://dev.emby.media/doc/restapi/Video-Streaming.html)                                                                                                                                                                  |
| Plex     | The universal decision request takes the item path, part and media index, client profile and direct-play/stream preferences. Plex returns a decision with track-level decisions. This is a distinct protocol.                                                                      | [Plex Media Server API, transcode decision](https://developer.plex.tv/pms/)                                                                                                                                                                                                                                                                                |
| Silo     | Its Jellyfin compatibility layer covers movie/TV catalogue, watch state and playback. It evaluates bitrate, audio channel limits, container constraints and subtitle profiles. Its native v2 HTTP API exposes the v3 playback protocol with evidence, a plan ID and replan events. | [compatibility contract](https://github.com/Silo-Server/silo-server/blob/866af59946de/docs/jellycompat-api.md), [native OpenAPI](https://github.com/Silo-Server/silo-server/blob/866af59946de/contracts/api/v2/openapi.json), [native negotiation](https://github.com/Silo-Server/silo-server/blob/866af59946de/docs/architecture/playback-protocol-v3.md) |

Silo documents a concrete interoperability failure: a Jellyfin Android TV client repeatedly restarts a remux when its chosen HLS track cannot be mapped to a stream index. Silo's compatibility response changes which URL it advertises. Some registered routes deliberately return an empty list, such as group playback discovery and installed Jellyfin plugins. Its native evidence and recovery contract is not promised on the compatibility endpoint.

**Inference.** Share request/response parsing only for the verified Jellyfin-shaped subset and contract-test it against each server. Probe optional features, carry original source/session IDs, expose track details and the reason for each conversion, and reject any plan containing burn-in. Plex needs its own adapter. Use Silo's native route for measured capabilities and recovery. A claim of full Emby compatibility on Silo remains unverified.

## Service clients and delivery

The owner selected SmartTube as the YouTube implementation reference and SmartTwitchTV as the Twitch implementation reference. These choices identify clients to study. The providers' published terms and product constraints below still govern a shipped integration.

| Project       | Observed access and delivery                                                                                                                                                                                                          | Primary evidence                                                                                                                                                                                                                                                                                                                                                          |
| ------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Invidious     | Self-hosted frontend using internal YouTube clients and a companion for streams. The web player offers adaptive DASH and source files.                                                                                                | [API client](https://github.com/iv-org/invidious/blob/577e6e6d7fad/src/invidious/yt_backend/youtube_api.cr), [browser player template](https://github.com/iv-org/invidious/blob/577e6e6d7fad/src/invidious/views/components/player.ecr)                                                                                                                                   |
| SmartTube     | Its MediaServiceCore library negotiates YouTube formats. The playback controller selects constructed DASH, a DASH manifest, HLS or a URL list depending on the result.                                                                | [format dispatch](https://github.com/yuliskov/SmartTube/blob/1b7f90c29a04/common/src/main/java/com/liskovsoft/smartyoutubetv2/common/app/models/playback/controllers/VideoLoaderController.java), [provider client](https://github.com/yuliskov/MediaServiceCore/blob/04c8dff1c433/youtubeapi/src/main/java/com/liskovsoft/youtubeapi/videoinfo/V2/VideoInfoService.java) |
| Juno          | Uses YouTube's own web and embedded players. The author describes no separate HLS or DASH resolver; the provider owns delivery.                                                                                                       | [author’s account](https://christianselig.com/2024/02/introducing-juno/)                                                                                                                                                                                                                                                                                                  |
| SmartTwitchTV | Registers a Twitch application. Native playback uses a Twitch HLS stream; the app's HTML controls and native player communicate through a bridge. Public developer API credentials alone do not establish permission for this player. | [architecture and registration](https://github.com/fgl27/SmartTwitchTV/blob/7ca7b76249b4/README.md), [HLS playback](https://github.com/fgl27/SmartTwitchTV/blob/7ca7b76249b4/app/specific/PlayHLS.js)                                                                                                                                                                     |
| S0undTV       | Historical developer notes say it played direct Twitch HLS and encountered stream-inserted advertising. The November 2026 feed identifies a beta build, but publishes no implementation for it.                                       | [developer changelog](https://github.com/S0und/S0undTV-Changelog/blob/c98587e00af05da813ca7ebd73014f8fcbb3cb06/index.html), [release feed](https://github.com/S0und/S0undTV/blob/0312e3c4671a/update.json)                                                                                                                                                                |

## YouTube TV sign-in and public APKs

Checked 2026-12-16. In the SmartTube revision reviewed, MediaServiceCore [reads client information from YouTube’s TV web app](https://github.com/yuliskov/MediaServiceCore/blob/04c8dff1c433/youtubeapi/src/main/java/com/liskovsoft/youtubeapi/app/AppServiceCore.java#L117-L154), [caches it](https://github.com/yuliskov/MediaServiceCore/blob/04c8dff1c433/youtubeapi/src/main/java/com/liskovsoft/youtubeapi/app/AppServiceCoreCached.java#L77-L105) and [uses it for device sign-in](https://github.com/yuliskov/MediaServiceCore/blob/04c8dff1c433/youtubeapi/src/main/java/com/liskovsoft/youtubeapi/auth/V2/AuthService.java#L40-L77). This does not establish permission for yaai.os to reuse that registration.

Checked 2026-12-19 at the same revisions. SmartTube separates the app registration from the viewer’s grant.

1. The [TV presenter](https://github.com/yuliskov/SmartTube/blob/1b7f90c/common/src/main/java/com/liskovsoft/smartyoutubetv2/common/app/presenters/YTSignInPresenter.java#L65-L86) displays a code and QR link. The [account manager](https://github.com/yuliskov/MediaServiceCore/blob/04c8dff1c433/youtubeapi/src/main/java/com/liskovsoft/youtubeapi/service/internal/YouTubeAccountManager.java#L76-L139) waits for approval, obtains a refresh token and uses the resulting session to list the viewer’s YouTube accounts. It associates the grant with those accounts and saves the selection.
2. The [sign-in service](https://github.com/yuliskov/MediaServiceCore/blob/04c8dff1c433/youtubeapi/src/main/java/com/liskovsoft/youtubeapi/service/YouTubeSignInService.java#L139-L190) exchanges the selected account’s refresh token for an access token. It sends the access token in the Authorization header and includes X-Goog-Pageid when the selected Brand Account has a page ID. Display names and avatars do not authorize requests.
3. For reads, the [content service](https://github.com/yuliskov/MediaServiceCore/blob/04c8dff1c433/youtubeapi/src/main/java/com/liskovsoft/youtubeapi/service/YouTubeContentService.java#L233-L255) checks sign-in and loads Home shelves. The [browse service](https://github.com/yuliskov/MediaServiceCore/blob/04c8dff1c433/youtubeapi/src/main/java/com/liskovsoft/youtubeapi/browse/v2/BrowseService2.kt#L25-L95) handles Home and Subscriptions. A browse POST can retrieve data without changing it.
4. For writes, [ratings and subscriptions](https://github.com/yuliskov/MediaServiceCore/blob/04c8dff1c433/youtubeapi/src/main/java/com/liskovsoft/youtubeapi/actions/ActionsApi.java#L14-L36) and [playlist edits](https://github.com/yuliskov/MediaServiceCore/blob/04c8dff1c433/youtubeapi/src/main/java/com/liskovsoft/youtubeapi/playlist/PlaylistApi.java#L17-L25) use specific actions under the selected account. [Watch progress](https://github.com/yuliskov/MediaServiceCore/blob/04c8dff1c433/youtubeapi/src/main/java/com/liskovsoft/youtubeapi/service/YouTubeMediaItemService.java#L154-L177) follows a separate path using playback metadata, duration and elapsed time.

In yaai.os, [[specs/youtube-source.spec]] covers the device challenge, refresh, reads and writes. Each local viewer has a grant per client. That local profile does not select a YouTube Brand Account. Without a registration, the TV cannot start the device challenge. Downloading a shared secret at launch would still disclose it to every TV.

The private yaai.os build bundles its own Google TV client ID and client secret. The owner authorized public distribution of the signed [TV 0.1.8 APK](https://github.com/AssisrMatheus/yaai.os/releases/tag/tv-v0.1.8). Anyone with the APK can recover both values and reuse the app’s identity. Those values alone cannot open a viewer’s account. In [Google’s device flow](https://developers.google.com/identity/protocols/oauth2/limited-input-device), the viewer grants access and Google issues separate access and refresh tokens.

**Inference.** Treat the 0.1.8 registration as disclosed. [[adr/0023-private-tv-registration.adr]] calls for rotation after disclosure. Before another public release, consider keeping the replacement secret on a trusted backend that handles device-code polling and token refresh, as explored in [[adr/0022-television-oauth.adr]]. This adds a service dependency for sign-in and refresh. See [Google’s OAuth policies](https://developers.google.com/identity/protocols/oauth2/policies).

## Ads and suggested content

| Project        | What the source says                                                                                                  |
| -------------- | --------------------------------------------------------------------------------------------------------------------- |
| Invidious      | "No ads", "No tracking"                                                                                               |
| SmartTube      | The README says it implements no provider ad display. SponsorBlock separately skips creator sponsor segments          |
| Juno           | Does not block ads; a premium subscriber sees none, as on the website                                                 |
| Moonfin        | Skips pre-rolls, intros, credits and SponsorBlock segments; offers trending, popular and service-chart rows           |
| Rivulet        | A "For You" row "that learns what you watch"; trivia during playback; a Discover area fed by TMDB                     |
| S0undTV        | The README advertises recommendation channels; the historical changelog reports pre-roll and mid-roll ads in streams. |
| SmartTwitchTV  | Optional proxy servers for the stream request                                                                         |
| Silo, Swiftfin | No statement about ads found in the files read                                                                        |

**Inference**: two findings bear on INV-PRODUCT-001 ([[invariants/product.invariants]]). An official embed player
brings the provider's ads onto the screen, which the invariant forbids anywhere in the product. Trending, popular,
chart and learned rows are suggested content that the household did not ask for unless a person configures them as a
source. Both are questions for the owner.

## Provider and store restrictions

Checked 2026-12-01. YouTube's API developer policies prohibit interfering with player functionality and blocking YouTube advertising. Related videos cannot be disabled with the iframe player parameter; setting rel to zero limits them to the same channel. Twitch's developer agreement requires its embeddable player unless Twitch gives prior written permission and prohibits interfering with player ads. Its embed requirements also prohibit obscuring player elements. Neither standard embed offers the product a general guarantee of an ad-free session containing only explicitly requested items.

Apple App Review Guidelines 5.2.2 and 5.2.3 require permission under the service terms and allow Apple to request authorization. Google Play's intellectual-property policy prohibits infringement and apps that encourage it. These policies do not establish whether a particular submission would pass review. Juno's author reports Apple removed the app after a YouTube complaint despite retaining the official player and ads.

**Inference.** Use SmartTube to study format choice and SmartTwitchTV to study remote controls and player ownership. An owner's preference for those clients confers no upstream permission. Keep in-app playback pending evidence of an authorized ad-free route. A user-invoked launch of the installed provider app is a separate action the shell can support. An API returning a home feed does not give a source permission to surface it; only pass through explicitly selected content or collections.

## Risks

- **Store distribution.** Silo lists Live TV, IPTV, playlists of remote streams and `.strm` shortcuts as permanent
  non-goals "in core, in a plugin, or in a client". Its stated reason: an app whose server plays arbitrary remote
  stream URLs "is read as a conduit for unlicensed content", and a takedown lands on the whole client suite.
- **Provider action.** YouTube told the App Store that Juno modified the website in a way it did not approve of and
  alluded to its trademarks; Apple removed Juno on 2024-10-01, though the author states it was a web view that
  blocked no ads.
- **Sideload only.** SmartTube is "not officially published on any app store" and tells users not to install it from
  one. Its readme opens with a notice that the author's build environment was infected with malicious software and
  that a few builds and the signing keys may have been affected.
- **Platform loss.** SmartTube notes that Fire TV devices from October 2025 no longer run Android and are not
  supported.
- **Breakage.** Unofficial access depends on a provider's private interfaces. Invidious pins Android app version
  strings in its source; Juno's author expected it to work "until/unless the YouTube website updates".
- **Liability.** Invidious and SmartTube both carry a liability section refusing responsibility for use.
- **Third parties.** A stream proxy run by someone else sees the viewer's requests (**inference** from the proxy
  settings; SmartTwitchTV's own wording was not read beyond its setting labels).

## Unknowns

- No prior written provider approval for a custom native player or an ad-free route was supplied.
- S0undTV's current beta, licence and caption implementation remain unpublished. Historical player and ad observations cannot certify its current behaviour.
- Juno's source is not public; everything here is its author's account.
- The date and scope of the SmartTube build incident are not stated in the readme section read.
- SmartTube describes its own ad behaviour. An authorization to offer that behaviour in another product was not found.
- AetherEngine's exception text was read only to its heading.
- How each client stores credentials was not surveyed.

## References

- [Rivulet by Gurley Studios](https://gurleystudios.com/rivulet)

- [Rivulet at de00a5e, 2026-12-01](https://github.com/l984-451/Rivulet/tree/de00a5e)
- [Moonfin Core at b01c250, 2026-12-01](https://github.com/Moonfin-Client/Moonfin-Core/tree/b01c250)
- [Moonfin wiki: Playback and Codecs](https://raw.githubusercontent.com/wiki/Moonfin-Client/Moonfin-Core/Playback-and-Codecs.md)
- [Swiftfin at f73445d, 2026-12-01](https://github.com/jellyfin/Swiftfin/tree/f73445d)
- [Jellyfin server at 9514e36, 2026-12-01](https://github.com/jellyfin/jellyfin/tree/9514e36)
- [Silo server at 866af59, 2026-12-01](https://github.com/Silo-Server/silo-server/tree/866af59)
- [Silo playback protocol v3](https://raw.githubusercontent.com/Silo-Server/silo-server/866af59/docs/architecture/playback-protocol-v3.md)
- [Silo non-goals](https://raw.githubusercontent.com/Silo-Server/silo-server/866af59/docs/non-goals.md)
- [Silo Android at 9a443da, 2026-12-01](https://github.com/Silo-Server/silo-android/tree/9a443da)
- [Silo Apple at 199deab, 2026-12-01](https://github.com/Silo-Server/silo-apple/tree/199deab)
- [AetherEngine licence, read 2026-12-01](https://github.com/superuser404notfound/AetherEngine/blob/main/LICENSE)
- [Invidious at 577e6e6, 2026-11-29](https://github.com/iv-org/invidious/tree/577e6e6)
- [Invidious companion](https://github.com/iv-org/invidious-companion)
- [SmartTube at 1b7f90c, 2026-12-01](https://github.com/yuliskov/SmartTube/tree/1b7f90c)
- [SmartTube MediaServiceCore at 04c8dff, 2026-12-01](https://github.com/yuliskov/MediaServiceCore/tree/04c8dff)
- [Introducing Juno, February 2024](https://christianselig.com/2024/02/introducing-juno/)
- [Juno removed from the App Store, 2024-10-01](https://christianselig.com/2024/10/juno-removed/)
- [S0undTV at 0312e3c, 2026-11-19](https://github.com/S0und/S0undTV/tree/0312e3c)
- [SmartTwitchTV at 7ca7b76, 2026-06-05](https://github.com/fgl27/SmartTwitchTV/tree/7ca7b76)

- [YouTube API Services developer policies](https://developers.google.com/youtube/terms/developer-policies)
- [YouTube iframe player parameters](https://developers.google.com/youtube/player_parameters#rel)
- [Twitch Developer Services Agreement](https://legal.twitch.com/en/legal/developer-agreement/)
- [Twitch embed requirements](https://dev.twitch.tv/docs/embed/)
- [Apple App Review Guidelines](https://developer.apple.com/app-store/review/guidelines/#intellectual-property)
- [Google Play intellectual property policy](https://support.google.com/googleplay/android-developer/answer/9888072?hl=en)
