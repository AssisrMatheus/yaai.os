---
description: YouTube account adapter using Google device authorization, the YouTube Data API and the account's authorized TV endpoints.
tags: [specs, sources, old]
superseded_by: '[[specs/youtube-source.spec#Video tile labels]]'
commit: '75e85698'
---

# YouTube source: Video tile labels

- Return optional channel, views, publication and duration labels from the same playable TV tile. Leave them absent in the initial Data API and lockup results. Keep the video when labels are missing or ambiguous.
