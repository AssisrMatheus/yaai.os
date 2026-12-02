---
description: Which choices can proceed and which require owner review or hardware evidence.
tags: [architecture, old]
superseded_by: '[[architecture/open-decisions]]'
commit: 85a312c
---

# Decisions awaiting evidence or acceptance

## Owner decisions

Plugin is the installable unit. Ship bundled plugins and themes with runtime activation. Host shared logical contributions in theme-owned flows. The approved sample screen and both component contracts are indexed in [[screens/SKILL]] and [[components/SKILL]]. [[architecture/sources]] describes source negotiation. The Twitch and YouTube references are selected in [[adr/0021-service-stream-references.adr]].

Ship English (`en`), Canadian French (`fr-CA`) and Brazilian Portuguese (`pt-BR`) in this scaffold. Declared locales must have complete catalogues.

## Proposals

| Question             | Recommendation and consequence                                                                                                                                                                    |
| -------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Android TV renderer  | [[adr/0020-native-android-tv.adr]] proposes native rendering over shared Rust TEA. Approve the shell exception before implementation.                                                             |
| Linux renderer       | [[adr/0019-gpui-renderer.adr]] pins a measured snapshot. [[research/renderer-dependencies]] records exact renderer dependencies. The six approved maintenance exceptions expire after 2026-12-31. |
| Plugin compatibility | [[adr/0017-version-capabilities.adr]] uses SemVer for releases and major versions per capability family.                                                                                          |
| SQLite access        | [[adr/0018-sqlite-query-builder.adr]] recommends Diesel's schema-typed builder, off the UI thread.                                                                                                |
| Linux playback       | The X11 SDR experiment used an installed LibVLC. Review native library redistribution and verify Wayland embedding before shipping a player.                                                      |

## Evidence still needed

Measure on the slow TV. Verify HDR10, HDR10+ and Dolby Vision profile/container combinations and receiver output on hardware, with subtitles and controls. Verify screen-reader operation and the native shell catalogue export on each supported platform. Set platform-specific budgets only from representative device traces. Resolve provider authorisation before distributing the selected service integrations.
