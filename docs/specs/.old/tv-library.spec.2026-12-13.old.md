---
description: Connect profile-owned media servers to TV browsing and native playback.
tags: [specs, sources, tv, old]
superseded_by: '[[specs/tv-library.spec#Discovery]]'
commit: pending
---

Return `shelf` on each mixed row. Keep `resume` playable in provider order. In `recent`, keep movies and group named episodes by exact show title and validated series ID within the source. Keep episodes without a validated series ID in a separate local folder with that title. Use the same distinction when matching history for suggestions. Open a show as a local folder of those recent episodes. Keep unnamed episodes individually playable. In `for_you`, offer recently added episodes of those viewers’ shows, excluding exact resumed or recently watched keys. Omit empty shelves. Reconcile identities within each shelf only. Artwork, queue and open use the provider’s original combined index, even when a shelf is absent on one server. A folder cannot be queued.
