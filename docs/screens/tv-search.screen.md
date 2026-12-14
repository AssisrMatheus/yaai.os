---
description: Find a recording or video from the active viewer’s libraries or signed-in YouTube feed.
tags: [screens, tv, search]
---

# TV search

## Name

TV search, a destination in TV Home.

## Description

Enter a title once. Browse matching household media and YouTube videos as each service answers. Keep results from working services available through partial failures.

## View

Place New search, recent searches and Clear history in the left column. Keep results on the right while choosing another query. Only explicit submission replaces them. Back from the column returns to Search.

```text
 Viewer   Clock   [Search]   Queue   Home   Library   Videos   Live   TV   Apps   Settings
 Search term
 [Title and sources] [Title and year] [YouTube thumbnail and title] ...
```

## Data

Search only the active profile’s connections. Remember the most recent twenty distinct searches per viewer. Reconcile matching household titles using [[specs/identity.spec]]. Preserve each source choice. Never merge by title alone. Require each query word to occur in the displayed title or credits of at least one household source in the group. Ignore punctuation, spacing and letter case. Match an English word from the start of a word, so “NASA” finds “N.A.S.A.” and “NASA’s” without finding “Nanasawa”. Keep substring matching for numbers and non-ASCII words, including titles written without spaces. Leave full provider-specific fuzzy matches available in Library. Use the first line below each thumbnail for source labels so long titles cannot hide them. Show title and then available credits in the remaining space. Keep the complete title and credits in Details.

## States

Offer text entry, recent searches and clear history. Announce loading while providers are pending. Keep available results and name a service that failed when known. When a failed search has no results, offer Try again for the same query. Give empty results, unavailable accounts and failure distinct feedback. Repeat a search from the navigation to retry.

## Lifecycle

Cancel presentation on Back, Home, query replacement or a profile change. Ignore old completions. Keep the current focus when adding late results. Preserve a pending OK press and its original hold deadline when the same result gains another source in Home or Search. Never transfer a press across requests. Preserve the selected result when leaving playback. If Back interrupts an open, refresh the collection before allowing another selection. A pause alone accepts a completed folder in Library but never starts late playback.

## Props

Receive the active profile and connected sources. Return an explicit provider selection with its original result position.

## Events

Listen for text confirmation, search history actions, provider pages and failures. Publish results independently. Never open an item just because it appeared.

## Hooks and callbacks

A submitted query starts one request per available provider. Opening a folder hands navigation to that library. Opening a recording keeps the search in place.

## Behaviours

**Search**  
Choose Search or use the remote Search key. Pick a recent term or enter one with the system keyboard. Confirm to search. A blank query leaves the keyboard open. Clear history affects only the active viewer.

**Browse**  
Hold OK or use Info for household details as in [[screens/tv-home.screen]]. Down enters results. Use the directions to move and OK to open. For more than one source choose one explicitly before playback. Back in the results stops pending updates and focuses Search. Keep displayed results actionable. Keep discovery covered when changing titles or switching sources in playback. If loading lasts more than a moment, show a Cancel action. Back and Stop cancel immediately. Restore the collection label and focus on return. In playback, use the source icon to choose another matching source to carry over the playback position, pause state and speed where supported. Carry matching audio and text by language and role, using the label to distinguish alternatives. For separate subtitle files match a declared language and the same forced, commentary and hearing-impaired roles (including SDH and CC labels). Fetch the matching file afresh from the new source. Never carry addresses or group indices between servers. Keep subtitles off when disabled or ambiguous.

## Navigation

- Parent and return destination are [[screens/tv-home.screen]].
- Leads to the library, [[screens/now-playing.screen]] or [[screens/youtube-playback-controls.screen]].

## Input and accessibility

Expose source names and titles, visible focus, progress and an accessible text field. Keep Back available even when a service is slow.

## Covers

- `apps/tv/src/main/kotlin/os/yaai/tv/SearchPage.kt`
- `apps/tv/src/test/kotlin/os/yaai/tv/SearchPageTest.kt`
