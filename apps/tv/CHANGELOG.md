# @yaai/tv

## 0.4.4

### Patch Changes

- 269abd0: Back from playback returns to the video you picked, on the same row in Videos or on a channel. Long grids and carousels reuse nearby cards, and consecutive recordings reuse a small buffer pool.

## 0.4.3

### Patch Changes

- c1dde06: Select a YouTube avatar in Search to open the same channel page you get from a video’s Channel menu. Back returns to your search results. Channel pages show the creator’s banner, backdrop and avatar when available, with a separate shelf for each public playlist of their videos.

## 0.4.2

### Patch Changes

- 2eec721: The Short, Medium and Long form shelves on Videos now show your personalized YouTube Home recommendations. Each shelf keeps YouTube’s suggested order.

## 0.4.1

### Patch Changes

- 7de6370: Hold OK in Queue or Play next to remove an item. Watched items leave the queue at 90%. After the queue finishes, playback returns to the original list.

  Keep the screensaver running while idle and restore it if Android restarts Home.

- 6663b75: Reduce memory use when browsing channel results and switching videos. Stop old video and subtitle downloads when playback changes, including reads stalled on the network.

## 0.4.0

### Minor Changes

- df78cb8: Find YouTube subscriptions grouped by video length below Watch later on Videos → Home. Reorder these shelves in Settings → Shelf order → Videos.

### Patch Changes

- df78cb8: Choose Off or 1–10 hours in Settings → Sleep timer. On the HY450 Max, the projector shuts down after a 15-second cancellation window. On Android TV players, enable yaai.os Sleep timer in Accessibility when prompted, then choose the duration again. SHIELD also sends the TV a standby command when HDMI-CEC power control is on and SHIELD is the active input.

## 0.3.1

### Patch Changes

- 93d930d: Choose a YouTube channel after connecting. Change it later in Settings under Connected services. Recommendations, Watch later and watch history follow the selected channel.
- ceb37da: Show Watch later on Videos Home and read channel names and upload times directly from compact YouTube cards.

## 0.3.0

### Minor Changes

- 85d6578: Retrieve and cache YouTube TV's OAuth credentials at runtime in local SQLite (like SmartTube), fall back to an encrypted phone QR handoff for a custom Google Cloud OAuth client when unavailable, and unify all YouTube Connect entry points across Home, Videos, Settings and Live.

### Patch Changes

- 5a3830d: Keep the household YouTube registration out of release APKs and fail the build if the file returns.
- 7cebe4f: Allow managed TVs to load a household YouTube registration at startup. Retry comment reads and playlist checks after token renewal without repeating edits.

## 0.2.0

### Minor Changes

- d90f8a7: Home is one view in one order. Selecting Home again lists its shelves and jumps to the one you choose, instead of switching to a category. Shelves without a saved position follow Continue watching, Come back to, Recently added, suggestions, YouTube, Watch later and channel groups.
- 266758f: During Twitch ad breaks, the TV keeps playing while it checks for a clean stream of the same channel. If the first check fails, it tries one more source. It switches only after the replacement has buffered, so you may be a few seconds behind live.

### Patch Changes

- cfa8945: Returning to Home now follows your shelf order even when TV channels load first.
- 76efd99: Home, Library, Videos and Live load before you open them: the focused profile, the focused tab and its right neighbour, the next collection down and the next page of a shelf are read ahead, and a YouTube video you rest on starts from bytes already in memory.
- 391914f: Search opens as one panel with results from the library, YouTube, Twitch and TV, recent searches as pills and multi-select filters.
- c10cea2: Show the clipped neighbouring video at both screen edges and load enough of each shelf to reveal that it continues.
- 42ec599: Keep YouTube loading during temporary startup failures and use the connected account for playback.

## 0.1.10

### Patch Changes

- a25afe4: The screensaver clock and playback details fade out before moving and fade back in at 90% opacity. NASA credits use smaller text and fade with the clock.

## 0.1.9

### Patch Changes

- 26aaa82: The screensaver moves the clock between corners and shows NASA photo credits when available. Text and icons are slightly transparent. With reduced motion on, still scenes change without a fade.

## 0.1.8

### Patch Changes

- Dusk now pairs your profile colour with two to five random accent colours. Stars twinkle gently. With reduced motion enabled, the scene stays still.

## 0.1.7

### Patch Changes

- 18bc97a: Dusk now mixes slowly animated scenes with NASA photos in the screensaver and behind service setup, Settings and the profile picker. Each scene uses your profile colour. Highlight another viewer to preview their colour. Open Settings → Screensaver → Preview now to try it.

## 0.1.6

### Patch Changes

- 9c1eef9: NASA images now rotate behind the app when featured artwork is unavailable. In Settings → NASA screensaver, choose when to dim the screen and show photos, the time and playback details. Shuffle now includes every playable title in a selection and keeps that order through playback.
- b802855: Open native Settings on projectors that omit the standard Android shortcut. Include firmware and projector controls in paired remote status.

## 0.1.5

### Patch Changes

- 9c43582: Choose a service directly from the new Vision welcome screens. In Settings → Connected services, connect or disconnect Plex, Jellyfin, YouTube and Twitch. Add, edit, replace or delete a Live TV source for your profile. If a new playlist fails to load, your current one stays in place.

## 0.1.4

### Patch Changes

- 0f849f2: Go directly to the YouTube activation code without a pairing file or server. Set a 1–10 hour sleep timer to request full shutdown. Check native Settings availability from a paired LAN client without opening Developer options.

## 0.1.3

### Patch Changes

- 18f5550: Check for updates from Settings and scan a QR code to set up private releases from your phone on the same home network, without ADB.

## 0.1.2

### Patch Changes

- 9a56ba2: Pair YouTube, Twitch, Plex and Jellyfin with a QR code or step-by-step instructions, open Developer options and control the foreground launcher with a paired local network remote.

## 0.1.1

### Patch Changes

- 68c82c4: Show YouTube channel and upload age, remove individual videos from watch history and install signed TV updates from Home.
