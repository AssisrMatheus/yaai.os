---
description: Listen to a library track, read its credits and control playback from the remote.
tags: [screens, music, tv, old]
superseded_by: '[[screens/now-playing.screen#Behaviours]]'
commit: pending
---

# Now Playing: Behaviours

## Behaviours

**Listen**
OK activates the focused icon. Up focuses the timeline for five-second steps, and Down returns to the icons. Back cancels a seek or closes a picker before leaving playback.

**Follow lyrics**
The lyrics icon or Down from the icons toggles lyrics while listening. Keep the sleeve and transport fixed. Replace credits with the active line, highlight the current word only with real word timings, and show line progress when timing permits. Derive the selection from the playback clock on every update, including pauses and seeks. Show loading, an instrumental gap or unavailable timed lyrics without interrupting sound. Back closes lyrics before leaving playback.
