---
description: YouTube account adapter using Google device authorization, the YouTube Data API and the account's authorized TV endpoints.
tags: [specs, sources, old]
superseded_by: '[[specs/youtube-source.spec#Collections]]'
commit: cc9474d1
---

- On TV, account action 56 fills the running time shelves of [[screens/youtube-home.screen#TV collections]] after the first Home page. Read at most three pages of the signed-in subscription feed, in feed order, without touching the Home, row or Watch later cursors. Read the running time from the tile’s display clock (`m:ss` or `h:mm:ss`). Skip live tiles, tiles without a valid clock and video IDs already shown on this Home, and record the rest as shown. Label each tile `short` (at most 15:00), `medium` (above 15:00 and under 48:00) or `long` (48:00 and above) and return short tiles first, then medium, then long, each in feed order, with stable account indices. Keep no cursor for these shelves.
