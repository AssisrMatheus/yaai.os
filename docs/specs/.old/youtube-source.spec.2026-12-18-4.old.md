---
description: YouTube account adapter using Google device authorization, the YouTube Data API and the account's authorized TV endpoints.
tags: [specs, sources, old]
superseded_by: '[[specs/youtube-source.spec#Playback history]]'
commit: 37e232f4
---

# YouTube source: Playback history

- On explicit Play, use one signed TV player read for both tracking and the public recording request. Validate these independently on the account worker.
