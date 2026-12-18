---
description: Connect profile-owned media servers to TV browsing and native playback.
tags: [specs, sources, tv, old]
superseded_by: '[[specs/tv-library.spec#Sessions]]'
commit: 37e232f4
---

# TV library worker: Sessions

- Create one server session per provider and active profile. Drop both when switching. Never reuse a challenge, cursor, artwork or token from a previous session.
