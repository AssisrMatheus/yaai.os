---
description: Read-only YouTube source adapter using the documented Google device authorization and YouTube Data API.
tags: [specs, sources, old]
superseded_by: '[[specs/youtube-source.spec]]'
commit: 85a312c
---

# YouTube source

The adapter obtains the household's explicitly liked YouTube videos using authorized API requests. It exposes metadata and an external watch URL, not a native stream or a recommendation feed. See [[adr/0021-service-stream-references.adr]].

## Rules

### Device authorization

- Accept a configured Google TV and Limited Input device OAuth client identifier and secret. Never embed credentials or expose credentials, device codes, or tokens in diagnostics.
- Request only the YouTube read-only scope. Return the provider's user code, verification URL, polling interval and expiration; perform one HTTP request per poll with caller-owned cancellation and scheduling. Distinguish pending, slow down, denied and expired from authorization success and request failure.
- Store tokens only in memory. Refresh with the provider when requested; retain the previous refresh token if the response omits a replacement.

### Liked videos

- Use authorized `videos.list` with `myRating=like` and `part=snippet`. Return the provider's order, video identifiers, titles, optional thumbnails and pagination token. Build an external watch URL from a validated identifier.
- Use HTTPS with certificate validation and bounded request duration. Reject HTTP and malformed response failures without printing provider payloads or credentials.
- Load optional JPEG thumbnails only from approved YouTube image hosts and video-thumbnail paths, without authorization headers or redirects. Limit the request duration and downloaded body; treat absent, rejected and unavailable artwork as the same fallback.
- No unrelated suggestions, advertising, inferred preferences, scraping or native playback.

## Covers

- `packages/youtube-source/`

## References

- [Google OAuth for TV and limited-input devices](https://developers.google.com/identity/protocols/oauth2/limited-input-device)
- [YouTube Data API videos.list](https://developers.google.com/youtube/v3/docs/videos/list)
