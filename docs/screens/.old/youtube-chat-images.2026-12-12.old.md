---
description: Original public image policy for TV chat.
tags: [screens, youtube, old]
superseded_by: '[[screens/youtube-playback-controls.screen#Android TV]]'
commit: pending
---

# Native chat images

Center BetterTTV emotes inline at up to 1.75 times the text size, preserving aspect ratio. Give YouTube's own emoji and member badges priority. Fetch their images only from HTTPS on yt3.ggpht.com and yt3.googleusercontent.com without credentials or redirects. Reuse decoded images while the panel is open and let failed downloads retry after a delay.
