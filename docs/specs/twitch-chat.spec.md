---
description: Read a selected Twitch channel in the shared live chat panel.
tags: [tv, twitch, chat]
---

# Twitch chat

The viewer can read a Twitch room independently of the video route.
Share the reader, typography, motion preferences and scroll behaviour of [[screens/youtube-playback-controls.screen#Android TV]].

## Rules

### Reader

Open the trailing reader for the selected channel only. Without a player, omit the placement button, focus the list on arrival and let Back or outside dismissal return to the caller. With a player, retain its side-by-side and overlay controls. Keep the latest 100 messages and preserve the reader's position during bursts. Closing discards pending work and shuts down the connection. An unavailable room shows the existing failure message. Reopening starts a fresh connection.

### Transport

Connect anonymously to Twitch's secure IRC WebSocket only on opening chat. Accept only validated channel logins and tagged messages from that room. Respond to keepalives without sending viewer data. Never send chat, account credentials or viewer identifiers. Parse off the UI thread. Bound the pending queue to 100 messages and deliver one batch per second to the reader. An empty batch keeps the current reading position and does not repeat a status announcement. Treat failed or closed sockets and joins unconfirmed after 15 seconds as unavailable.

### Emotes

Use Twitch native ranges first, then registered BetterTTV channel and shared names, 7TV channel names and BetterTTV global names. Match only complete case-sensitive words in message text. For 7TV use the active set’s outer name, never create spelling variants. Send only the validated numeric broadcaster ID to the channel catalogues. Read the 7TV response on a worker with a 4 MiB limit and retain at most 2,048 entries. Ignore provider-supplied URLs. Build artwork addresses from validated IDs on fixed HTTPS origins. Never transmit messages, account grants or viewer identities to image providers.

Load visible artwork only. Play animated originals inline using Android animated drawables. Share a decoder for repeated uses and invalidate just attached labels. Stop it when the last label detaches or the panel closes. Respect reduced motion and fall back to a still frame if animation fails. Keep the 512 KiB per-image read limit, prefer smaller animation renditions and account for compressed animation data and frame buffers in the 8 MiB panel cache. Preserve the original text when no image is available.

### Badges

Read the ordered `badges` tag on each message. Show up to six different badge sets before the author, including broadcaster, moderator, subscriber and account badges. Match the exact set and version against the global and selected channel catalogues from [[specs/twitch.spec]], preferring channel artwork. Keep authentication on the account worker. Load metadata alongside the anonymous room, never per message.

Reserve square slots at the chat text scale. Use each badge title for accessibility and the shared reader image budget for visible Twitch CDN artwork. Omit unknown badges and keep messages readable if badge metadata or images fail. Discard late results when the panel closes.

## Covers

- `apps/tv/src/main/kotlin/os/yaai/tv/ChatMotion.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/SevenTv.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/Discussion.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/ChatEmotes.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/TwitchChat.kt`
- `apps/tv/src/test/kotlin/os/yaai/tv/TwitchChatTest.kt`

## References

- [Twitch IRC](https://dev.twitch.tv/docs/chat/irc/)
- [Twitch chat badges](https://dev.twitch.tv/docs/api/reference/#get-channel-chat-badges)
- [SmartTwitchTV live chat](https://github.com/fgl27/SmartTwitchTV/blob/7ca7b76249b4/app/specific/ChatLive.js)
- [S0undTV developer changelog](https://github.com/S0und/S0undTV-Changelog/blob/c98587e00af05da813ca7ebd73014f8fcbb3cb06/index.html)
