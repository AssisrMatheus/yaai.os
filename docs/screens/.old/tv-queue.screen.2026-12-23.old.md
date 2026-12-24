---
description: Add, order and play one viewer’s music and video across connected sources.
tags: [screens, tv, playback, old]
superseded_by: '[[screens/tv-queue.screen]]'
commit: pending
---

# TV queue

## Name

Queue in TV Home and the playback icon row.

## Description

Line up music and videos, including repeated items, without leaving the current collection.

## View

Reserve a thumbnail beside every occurrence, both here and on the playback shelf. Resolve art by viewer, original source and occurrence. Keep labels and action targets stable while images load. Supply a quiet fallback for missing art. Use separate current and focused indicators. Retry a missing plan once after a short delay while the same occurrence remains visible. Fit three whole shelf slots at regular size and two at the largest scale.

```text
Queue
  Track · Jellyfin
  Episode · Plex
  Video · YouTube
```

## Data

Read only the active viewer’s [[specs/queue.spec]] snapshot and display labels. See [[specs/tv-library.spec#Queue]] for source identity.

## States

Empty, loading, ready, unavailable title and storage failure. Preserve the old order on failure. Keep unavailable entries available for manual retry.

## Lifecycle

Dismiss on viewer change or Home. Ignore stale player completions. Reopen at the selected occurrence after a restart.

## Props

Receive ordered occurrences and a selection. The row’s title and service identify it.

## Events

Add, remove, move earlier or later, select, next and previous. End advances. Failure skips that occurrence. Hold a completion that arrives during a queue read or edit. Apply it once after the update only if the same occurrence is still playing. A cancelled search may briefly delay an open. Keep Cancel available and do not mark a busy source as failed.

## Hooks and callbacks

Each play resolves the item afresh. Queue edits alone never start playback.

## Behaviours

For a YouTube occurrence, hold OK or use its action list for [[screens/youtube-home.screen#Watch history]]. This targets only YouTube watch history. Preserve every occurrence and the current selection.

During ordinary direct playback, the first available queued entry takes priority over automatic shelf or library continuation. Refresh this choice after edits. An explicit Shuffle keeps its own order until the viewer leaves playback or starts another title.

**Add**  
Hold OK on a result or use the playback icon row. On household items choose Add to queue in the details view. Choose the source for a matched result. Adding an occurrence keeps the current selection.

**Manage**  
Open Queue in a trailing drawer, choose an occurrence and select Play, Move up, Move down or Remove. Omit moves that would leave the list.

**Play**  
Keep discovery covered when changing titles or switching sources in playback. If loading lasts more than a moment, show a Cancel action. Back and Stop cancel immediately. Restore the collection label and focus on return. Start playback from Queue. Offer Previous and Next only when there is an available occurrence on that side. Refresh the controls after edits. Never interrupt playback for a missing neighbor. At the end return to discovery without wrapping.

## Navigation

Open from [[screens/tv-home.screen]], [[screens/tv-search.screen]] or the playback icon row. Back dismisses the current menu and restores focus.

## Input and accessibility

Use directions, OK and Back. Announce edits and failures. Distinguish the selected item and unavailable items in text.
