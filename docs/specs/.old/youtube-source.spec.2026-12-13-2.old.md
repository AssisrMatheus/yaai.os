---
description: Previous coupling between channel labels and view counts.
tags: [specs, youtube]
superseded_by: '[[specs/youtube-source.spec#Accepted couplings]]'
commit: f211181
---

# Accepted couplings

- MediaServiceCore V2 `Metadata` exposes generic `tileMetadataRenderer.lines[].lineRenderer.items[].lineItemRenderer` entries. Follow the July 2025 Home, February 2026 Subscriptions and January 2023 History layouts. Require two lines, a sole channel text on the first and a numeric `simpleText` with an accessibility label for views on the second. Allow a leading badge and an optional `•` followed by a numeric publication label without a second accessibility marker. For a confirmed live tile only, accept a single numeric audience label in simple text or joined runs after any badge, without a publication date. Preserve provider wording and the channel even when the audience is unavailable. Never treat runs as recording views.

- Return optional channel, views, publication and duration labels from the same playable TV tile. Make no extra request. Leave them absent for Data API and lockup entries. Keep the video when labels are missing or ambiguous.
