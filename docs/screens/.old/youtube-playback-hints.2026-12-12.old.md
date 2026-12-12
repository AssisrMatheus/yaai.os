---
description: Control the current YouTube video from a strip over the picture.
tags: [screens, youtube, old]
superseded_by: '[[screens/youtube-playback-controls.screen#Android TV]]'
commit: pending
---

# Transport labels and choices

On Android TV keep text inside the TV safe area and above the transport when visible. Use hardware volume keys for output. Start focus on Play, Pause or Retry. Flank it with previous and next when queued, followed by the clock. Keep available live return, lyrics or credits, audio, subtitles and queue on the right. Group remaining actions in More, including source, speed, quality, add to queue and channel actions. Show the action names there. Back dismisses the list and restores More. Use the licensed Nucleo UI Fill Duo icons and a bright circular focus. Expose action names to accessibility services immediately. Restore remote focus after a pointer gesture or dialog dismissal without waiting for a second arrow press. Show a short label below the focused icon after a 700 ms dwell. Clear it after two seconds or on movement, dismissal or activation. Hide the video title during scrubbing.

Offer the active viewer’s [[screens/tv-queue.screen]] occurrences in order, starting focus on the next available item. Exclude the playing occurrence and failed entries. Include available playable siblings from the open library collection, explicit search results or videos with the same channel credit. Show the source or context, title and available artwork. Never fill gaps from a general feed. Keep queue management on its icon. Allow Back while loading and distinguish an empty selection from a failed read. Directions browse, OK or a click plays the chosen item, and Back restores the previous control without changing playback.
