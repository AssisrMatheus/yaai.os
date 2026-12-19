---
description: YouTube account adapter using Google device authorization, the YouTube Data API and the account's authorized TV endpoints.
tags: [specs, sources, old]
superseded_by: '[[specs/youtube-source.spec#Device authorization]]'
commit: bc67cc2c
---

# YouTube source: Device authorization

- Public release builds must exclude the household registration even on the signing machine. Fail assembly if the release APK contains `assets/tv-client.json`. Without a configured client, account sign-in is unavailable. See [[research/media-sources]] for how SmartTube obtains its client.
- At activity startup on first account use, accept a private TV registration supplied by the device administrator through Android managed configuration. Read `youtubeClientId` and `youtubeClientSecret` together. Reject partial, blank, whitespace-bearing or oversized values. Only absent policy permits the private build asset. Use the same client for connection status and account operations until restart. Never persist the registration in app storage.
- After an unauthorized response refresh at most once and replay only known reads. Include comment and reply pages and outstanding playlist or Watch later confirmation reads. Preserve the confirmation target across token renewal. Never replay the edit, rating, vote, history update or subscription change.
- Use the owner’s Google TV and Limited Input registration directly for code requests, polling and token refresh. Private builds may package this registration under [[adr/0023-private-tv-registration.adr]]. Never log credentials or codes. No household exchange, document import or device enrollment is required.
- Request only the YouTube account scope, which rating, Watch later and history writes need. Return the provider's user code, verification URL, polling interval and expiration; perform one HTTP request per poll with caller-owned cancellation and scheduling. Distinguish pending, slow down, denied and expired from authorization success and request failure.
- Persist refresh credentials through the device store ([[specs/device-store.spec]]). Keep short-lived access tokens on the worker only. Refresh with the provider on restore and when requested; retain the previous refresh token if the response omits a replacement. Distinguish revoked grants from transient provider failures. When Google reports a grant without the requested account scope, require fresh sign-in.
