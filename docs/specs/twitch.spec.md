---
description: Connect a Twitch viewer and read current broadcasts and game artwork for Live.
tags: [specs, tv, twitch]
---

# Twitch source

The Live worker reads Twitch on demand for a configured viewer.
[[adr/0021-service-stream-references.adr]] governs playback.

## Rules

### Device authorization

- Use the household's public Twitch client ID and request only `user:read:follows`. Never embed a secret.
- Start one grant with `device`. Return the device code to the worker and the activation address, user code, expiry and polling interval for pairing.
- Make one exchange per `poll` with that device code. Signal pending and slow down separately. Return the access token, expiry and rotating refresh token on success.
- The caller serializes `refresh` and replaces the single-use refresh token after exchange. Use `validate` to identify the signed-in viewer and check the token against this client. Keep credentials out of logs and addresses.

Supply the registered public client ID as the Gradle property `twitchClientId` or in the untracked TV local.properties. An unconfigured installation keeps YouTube usable and explains why Twitch is unavailable. Follow SmartTV Client’s activation address and code flow. Cancellation stops polling. Distinguish a missing grant, a temporary failure and a registration that requires a client secret. Explain that the last case needs a public client without deleting the grant. Keep the refresh grant in [[specs/profile-store.spec]] and access tokens on workers. Validate on restore, before directory use after an hour and on renewal. Never ask a viewer for an application ID, secret or token.

### Directory

- Search up to 100 matching live channels on Helix for the active viewer. Confirm the returned logins in one streams request and preserve channel search order. Skip offline results and never request unfiltered streams.

- `following` resolves the viewer from the bearer token, then reads followed live broadcasts in provider order. Follow cursors in pages of 100 up to Twitch's 2,000 followed broadcasters. Drop duplicate stream IDs after their first appearance and reject stalled pagination.
- `recent` batches up to 100 comma-separated logins into one live lookup. Never issue an unfiltered lookup for an empty or invalid history.
- `popular` and `category` request the first 100 live streams overall or for one numeric Twitch game ID. `categories` requests up to 100 top games with optional IGDB IDs and box art. Keep these independent so the host can defer and parallelize reads.
- Preserve stream ID, channel login, broadcaster ID, display name, title, game, language, UTC start and viewer count. Skip rows without valid identity or live status. Accept only the Twitch CDN's `previews-ttv` and `ttv-boxart` paths. Resolve preview templates at 640 × 360 and game covers at 285 × 380. Leave image downloading to the visible tiles.

### Playback

Resolve a public broadcast when it is selected, or when sustained focus prepares it under [[specs/tv-prefetch.spec#Intents]]. A prepared plan serves one start within two minutes. Keep the configured client and OAuth grant for Helix. Use Twitch’s public web PlaybackAccessToken operation anonymously at gql.twitch.tv. Require a matching channel and a non-forbidden grant. Send only the playback signature and value to Usher for a fresh channel HLS master. Never use a proxy, an external player or viewer credentials for public playback. Keep signed addresses out of history and logs. Retry by resolving anew. This household path does not establish distribution rights under [[adr/0021-service-stream-references.adr]].

When a Twitch live playlist marks a stitched ad or cue-out, start one check per break, at most once a minute. Keep playing the original during the check. Try anonymous web popout first. Only if that fails, try one anonymous iOS site grant for the same channel, following AdGuard Extra 1.1.41. Never request both at once. Reject a marked, unsupported or ended playlist.

Prepare one paused alternative at a time with an eight-second target live offset. Give it ten seconds to become ready with audio, video and at least three seconds buffered. Recheck its selected playlist before transferring the picture and sound. Discard pending work on pause, close, channel change or break end. When neither candidate qualifies, keep the original intact (INV-PRODUCT-001). Never report an ad impression or remove segments.

The opt-in Android instrument check `twitch` takes a public channel login. Check playlist decisions offline, then verify advancing playback and report probe, fallback and rebuffer counts. With `simulate=true`, inject a cue on the primary and require a real switch. With `stall=true`, delay popout startup and check that the primary keeps playing before the fallback. With `reject=true`, reject both alternatives and check the original. Never print signed addresses.

Use Media3 with HTTPS delivery hosts under ttvnw.net. Select supported AVC/AAC video variants up to 1080p60. Accept stitched Twitch breaks in the requested stream under INV-PRODUCT-001. Reject encryption and separate interstitial media on every playlist refresh. Keep YouTube validation unchanged.

### Chat badges

Read global and channel chat badge sets from authenticated Helix when chat opens. Merge by set and version with channel precedence. Return only title, set, version and validated Twitch CDN image, as in [[specs/twitch-chat.spec]]. No new OAuth scope.

### Transport

- Use one pooled HTTPS client on workers, with certificate and hostname verification, fixed Twitch origins, no redirects, eight seconds per request and a 1 MiB body limit. No frame work runs in this adapter.
- Return a stable error code on malformed input, denied credentials, transport or response failures. Keep an empty directory distinct from a failed read. Never pass through provider error bodies.
- Accepted couplings are Twitch public device grants, validation, Helix game and stream schemas, Helix `search/channels` with `live_only`, `is_live` and `broadcaster_login`, cursor pagination and Twitch CDN artwork templates.

## Covers

- `apps/tv/src/androidTest/kotlin/os/yaai/tv/DialogueCheck.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/VideoSurface.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/LivePlaylists.kt`
- `apps/tv/src/androidTest/kotlin/os/yaai/tv/StreamsCheck.kt`

- `apps/tv/src/twitch/playback.rs`

- `apps/tv/src/broadcasts.rs`
- `apps/tv/src/main/kotlin/os/yaai/tv/TwitchAccount.kt`
- `apps/tv/build.gradle.kts`
- `apps/tv/src/twitch.rs`
- `apps/tv/src/twitch/tests.rs`

## References

- [VAFT playlist detection and alternate players](https://github.com/ryanbr/TwitchAdSolutions/blob/master/vaft/vaft-ublock-origin.js)

- [SmartTV Client playback requests](https://github.com/fgl27/SmartTwitchTV/blob/7ca7b76249b4/app/specific/PlayHLS.js)

- [SmartTV Client device code](https://github.com/fgl27/SmartTwitchTV/blob/7ca7b76249b4/app/specific/AddUser.js)
- [Twitch device authorization](https://dev.twitch.tv/docs/authentication/getting-tokens-oauth/)
- [Token validation](https://dev.twitch.tv/docs/authentication/validate-tokens/)
- [Helix streams](https://dev.twitch.tv/docs/api/reference/streams)
- [Helix games](https://dev.twitch.tv/docs/api/reference/games)
- [SmartTwitchTV feed](https://github.com/fgl27/SmartTwitchTV/blob/7ca7b76249b4/app/specific/UserLiveFeedobj.js)
- [S0undTV features](https://github.com/S0und/S0undTV/blob/0312e3c4671a/README.md)
