---
description: Which choices can proceed and which require owner review or hardware evidence.
tags: [architecture, old]
superseded_by: '[[architecture/open-decisions]]'
commit: pending
---

# Decisions awaiting evidence or acceptance

## Proposals

| Question             | Recommendation and consequence                                                                                                                                            |
| -------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Android TV renderer  | [[adr/0020-native-android-tv.adr]] proposes native rendering over shared Rust TEA. Approve the shell exception before implementation.                                     |
| Linux renderer       | [[adr/0019-gpui-renderer.adr]] pins a measured snapshot. [[research/renderer-dependencies]] separates exact dependency exceptions from unresolved maintenance advisories. |
| Plugin compatibility | [[adr/0017-version-capabilities.adr]] uses SemVer for releases and major versions per capability family.                                                                  |
| SQLite access        | [[adr/0018-sqlite-query-builder.adr]] recommends Diesel's schema-typed builder, off the UI thread.                                                                        |
| Initial locales      | Exercise English and French in this slice. Select additional shipping locales with the household's needs and translation ownership before adding them.                    |
| Linux playback       | The X11 SDR experiment used an installed LibVLC. Review native library redistribution and verify Wayland embedding before shipping a player.                              |
