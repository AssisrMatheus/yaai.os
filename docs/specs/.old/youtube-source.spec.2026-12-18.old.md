---
description: YouTube account adapter using Google device authorization, the YouTube Data API and the account's authorized TV endpoints.
tags: [specs, sources, old]
superseded_by: '[[specs/youtube-source.spec#Playback history]]'
commit: 42ec599c
---

# YouTube source: Playback history

- Start tracking by reading the video's playback tracking URLs from the TV player endpoint. Accept only `https://www.youtube.com` or `https://s.youtube.com` URLs under `/api/stats/playback` and `/api/stats/watchtime`. Create a fresh client playback nonce per session.
- On explicit Play, request account-bound tracking metadata from the signed TV player in parallel with stream resolution. Read playbackStartConfig.startSeconds only for the exact recording and below its declared duration. Do not infer resume from a thumbnail percentage. Wait at most 250 ms beyond public resolution and ignore late resume results. Reading metadata alone must never create a watch record. Use the history client TVHTML5 5.20260901, Cobalt 4 and its player signature timestamp (20795 for the observed TV player). The general browse client can return UNPLAYABLE without tracking. Anonymous tracking can return success without updating the signed viewer. Require OK, an exact video ID, no ads and matching docid on both approved tracking addresses. For these Android reports use the authenticated www.youtube.com statistics routes, copying only ei, vm and of from the validated response with namespace yt. Pass only the tracking session to the account worker. Send account credentials only to the approved YouTube endpoints. Discard any formats in this reply. Never send a bearer to media hosts or to the separate public recording resolver. If tracking fails, keep playback running.
- The first progress report creates the watch record; every report then updates watch time from the previous to the current position with the video length.
- Never resolve or return stream URLs from the player response.
