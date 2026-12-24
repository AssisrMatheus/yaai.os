---
description: Find a title, video, channel, live broadcast or TV station across the active viewer’s connections.
tags: [screens, tv, search]
---

# TV search

## Name

TV search, a panel over TV Home.

## Description

Enter a term once. Browse household media, YouTube videos and channels, live Twitch broadcasts and TV stations in one grid as each service answers. Keep results from working services available through partial failures.

## View

Show one panel above a dimmed page. Place the field and Close on the first row. Place the filters on one row under the field. Place recent searches as a single row of pills under the filters, newest first. Both rows scroll sideways. Draw a divider, then the results.

```text
 [ Search field                                              ] [Close]
 (Source v) (Tags v) (Channel v) (Duration v) (Uploaded v) (Kind v)
 (recent) (recent) (recent) (recent) ...
 ---------------------------------------------------------------------
 [poster] [video ] [logo  ] [video ] [album ]
 [      ] [live  ] [video ] [poster] [      ]
 [video ] [avatar] [poster] [      ] [video ]
```

Lay results out as a masonry grid of five equal columns. Every card takes one column and its artwork keeps its own proportion, so heights vary. A film or show uses a 2:3 poster. A YouTube video, a live broadcast and an episode use a 16:9 frame. Music uses a square cover. A TV station uses its logo in a square. A YouTube channel uses a round avatar. Place each result in rank order in the shortest column, leftmost on a tie, so better matches sit higher and no gap opens. A result without artwork shows its initial.

Each card shows its artwork, a title of up to two lines and up to two lines of context. Label the origin on the artwork in the singular: Library, Video, Live or TV. A channel card names itself as Channel alone. Give each context field its own line where two are shown. Separate fields that share a line with space, never with a dot or a dash.

| Origin  | Context                                       |
| ------- | --------------------------------------------- |
| Library | Year, or the show, artist or album it sits in |
| Video   | Channel name, then upload age. Or Channel     |
| Live    | Channel name, then the game when known        |
| TV      | Region when the lineup names one              |

A video shows its duration on the artwork and a live broadcast its audience.

## Data

Search only the active profile’s connections. Remember the most recent twenty distinct searches per viewer as in [[specs/profile-store.spec#Searches]]. Only a submitted term is remembered.

Reconcile matching household titles using [[specs/identity.spec]]. Preserve each source choice. Never merge by title alone. Require each query word to occur in the displayed title or credits of at least one household source in the group. Ignore punctuation, spacing and letter case. Match an English word from the start of a word, so “NASA” finds “N.A.S.A.” and “NASA’s” without finding “Nanasawa”. Keep substring matching for numbers and non-ASCII words, including titles written without spaces. Leave full provider-specific fuzzy matches available in Library.

YouTube supplies videos, live videos and channels as in [[specs/youtube-source.spec#Search and subscriptions]]. Twitch supplies live channels as in [[specs/twitch.spec#Directory]]. Live TV supplies station names from the full lineup as in [[specs/live-tv.spec#Guide]]. Show at most twelve stations, twelve Twitch broadcasts and six channels for one term. Ask YouTube for its next page once when the first holds fewer than twelve videos, and again whenever focus reaches the last rows.

### Filters

Filters narrow the results already returned. They keep the order. Each filter is a dropdown under its own control, and every one takes several choices. A choice toggles in place and narrows the results at once. All, the first choice, clears the filter. Back folds the list. A filter with no choice set lets every result through. Mark every filter that is set and show how many choices it holds.

| Filter   | Choices                                                                                             | Reads                                                     |
| -------- | --------------------------------------------------------------------------------------------------- | --------------------------------------------------------- |
| Source   | Library, Videos, Live, TV                                                                           | The origin on the card                                    |
| Tags     | The categories named in the current results                                                         | The Twitch game and the station’s provider category       |
| Channel  | The channels named in the current results                                                           | The YouTube channel or the Twitch broadcaster             |
| Duration | Under 10 min, 10 to 15, 15 to 25, 25 to 35, 35 to 45, 45 min to 1 h, 1 to 2 h, 2 to 3 h, over 3 h   | The clock on a video                                      |
| Uploaded | Past day, 1 to 7 days ago, 1 to 4 weeks ago, 1 to 12 months ago, 1 to 5 years ago, over 5 years ago | A video’s upload age and a household title’s year         |
| Kind     | Music, Podcasts, Sponsored, Everything else                                                         | Music entries, the word podcast, reported paid promotions |

Each duration and upload range starts where the one before it ends, so several choices never overlap. A value on a boundary opens the later range: a 10:00 video is 10 to 15 min and “1 year ago” is 1 to 5 years ago. A broadcast that is live now counts as uploaded in the past day.

Tags and Channel appear once the results name any. They list those names in result order and start clear on each new term. The other filters stay set across terms until the panel closes.

A result that lacks what a set filter reads is hidden, since it cannot be shown to pass. Read the upload age from the provider’s relative label in English, Portuguese or French. A label in another language leaves the age unknown. Count a household title from the first day of its year. Say so when the filters hide every result.

Kind reads three facts. Music is a YouTube music entry or household music. No source marks a podcast episode, so a result is a podcast when its title or channel says so. Sponsored is a video with a paid promotion reported by SponsorBlock. Offer it only while the profile has SponsorBlock on, and ask about a video only while Kind holds Sponsored or Everything else. Hold a video back until its own answer arrives and show the loading note meanwhile. Ask again when a lookup was dropped before it could answer. Everything else is every result not shown to be one of the three, so a failed lookup lands there. Sponsored placements themselves never appear in results.

### Order

Rank every result by how its title matches the term, then keep each service’s own order inside a rank.

1. The title equals the term.
2. The title starts with the term.
3. Every word of the term starts a word of the title.
4. The title contains the term.
5. Anything else the service returned.

A later page of videos follows everything already shown, in the service’s order, so no card moves under the viewer.

Stations match by name alone. A station that only holds the term inside a word goes after every other result.

Inside a rank, take one result from each origin in turn: Library, TV, Live, then Video.

## States

Open on the field with recent searches below it and an empty grid. Announce loading inside the field while any service is pending and keep the cards that have arrived, so a late answer never moves the grid down. Keep available results and name a service that failed when known. When a failed search has no results, offer Try again for the same term. Give empty results, unavailable accounts and failure distinct feedback. A viewer with no remembered search sees no pill row.

## Lifecycle

Keep artwork for the visible results and up to one viewport on either side. Release it while full-screen playback covers Search or when Search closes. Restore nearby artwork on return without changing focus or scroll position. Ignore work for cards that left this range.

Cancel presentation on Back, Home, term replacement or a profile change. Ignore old completions. Keep the current focus when adding late results. Never open an item just because it appeared. Preserve the focused result when leaving playback or a dialog. If Back interrupts an open, refresh the results before allowing another selection. Opening a show, season or album closes the panel and hands navigation to that library. Tuning a station closes the panel and hands navigation to Live TV, as a station on Home does.

## Props

Receive the active profile and connected sources. Return an explicit provider selection with its original result position.

## Events

Listen for text confirmation, a chosen recent search, provider pages and failures. Publish results independently.

## Hooks and callbacks

A submitted term starts one request per available service and moves the term to the front of the recent row at once. Choosing a YouTube avatar opens the same channel page as holding OK on a video and choosing Channel in [[screens/youtube-home.screen#TV collections]]. Back returns to the avatar with the term, filters and results intact.

## Behaviours

**Search**  
Choose Search or use the remote Search key. The field takes focus. OK opens the system keyboard and its search action submits. A blank term leaves the keyboard open. Choose a pill to search that term again. A submitted term moves focus to the best match and keeps it there while slower services answer, until the viewer presses a key. Clearing history lives in [[screens/tv-settings.screen#Edit profile]].

**Browse**  
Down moves from the field to the filters, then the pills, then the results. OK on a filter opens its choices under it, and Up and Down move through them. Down and Up move to the nearest card wholly below or above, preferring the one under the focused card. Left and Right move along the row. A direction with no card keeps focus where it is, except Up from the top row, which returns to the pills. OK opens a result. For a household title with more than one source choose one explicitly before playback. A station tunes from the full lineup. Back in the results returns to the field. Back on the first row closes the panel and returns Home. Close does the same.

In playback, use the source icon to choose another matching source to carry over the playback position, pause state and speed where supported. Carry matching audio and text by language and role, using the label to distinguish alternatives. For separate subtitle files match a declared language and the same forced, commentary and hearing-impaired roles (including SDH and CC labels). Fetch the matching file afresh from the new source. Never carry addresses or group indices between servers. Keep subtitles off when disabled or ambiguous.

**Motion**  
The panel fades and rises a short distance on open and leaves faster than it arrives. Focus moves without a travelling animation. Reduce motion removes the rise and keeps the fade. It also makes the results, both rows and an open list jump to the focused item without scrolling.

## Navigation

- Parent and return destination are [[screens/tv-home.screen]].
- Leads to the library, [[screens/now-playing.screen]], [[screens/youtube-playback-controls.screen]], [[screens/livestreams.screen]] or [[screens/live-tv.screen]].

## Input and accessibility

Expose each card as its origin, title and context. Keep a visible focus ring on the artwork, an accessible text field and a named Close control. Keep focus inside the panel while it is open. Keep Back available even when a service is slow.

## Covers

- `apps/tv/src/main/kotlin/os/yaai/tv/SearchPage.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/SearchPanel.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/SearchResults.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/SearchFilters.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/BroadcastSearch.kt`
- `apps/tv/src/test/kotlin/os/yaai/tv/SearchPageTest.kt`
- `apps/tv/src/test/kotlin/os/yaai/tv/SearchResultsTest.kt`
- `apps/tv/src/test/kotlin/os/yaai/tv/SearchFiltersTest.kt`
- `apps/tv/src/main/res/drawable/search_chevron.xml`
