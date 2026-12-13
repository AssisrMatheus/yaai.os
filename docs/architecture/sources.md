---
description: How sources and platform launchers respect the household's choices.
tags: [architecture]
---

# Requested media and app launching

A household configures a source and requests a library, subscription, channel, title or search. Carry that request's identity through discovery and playback. A source may expose the resulting rows only. A provider's recommendation, trending, promoted and autoplay rows have no originating request and are excluded. Cache entries include source, account, request and content-language settings.

The UI emits a launch or playback command. The service verifies the selected contribution is enabled and matches the request, then asks the injected adapter for an OS launch target or source playback candidates. OS launching is an explicit user action. Media candidates describe native track IDs, transport, container, dynamic range, audio and subtitle delivery. Reject subtitle burn-in before selecting a plan. Keep advertised capabilities separate from the player's reported active output.

| Source            | Negotiation boundary                                                                                                                                                                 |
| ----------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Jellyfin and Emby | Advertise a device profile and inspect the returned media sources and playback method. A compatible API is only a starting point; preserve separate discovery and capability checks. |
| Silo              | Compare the compatible API to its native plan identity, output evidence and recovery. Use a source-specific adapter when the generic route loses those capabilities.                 |
| Plex              | Use a separate server adapter for its metadata, decision and playback-session protocol.                                                                                              |
| Twitch            | Follow the SmartTwitchTV approach chosen by the owner. Native playback requires an authorised route satisfying the content invariant.                                                |
| YouTube           | Follow the SmartTube approach chosen by the owner. Native stream selection and independent UI presentation are subject to the same authorisation and content checks.                 |

Except for provider-inserted advertising in a requested Twitch broadcast per INV-PRODUCT-001, a service must decline an ad-bearing or otherwise incompatible presentation rather than silently substituting unrelated content. Do not infer that removing a recommendation row makes a stream ad-free. No source plugin for these services ships in the example. See [[invariants/product.invariants]], [[adr/0021-service-stream-references.adr]], [[research/media-sources]] and [[research/video-playback]].
