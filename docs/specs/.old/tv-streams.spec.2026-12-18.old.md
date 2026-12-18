---
description: Select a compatible native TV stream from one requested YouTube extraction.
tags: [specs, playback, sources, old]
superseded_by: '[[specs/tv-streams.spec#Public recording request]]'
commit: 42ec599c
---

# TV stream selection: Public recording request

On explicit playback, the worker fetches the public watch page and uses its transient visitor context with the provider's VISIONOS 1.02 player protocol. Use bounded, verified HTTPS with no account headers, saved cookies, redirects, player script execution or provider code. Never return or store the visitor context. Keep this separate from the signed TV tracking response. Require OK, the exact video ID and direct unencrypted formats. Reject ads, DRM, unsupported live responses and access restrictions. Normalize MIME codecs, resolution, original audio and dynamic range into the selector's format fields. Only the worker hands approved URLs to the native engine.
