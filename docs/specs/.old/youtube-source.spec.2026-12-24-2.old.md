---
description: YouTube account adapter using Google device authorization, the YouTube Data API and the account's authorized TV endpoints.
tags: [specs, sources, old]
superseded_by: '[[specs/youtube-source.spec#Search and subscriptions]]'
commit: c64c29b
---

- Accept direct video tiles and direct `lockupViewModel` video entries only. For the latter require a title and matching content and tap target identifiers. In search also accept music entries with the same direct video watch action. Accept direct channel tiles and `lockupViewModel` channel entries when the canonical channel ID matches the primary browse action. Keep channels separate from playable indices. Selection (action 47) opens the verified Videos shelf of a channel from this account’s current search without changing the search cursor or subscription controls. List every upload on that shelf in shelf order, including one the search already returned. Skip sponsored entries, Shorts and nested menu targets.
