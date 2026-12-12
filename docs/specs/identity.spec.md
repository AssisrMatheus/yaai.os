---
description: How to recognise the same title across household sources without losing a playback choice.
tags: [specs, services, sources]
---

# Catalogue identity

Reconcile a bounded set of requested library or search results for one profile.
The caller supplies authorised choices from [[specs/plex-source.spec]] and [[specs/jellyfin-source.spec]] under [[architecture/sources]].

## Rules

### Evidence

- A choice carries the configured source and its local title ID. A shared name, year or local ID alone never establishes a match.
- Accept item-level IMDb title IDs with lowercase `tt` and at least seven ASCII digits, and TMDb and TVDB IDs with ASCII digits only. Require a positive value. Compare exact strings within each namespace. Leave a row separate if any supplied ID is malformed or no supported ID exists.
- Require the same kind (movie, series or episode). Episodes require the same season, first episode and inclusive last episode. Allow season zero for specials. Use the first episode as the last for a single episode. Keep incomplete, inverted or zero episode numbers and other kinds separate. Never substitute a series ID for an episode ID.
- Require exact edition and version labels, including absence. Reject blank supplied labels as matching evidence. A version label denotes a comparable release, not a server's local media key. Different known release years veto a match.

### Grouping

- Link choices of the same kind, episode coordinates, edition and version when they share an external ID. Consider all links in the batch before grouping.
- Group a connected set only if every pair shares an ID, agrees on every namespace and year present on both sides, and comes from different configured sources. Otherwise keep the entire set separate. A partial record must never bridge conflicting releases.
- Return each input once, retaining all original fields. Order groups by their first input and choices within a group by input order. The caller supplies one row per distinct source choice, in display priority order. Recompute when a page changes. Grouping neither starts playback nor transfers history.

## Covers

- `packages/services/src/identity.rs`
- `packages/services/src/lib.rs`
