---
description: How a profile edits, advances and restores a mixed video and music queue.
tags: [specs, services, playback]
---

# Playback queue

One profile can line up video and music from several configured sources. The service decides which occurrence
comes next. The caller resolves that occurrence through [[specs/player.spec]].

## Rules

### Profile and snapshot

- Start empty. Require the active profile for every read, change and restore. Reject a mismatch before examining entries.
- The snapshot contains the profile, entries in order and the selected occurrence ID. Restore rejects duplicate occurrence IDs and requires an existing selection exactly when the queue has entries.
- Each entry records its occurrence ID, configured source ID, source title ID, video or music kind and availability. Use only opaque IDs. Reject title IDs containing anything beyond ASCII letters, digits, underscores, hyphens and dots on add and restore. Credentials, playback URLs and metadata stay outside the queue.
- The caller supplies authorized source references for the active profile, assigns a fresh occurrence ID per addition and filters stale player events by playback request as in [[architecture/async]]. The repository owns durable writes as in [[architecture/layers]]. This service exchanges plain snapshots and performs no I/O.

### Editing

- Append an available occurrence. Select the first addition without starting playback. Allow repeats of a title. Reject an ID already in the queue.
- Move an occurrence to a final zero-based position, preserving selection, availability and the relative order of other entries.
- Remove only the named occurrence. On removing the selection, select its immediate successor, otherwise its predecessor, otherwise nothing. Edits alone never request playback.
- Reject missing IDs and out-of-range positions without changing the queue.

### Playback

- Selecting an occurrence clears its failure and requests playback, including when retrying the same selection.
- Next and previous request the nearest available occurrence in that direction, crossing media kinds and sources without wrapping. Use next on normal completion.
- A failure for the selected occurrence marks only that occurrence failed and advances like next. Reject failures for any other occurrence.
- When no eligible occurrence remains in the requested direction, report the boundary and retain selection and failure state. Never retry automatically.

## Covers

- `packages/services/src/lib.rs`
- `packages/services/src/queue.rs`
