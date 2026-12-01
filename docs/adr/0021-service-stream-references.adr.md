---
description: Record the implementation references and outstanding distribution conditions.
tags: [adr]
status: accepted
---

# Follow the selected Twitch and YouTube TV clients

On 2026-12-01 the owner chose SmartTwitchTV for Twitch and SmartTube for YouTube. The future source plugins should resolve the household's requested stream and negotiate native playback. The scaffold implements no source integration.

## Considered options

Provider embeds can display ads and unrelated suggestions. Explicit external-app launch is a different household shortcut. Compare the native playback paths, sources and terms in [[research/media-sources]] and [[research/video-playback]].

## Consequences

Implement independently. An upstream project licence and a working stream URL establish no provider permission for distribution. Require an authorised route satisfying INV-PRODUCT-001 before exposing in-app playback.
