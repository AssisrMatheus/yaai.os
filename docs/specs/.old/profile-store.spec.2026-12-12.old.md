---
description: How device profiles keep grants, playback queues, recent searches and TV preferences separate across restarts.
tags: [specs, data, profiles, old]
superseded_by: '[[specs/profile-store.spec]]'
commit: fde71af
---

# Profile store

### Device storage

- `profile.id` is a positive SQLite integer primary key allocated in creation order. Names may repeat. List profiles by ID and read only IDs and names.

### Preferences

- `primary_color` stores one lowercase identifier per profile. Accept only `sea`, `sky`, `lilac`, `rose` or `amber`. New profiles and older objects without the key use `sea`. A present but invalid value, including null, fails validation. The theme supplies the actual colors.
