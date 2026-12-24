---
description: Add, order and play one viewer’s music and video across connected sources.
tags: [screens, tv, playback]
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

Hold OK on an occurrence in Queue or the Play next queue row to remove just that occurrence. Keep playback running. For a YouTube occurrence, its action list still offers [[screens/youtube-home.screen#Watch history]].

Play available queue entries before the original next title, including during Shuffle. Remember the next item on the original shelf, channel, library or shuffled list until the queue runs out. Discard it on exit or a new direct selection. Refresh after edits. If no later item can play, check for other available occurrences before returning. A failure after removal advances just like an end.

Remove the playing occurrence at 90% of a known duration or on normal completion. Let it finish. Keep earlier stops and failed entries available. Repeated titles have independent occurrences. When playback starts outside Queue, count the first available match from the same viewer and source once.

**Add**  
Hold OK on a result or use the playback icon row. On household items choose Add to queue in the details view. Choose the source for a matched result. Adding an occurrence keeps the current selection.

**Manage**  
Open Queue in a trailing drawer, choose an occurrence and select Play, Move up, Move down or Remove. Omit moves that would leave the list.

**Play**  
Keep discovery covered when changing titles or switching sources in playback. If loading lasts more than a moment, show a Cancel action. Back and Stop cancel immediately. Restore the collection label and focus on return. Start playback from Queue. Offer Next for a playable successor or the saved continuation. Return to discovery when both run out.

## Navigation

Open from [[screens/tv-home.screen]], [[screens/tv-search.screen]] or the playback icon row. Back dismisses the current menu and restores focus.

## Input and accessibility

Use directions, OK and Back. Announce edits and failures. Distinguish the selected item and unavailable items in text.
