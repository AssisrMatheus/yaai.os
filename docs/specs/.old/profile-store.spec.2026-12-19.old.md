---
description: How device profiles keep grants, playback queues, recent searches and TV preferences separate across restarts.
tags: [specs, data, profiles, old]
superseded_by: '[[specs/profile-store.spec#Provider grants]]'
commit: bc67cc2c
---

# Profile store: Provider grants

- `profile_youtube` uses the composite primary key `(profile_id, client_id)`. Keep only the refresh token in `credential` for that OAuth client. Never persist temporary access tokens, client secrets, passwords or pairing codes.
