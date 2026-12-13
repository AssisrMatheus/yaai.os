---
description: Connect profile-owned media servers to TV browsing and native playback.
tags: [specs, sources, tv, old]
superseded_by: '[[specs/tv-library.spec#Discovery]]'
commit: pending
---

Return `shelf` on each mixed row. Keep `resume` playable in provider order. In `recent`, keep movies and group named episodes by exact show title and validated series ID within the source. Keep episodes without a validated series ID in a separate local folder with that title. Use the same distinction when matching history for suggestions. Open a verified Home show through the provider’s complete numbered episode listing. Without a series handle retain a local folder of recent episodes in season and episode order. Keep unnamed episodes individually playable. In `for_you`, use recently added episodes of those viewers’ shows, excluding exact resumed or recently watched keys. Group verified suggestions once per series and keep unidentified suggestions playable. Use the validated series backdrop and poster for grouped shows, omitting episode stills and summaries. Omit empty shelves. Reconcile identities within each shelf only. Artwork, queue and open use the provider’s original combined index, even when a shelf is absent on one server. A folder cannot be queued.
