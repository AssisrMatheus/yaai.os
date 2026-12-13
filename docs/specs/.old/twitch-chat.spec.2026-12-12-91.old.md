---
description: Read a selected Twitch channel in the shared live chat panel.
tags: [tv, twitch, chat, old]
superseded_by: '[[specs/twitch-chat.spec#Emotes]]'
commit: 93e5d31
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

Use Twitch native emote ranges first, then exact BetterTTV channel, shared and global words in that order. Send only a validated numeric broadcaster ID for the channel catalogue. Build asset URLs from validated IDs on fixed HTTPS origins. Fetch the two catalogues independently. Keep the existing per-panel image budget, static decoding, visible row loading and text fallback. Do not transmit message text or viewer identity to image providers.

Match only complete, case-sensitive words in message text. On the BetterTTV CDN request a static PNG sized for the inline slot, including for animated originals. Keep the 512 KiB per-image limit. Whole GIFs can exceed that limit even when their static frame fits.

### Badges

Read the ordered `badges` tag on each message. Show up to six different badge sets before the author, including broadcaster, moderator, subscriber and account badges. Match the exact set and version against the global and selected channel catalogues from [[specs/twitch.spec]], preferring channel artwork. Keep authentication on the account worker. Load metadata alongside the anonymous room, never per message.

Reserve square slots at the chat text scale. Use each badge title for accessibility and the shared reader image budget for visible Twitch CDN artwork. Omit unknown badges and keep messages readable if badge metadata or images fail. Discard late results when the panel closes.

## Covers

- `apps/tv/src/main/kotlin/os/yaai/tv/Discussion.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/ChatEmotes.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/TwitchChat.kt`
- `apps/tv/src/test/kotlin/os/yaai/tv/TwitchChatTest.kt`

## References

- [Twitch IRC](https://dev.twitch.tv/docs/chat/irc/)
- [Twitch chat badges](https://dev.twitch.tv/docs/api/reference/#get-channel-chat-badges)
- [SmartTwitchTV live chat](https://github.com/fgl27/SmartTwitchTV/blob/7ca7b76249b4/app/specific/ChatLive.js)
- [S0undTV developer changelog](https://github.com/S0und/S0undTV-Changelog/blob/c98587e00af05da813ca7ebd73014f8fcbb3cb06/index.html)
