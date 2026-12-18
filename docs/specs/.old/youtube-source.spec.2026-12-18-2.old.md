---
description: YouTube account adapter using Google device authorization, the YouTube Data API and the account's authorized TV endpoints.
tags: [specs, sources, old]
superseded_by: '[[specs/youtube-source.spec#Search and subscriptions]]'
commit: '75e85698'
---

# YouTube source: Search and subscriptions

- Accept direct video tiles and direct `lockupViewModel` video entries only. For the latter require a title and matching content and tap target identifiers. In search also accept music entries with the same direct video watch action. Skip sponsored entries, channels, Shorts and nested menu targets.
- Keep playable video tiles with valid identifiers and titles in source order. Ignore ads, promotions, Shorts, channels, nested menu actions and their cursors. Preserve empty lists, reject unrecognized roots and propagate request failures. Never substitute another feed.
