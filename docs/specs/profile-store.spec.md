---
description: How device profiles keep their playback queues and recent searches separate across restarts.
tags: [specs, data, profiles]
---

# Profile store

One background database worker owns the profile repository. The composition root supplies its absolute,
platform-private yaai.os data directory. See [[specs/device-store.spec]] and [[architecture/layers]].

## Rules

### Device storage

- Create the directory if absent. Open `device.sqlite3` with bundled SQLite, restrict file access to the owner on Unix and apply [[specs/device-store.spec#Connection and migrations]] on every open.
- The worker can also pass its existing private SQLite connection to the repository. Apply the same connection settings and migration checks before using it.
- Apply the embedded Diesel migration `20261212000000` once. It adds only the permanent `profile` table and leaves other device data intact. No credentials belong in this table.
- `profile.id` is a positive SQLite integer primary key allocated in creation order. Names may repeat. List profiles by ID and read only IDs and names.
- `profile.display_name` is required text. Create and rename trim whitespace and require 1 to 64 Unicode scalar values without control characters. SQLite also checks length and rejects empty or space-padded names.
- Each operation addresses a profile by ID. Missing and out-of-range IDs return a missing profile error. Storage and decoding failures are recoverable errors. Never replace an unreadable value with an empty one during a read.

### Queue

- `profile.queue_json` is nullable JSON object text. Null means no save yet and loads as an empty queue. Replace it in a single update after checking the active profile against the queue.
- Persist a whole [[specs/queue.spec#Profile and snapshot]] snapshot because the caller reads it as a unit. Include its profile ID, optional selected ID and ordered entries with occurrence ID, source ID, title ID, kind and availability. Revalidate profile and snapshot on load. Preserve unsigned occurrence and source IDs exactly.

### Searches

- `profile.searches_json` is required JSON array text defaulting to `[]`. Keep the latest 20 distinct search strings per profile, newest first. Compare trimmed searches exactly. A repeated search moves to the front.
- Accept 1 to 256 Unicode scalar values after trimming, without control characters. Read and update the list in one immediate transaction. Clearing history changes only that profile's searches.

## Covers

- `packages/profile-store/`
