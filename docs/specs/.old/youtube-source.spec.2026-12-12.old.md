---
description: YouTube account adapter using Google device authorization, the YouTube Data API and the account's authorized TV endpoints.
tags: [specs, sources, old]
superseded_by: '[[specs/youtube-source.spec]]'
commit: d69dfe2
---

# YouTube source

### Transport

- Load optional JPEG thumbnails only from approved YouTube image hosts and video-thumbnail paths, without authorization headers or redirects. Limit the request duration and downloaded body; treat absent, rejected and unavailable artwork as the same fallback.

### Collections

- Home browses the authenticated TV target `default` used by SmartTube. Flatten playable video tiles from ordinary shelves in order. Keep the first playable occurrence per exact video ID on the page. When appending TV Home pages, skip IDs already on screen without changing the continuation. Ignore promotional shelves, nested actions and shelf-specific pagination. More follows the feed continuation.
