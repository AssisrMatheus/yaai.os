---
description: YouTube account adapter using Google device authorization, the YouTube Data API and the account's authorized TV endpoints.
tags: [specs, sources, old]
superseded_by: '[[specs/youtube-source.spec#Accepted couplings]]'
commit: pending
---

- MediaServiceCore V2 `Metadata` exposes generic `tileMetadataRenderer.lines[].lineRenderer.items[].lineItemRenderer` entries. Follow the July 2025 Home, February 2026 Subscriptions and January 2023 History layouts. Require two lines, a sole channel text on the first and a numeric `simpleText` with an accessibility label for views on the second. Allow a leading badge and an optional `•` followed by a numeric publication label without a second accessibility marker. Omit ambiguous rows, including live audience counts in runs.
