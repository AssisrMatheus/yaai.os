---
description: Native player negotiation, text delivery, controls and hardware verification baseline.
tags: [specs, player, old]
superseded_by: '[[specs/player.spec#Remote transport]]'
commit: pending
---

# Remote transport

Hosts translate native inputs to semantic actions. Back exits even during startup. Activate toggles playback or retries after failure. Relative seeks move five seconds and clamp to the known duration. A missing duration reveals the controls without committing a seek.
