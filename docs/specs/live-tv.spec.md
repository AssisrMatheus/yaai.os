---
description: Profile IPTV sources, guide interaction and reminders.
tags: [tv, playback]
---

# Live TV

Connect a viewer to one playlist or account. Preserve the current picture while exploring the schedule.

## Rules

### Sources

Settings manages the current viewer’s one source. Return only the source type and whether it has an XMLTV override. Edit keeps blank fields, allows clearing the override and requires fresh Xtream credentials for another server. Replacement starts with blank fields. Cancel invalidates pending validation. Delete after confirmation removes the persisted source, guide choices, groups and reminders, stops playback, clears Home stations and rejects late jobs. On storage failure retain the current source.

Treat names enclosed in at least three hash marks on each side as section headings even if they carry an EPG ID. Carry the heading into following rows of the same provider category as searchable context. Keep single hash names. Normalize uppercase display titles while preserving network acronyms, region codes, resolution labels and authored mixed case. Keep provider identifiers stable. Validate replacement sources before changing persisted selections.
Xtream and signed M3U links require credentials in provider-defined paths or queries. Restrict this exception to the private transport and saved source. Never include them in diagnostics, reminder data or the guide.

Accept an HTTP(S) M3U URL or Xtream server, username and password and an optional XMLTV URL. Keep credentials private to the profile. Never log URLs. Fetch with bounded workers and timeouts. Budget 32 MiB of decoded programme rows and text on Android, reducing the future window before dropping current coverage. Make channels usable before schedule and on-demand work finishes. A guide failure leaves tuning available. Distinguish expired access and offer replacement. Keep the prior preview through failed replacement. Release it when the new source is saved. A successful playback retry restores the tuned station and reminder suppression. Group live variants by normalized station name and region, preserving numbered networks and time shifts. Rank advertised resolution descending, retain all streams for explicit selection. Keep on-demand titles separate.

### Guide

Global Search matches station names across the active lineup, independent of saved groups and guide filters. Reuse an in-flight lineup request on cold start. Return up to 100 matches with exact and prefix matches first, including logos, regions and provider categories. Revalidate the stable key in the full lineup before tuning. An empty group name selects the full lineup.

Rename the highlighted group independently of the current filter. Preserve station membership and Home shelf identity across renames. Older groups use their original display name as shelf identity.

See [[screens/live-tv.screen]]. Project bounded visible rows and a time window, preserving a common time across vertical moves. Search station names. Pin one station first and save multiple favourites by stable key per viewer. Store named channel groups as additional per-profile collections of stable station keys. Preserve older saved favourites and scope groups to the same source. Trim names, limit them to 40 Unicode scalar values, reject controls, blanks and case-insensitive duplicates, and keep long lists windowed. Group membership changes must preserve a valid selection even when the group empties. Select a live programme to tune and a future programme to offer Notify me. Persist title, station and start and end times. While the app is active, offer a due reminder across screens unless already tuned. Dismiss keeps playback. Accept pauses existing playback before switching. Never record.

### Playback

Use one native video surface. Reuse the common video overlay with a configurable TV action set. Buffering feedback follows player state and a bounded stall check while playing. Never report pauses as stalls. A continuous transport stream has no second recording download, even if the extractor reports a static timeline. Down opens a compact guide above uninterrupted playback. Show programme time and progress, channel choices and return to live. Avoid seeking on linear streams. Require player-reported seekability and a known duration before enabling on-demand skips or previews. Retry failures without losing the guide. Read format badges from the active decoded tracks. Round fractional frame rates to their common display rate. When frame rate is missing, require sustained regular video presentation timestamps before showing a rate. Never use the display refresh rate or HDMI audio output to infer the source format.

### Filters

Combine collection (channels, favourites, a named group or on demand), region, provider category, language and availability. Show current selections. Use provider labels for region and explicit language metadata or named language sections when available. Working means playback reached ready this session. Keep unknown streams in All, never probe the lineup. Include a with-guide choice and report matching and scheduled station counts. Build options on demand, show only a window and preserve Back.

## Covers

- `apps/tv/src/guide/groups.rs`

- `apps/tv/src/live/bridge.rs`
- `apps/tv/src/live/tests.rs`
- `apps/tv/src/guide/tests.rs`
- `apps/tv/src/guide/filters.rs`
- `apps/tv/src/iptv/lineup.rs`
- `apps/tv/src/iptv/xmltv.rs`
- `apps/tv/src/iptv/xtream.rs`
- `apps/tv/src/iptv/tests.rs`
- `apps/tv/src/iptv/titles.rs`

- `apps/tv/src/live.rs`
- `apps/tv/src/iptv.rs`
- `apps/tv/src/guide.rs`

## References

[Channels settings](https://getchannels.com/docs/apps/usage/settings/) separates quick browsing and favourite collections from tuning.
