---
description: How device profiles keep grants, playback queues, recent searches and TV preferences separate across restarts.
tags: [specs, data, profiles, old]
superseded_by: '[[specs/profile-store.spec]]'
commit: ffc5c59
---

# Profile store

Each profile repository has a single background owner. The TV account worker opens its own connection only for YouTube grants. The library worker owns viewer selection and other profile writes. The composition root supplies its absolute,
platform-private yaai.os data directory. See [[specs/device-store.spec]] and [[architecture/layers]].
