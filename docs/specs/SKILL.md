---
name: yaai-specs
description: Specs of code that has no better scope. Use when writing or changing the rules for a piece of code that no other scope owns, or when implementing code a spec here covers.
tags: [specs, index]
---

# Specs

A spec states what a piece of code must do. It lives here only when no other scope owns the code: screens go to
[[screens/SKILL]], repository tooling to [[repo/SKILL]], always-true rules to [[invariants/SKILL]].

A spec page is `docs/specs/<name>.spec.md` ([[repo/doc-kinds#spec]]) and contains, after the frontmatter and H1:

1. Two or three lines on what the code is for.
2. `## Rules`: its rules as checkable statements, one per bullet or H3 ("`<command>` exits 2 when ..."), each one a
   test can pin. Code cites a rule by its heading: `spec: docs/specs/<name>.spec.md#<heading-slug>`.
3. `## Covers`: the code paths it governs ([[repo/doc-links#Listing covered code]]).
4. `## References` when the owner gave references ([[repo/documentation#References footer]]).

Use the contracts indexed below.

## Which file to read

| You want to                                     | Read                                     |
| ----------------------------------------------- | ---------------------------------------- |
| Write or change a spec page                     | [[repo/documentation#Add a page]]        |
| Cite a spec from code or a test                 | [[repo/doc-links#Citing docs from code]] |
| Connect profile-owned media servers to TV       | [[specs/tv-library.spec]]                |
| Implement listbox                               | [[specs/listbox.spec]]                   |
| Implement roving-focus                          | [[specs/roving-focus.spec]]              |
| Implement selection                             | [[specs/selection.spec]]                 |
| Implement ui-kernel                             | [[specs/ui-kernel.spec]]                 |
| Plugin registry                                 | [[specs/plugin-registry.spec]]           |
| Message catalogue                               | [[specs/message-catalogue.spec]]         |
| Command runner                                  | [[specs/command-runner.spec]]            |
| Example service                                 | [[specs/example-service.spec]]           |
| Player                                          | [[specs/player.spec]]                    |
| YouTube source adapter                          | [[specs/youtube-source.spec]]            |
| TEA runtime                                     | [[specs/tea-runtime.spec]]               |
| GPUI adapter                                    | [[specs/gpui-adapter.spec]]              |
| Theme contract                                  | [[specs/theme-contract.spec]]            |
| Token machinery                                 | [[specs/token-machinery.spec]]           |
| Check pure layers and design-system constraints | [[specs/architecture-checks.spec]]       |

| Theme entry and return | [[specs/vision-flow.spec]] |

| Device store | [[specs/device-store.spec]] |
| Profile queue | [[specs/queue.spec]] |
| Jellyfin source | [[specs/jellyfin-source.spec]] |
| Plex source | [[specs/plex-source.spec]] |
| Profile store | [[specs/profile-store.spec]] |
| Media identity | [[specs/identity.spec]] |
| TV stream selection | [[specs/tv-streams.spec]] |
| Android video surface | [[specs/android-video.spec]] |
| Paired TV grant exchange | [[specs/television-oauth.spec]] |
| Live TV | [[specs/live-tv.spec]] |
| Twitch broadcasts | [[specs/twitch.spec]] |
| Twitch discussion | [[specs/twitch-chat.spec]] |
| Load the next TV content on focus intent | [[specs/tv-prefetch.spec]] |
