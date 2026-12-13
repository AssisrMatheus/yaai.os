---
description: Control the current YouTube video from a strip over the picture.
tags: [screens, youtube, old]
superseded_by: '[[screens/youtube-playback-controls.screen#Android TV]]'
commit: e88129d
---

# Modal live chat and Back from the transport

For signed-in broadcasts, Live chat in More opens a trailing panel beside the video. Place a circular icon button at the top left of the chat panel beside the heading. Use layers to offer overlay and a divided screen to offer side by side. After 700 ms of hover or remote focus show the next action as a tooltip for two seconds. Name it immediately for accessibility. Activation switches placement in one step without moving the reader. Left or Right from any message returns to placement. Back or outside click closes chat and restores the picture.

After four idle seconds reclaim the heading area for chat until remote, pointer or touch input. Never let a poll reveal the header.

While playing, hide the transport after three seconds without input. Pause keeps the overlay visible. Back cancels startup or stops playback and restores focus.
