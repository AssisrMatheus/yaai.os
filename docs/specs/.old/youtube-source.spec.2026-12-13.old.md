---
description: Previous sponsor category selection.
tags: [specs, youtube]
superseded_by: '[[specs/youtube-source.spec#Community services]]'
commit: pending
---

# Community services

- Desktop and Android workers use the same optional DeArrow branding and SponsorBlock segment lookups for [[screens/youtube-home.screen]]. Only canonical eleven-character video IDs qualify. Send four lowercase hexadecimal digits of the SHA-256 digest for lookups and select the matching entry locally. Only the selected thumbnail request carries the ID and frame time.
- Allow credential-free HTTPS GETs to `sponsor.ajay.app` and `dearrow-thumb.ajay.app` only. Verify host and certificate, refuse redirects, user information and explicit ports, and stop on cancellation or after five seconds. Limit JSON to 1 MiB and images to 2 MiB. Keep the original artwork and title or continue without skips on failure.
- Use the first non-original locked or non-negatively rated submission for each replacement. Strip `>`, collapse whitespace and reject remaining control characters or empty titles. Accept only finite non-negative thumbnail times.
- Keep up to 64 sponsor skips of at least one second in start order. Once per playback session, seek to a segment’s end on confirmed position inside it with more than half a second remaining. Ignore duration differences over two seconds when both durations are known.
