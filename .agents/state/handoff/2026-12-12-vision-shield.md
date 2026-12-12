# Vision Shield verification

No owner action needed. See the previous 2026-12-12-vision-tv.md handoff for implementation and scope. Verification only on T-003 and T-051, main at 9ef474a. No application edits. No jobs or unowned paths left. The original household f6ebb0f APK was restored with adb install -r and its installed SHA-256 matched before and after (7e9ff8dc903b433bde1a09b5475c755dd9679477c7189d1dcae3141bead6cbdc). Removed the temporary instrumentation package. No persistent setting changes. Normal playback can update service history. Left the Home navbar focused.

## Shield evidence

Elgato captures in work/vision are local and ignored. Prefix v81 except the build logs. Stock 720p SDR, input via adb.

- shows, seasons, second, seasonBack, season3, row2. Plex showed the same series backdrop on Specials, Season 2 and Season 3. Back restored the correct season. First-row titles remained above the next row, though the top of the text is slightly clipped. The source did not independently confirm a missing image.
- track, lyric. The sampled Plex track had no synced lyrics. The development gallery on the physical Shield showed three timed lines and word highlighting. Karaoke.mp4 shows upward motion across the phrase boundary. Reduced2.mp4 shows an immediate switch. The earlier Reduced capture reused the activity and is invalid.
- frCC, fr120 and ptCC. At 110 percent interface size both locale layouts fit. The 120 percent subtitle preview updated. Gallery sample dialogue stayed English because SettingsPage constructs SubtitleSample with host instead of labelsContext. Household uses host for both. Gallery preferences were in memory.
- outage, disconnect, recover and resumeBuffer. Local outage simulation recorded 18 failed reads. Playback remained ready through seconds 1, 7, 13 and 19 with resumed buffer growth. No device networking changes.
- verification81.log and verification81test.log record debug and instrumentation builds. dialogue.log and details.log both passed using os.yaai.tv.test/os.yaai.tv.DialogueCheck on the Shield. Includes overlapping timed cues, seeks, styling, attachment skips and long-detail scroll with focus restoration. The raw SubtitleView in the test uses its own styling.
- loaded, settled, subGrid, liveSeek, jump. Household Home stayed stable, Subscriptions filled the width and the live timeline moved to 08:02 behind with a single Jump to live. The paused seek showed buffering. Jump resumed playback.
- chat, chatIdle, chatFocus, chatToggle, chatOlder, chatBeside and chatReenter. Real messages, badges, emotes, header hiding and retained reading position across placement changes. Mixed input gap after touch-open and idle, first remote OK shows a tooltip over messages without the header. Second OK toggles. With remote-only opening, remoteChat, remoteIdle and remoteToggle show automatic bottom updates and one-press activation. remoteClose, liveBack, ytBack, homeBack and nav show return focus through More, the video, collections, featured action and navbar. No new crash logged.

## Next checks

Investigate mixed-input header wake and gallery locale propagation. Check the Library previous-row inset with tall titles. Still need a provider-backed synced song and a known missing season asset for end-to-end confirmation. No account mutations tested beyond playback. Private target/debug measured 19,142,976 KiB, under the 20 GiB threshold.
