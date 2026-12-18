---
description: How Android TV hosts native video, consumes selected streams and reports playback facts to Rust.
tags: [specs, playback, android, old]
superseded_by: '[[specs/android-video.spec#Transport]]'
commit: 42ec599c
---

# Android video surface: Transport

If a public recording URL returns HTTP 403 before the first ready state, stop retrying that address. Request one fresh public plan for the same video within the same playback operation. Keep the resume point, pause intent, queue entry and history session. Discard late results after cancellation. Never refresh again on a second failure, after readiness, on a quality change, on live playback or on authenticated library streams. Keep existing failure controls and queue handling when recovery is exhausted.
