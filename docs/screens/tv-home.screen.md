---
description: Start a TV session, open installed applications and recover access to the system.
tags: [screens, tv]
---

# TV Home

## Name

TV Home, root screen.

## Description

Start on Home. Combine the selected viewer’s Continue watching from Plex and Jellyfin with their signed-in YouTube Home feed. Installed television applications and device controls stay available without a connection or profile.
Show the active viewer’s circular emoji avatar beside their name at the top left and the device’s local time immediately to the right of the viewer’s name on the same text baseline. Use the system clock preference. Keep the time visible during navigation. For icon tabs show the accessible label below the icon after 700 ms of hover or focus. Clear it after two seconds or immediately on leaving, activating or losing window focus.

## View

```text
 Viewer name      Local time    Search    Queue    [Home]    Library    Videos    Live    TV    Apps    Settings

 Featured title                           [uncropped thumbnail]
 [video] [resume] [video] [resume] [video] ...
```

Search, Queue and Settings use icons with accessible names. Left and Right follow the displayed order.
Press Settings to open yaai.os preferences. Hold OK on the Settings icon or long-press it with a pointer to open the native Android drawer directly. Releasing after a hold must leave viewer preferences closed.

Show an Update icon immediately after Settings only when the latest stable GitHub release has a newer TV version and a matching APK. Keep navigation usable during checks and downloads. OK starts one download and reports progress. Verify the digest, package, newer version and installed signer before handing off to Android. Respect install permission and confirmation. Back or Left returns focus to Settings. On failure allow retry. An unavailable feed adds no control.

### For you

Show each identified title once across visible shelves. Prefer Continue watching, then Recently added, then suggestions. Keep a video once across discovery, Watch later and live returns. Show each station only once. Omit empty rows. Opening an individual collection still shows its full contents. Use the live source picker from [[screens/livestreams.screen#Behaviours]] for matching Twitch and YouTube broadcasts.

Home has one view and never swaps it for a category. Omit a generic For you heading and its empty line on Home, YouTube and channel recommendations. Retain named shelves and service warnings. Select a sole viewer automatically. For multiple viewers, ask before showing personal results. Show connected services independently and reuse the source picker, switching, queue and focus rules from [[screens/tv-search.screen]]. Fetch resume lists without recording a search. Group each source into named independent carousels. Show Continue watching, recently added movies and series grouped by show, YouTube Home shelves in provider order, Watch later and library suggestions when available. Open recent items at the movie or series page. On entry, keep the loading layout until the first library shelf in the saved order (Continue watching by default) arrives or the library reads finish. If the libraries have no titles, let YouTube answer before showing channels alone. Keep navigation available. Automatic focus on return follows the leading shelf as results arrive until the viewer takes control. Place each shelf at its position in the shelf order as its provider arrives, so Home is the same whichever source answers first. Without a saved position, order shelves as Continue watching, Come back to, Recently added, library suggestions, YouTube Home shelves in provider order, Watch later and channel groups. Preserve the focused title on late results, remember each row position and fetch continuations near either edge of the loaded content that has more results. Omit empty shelves. Down from navigation reaches the featured item. Use Resume with the saved time for a single partially watched source. Up from the first row enters the featured actions for the current title. Left and Right choose between the primary action and details or queue. Down restores the same card. Up again or Back returns to navigation. OK on a card still opens it directly. Moving past the lead row gives the space to the collection and enlarges the focused title within its row. Restore the feature on return to the first row or navigation. Keep the focused title as other providers arrive. Returning Home refreshes the feed. Activate the Home tab again to list the shelves now on Home from top to bottom, followed by pinned libraries. Name the unheaded suggestions shelf For you in this list. Choosing a shelf moves focus to its remembered card and aligns that row without loading anything. With nothing to list, the tab does nothing. For a dense video thumbnail, keep the whole image beside the title. Overlay the known video duration in the lower trailing corner of each thumbnail. For recordings with a positive watched percentage show the played and remaining parts along the bottom, below the clock. For confirmed broadcasts replace the clock and progress with the red audience badge from [[screens/livestreams.screen]]. Never infer a first watch from absent history. Keep two smaller title lines under neighboring videos while the focused title expands. Show the channel with each video. Place available duration and relative publication labels below the title. Keep recording views exclusive to the playback controls. Keep navigation available if artwork or a provider fails. When a service fails alongside usable results, keep the shelves and show the service warning.

When a carousel near the focused row has more results but fills no more than the displayed columns, fetch its next page once without waiting for focus, so the clipped next card shows that the row continues. Apply video continuations in place, with at most two new cards per frame while extending a row. Leave focus, existing artwork and row offsets untouched. While another request is in flight, remember demand at the current edge and recheck it on completion. Remember one Right at a loading edge and advance once when the neighbor arrives, only if the same card still owns focus. Leaving the collection cancels pending presentation.

Show Come back to using the same viewer history, dismissals and live checks as [[screens/livestreams.screen]]. Open a broadcast directly. Show one horizontal shelf for each named channel group saved in [[screens/live-tv.screen]], in creation order unless reordered in Settings. Use the group name as its heading and show available stations in lineup order, including a station in every group it belongs to. Select a station to tune it in TV. Omit empty rows and keep these shelves independent of library and video availability.

### Getting started and recovery

When disconnected, use the featured title layout on Home, Library, Videos and Live. Align the heading, one short line of context and compact service choices to the leading content inset. Use the shared NASA and Dusk background. Preserve legibility without the image. Use the normal paper focus fill. Missing YouTube registration counts as disconnected. In Videos offer connection inline and keep it available after cancellation.

On an empty Home wait for enabled services to settle. If disconnected, offer YouTube, Plex and Jellyfin directly. Start connection only on an explicit selection. Name the failed service when known. If loading failed, offer Try again. For an empty Home offer Search. Preserve the top navigation and allow Back from every action. Never treat recovery actions as titles. Cancelling setup from Home returns to the selected service.

### Featured artwork

Show [[screens/tv-screensaver.screen]] backgrounds only behind disconnected service setup on Home, Library, Videos and Live, in Settings and on the profile picker. Missing or loading media artwork never starts the rotation. Stop fetching and animating when leaving these views, losing focus, playing video or showing the screensaver. Fill the screen, dim the background and shade the title side. On the picker, colour Dusk with the hovered or focused viewer’s primary colour without selecting that viewer. Keep Settings rows and profile names legible across the screen. Omit the clock and media overlay. Keep the dark canvas until the first frame arrives. Honour reduced motion even when the idle timer is off.

Give the primary action a viewer tint, with a separate paper focus. For partially watched YouTube videos offer Continue watching, using a precise timestamp only when known. On return reflect the player’s last measured position on the matching card, without seeking or altering history. A pointer settling on artwork previews its title without activation. Remote input never waits for pointer dwell.

After focus settles on a film or series, prefer a legible transparent title logo in the headline space. Keep text as the accessible name and as the visible fallback for dark, opaque, narrow or unavailable artwork. Do not move the surrounding labels when a logo arrives. Never replace episode titles with a series logo.

Let wide library backdrops extend to the right screen edge behind navigation. Shade the top, title side and lower edge for contrast. Home uses landscape thumbnails exclusively. Check other matched sources for a wide still before composing a full-width fallback from the artwork. Keep authored YouTube thumbnails whole with a soft extension behind any uncovered edges. Keep portrait covers in Library. Preserve space while images arrive, clear stale art and keep title text readable on failure. Fade newly selected artwork briefly unless the viewer has reduced motion enabled. Focus remains immediate. Reserve each card’s image area before artwork loads. Use a muted media icon on a contrasting surface so unavailable art never looks like an empty slot. Limit decoded grid artwork to nearby rows. Prioritize the focused row and stop scheduling obsolete work while navigating. Restore the lead artwork when returning to navigation. Fit imagery without stretching and inset the image corners to follow the tile edge. Use a filled high contrast surface at focus. Let idle Home and YouTube artwork sit directly on the page with two lines for the title. Keep local source labels in Details and Search. For a single playable Home source with a known duration, show duration or time remaining under the featured title and inset a progress rail in the artwork when partially watched. Omit progress for multiple sources whose positions can differ.

### Typography

Use the same dark rounded surface and filled focus treatment for TV choice lists, including playback and discussion. Show an actionable focused row when a list opens, even after pointer input. Keep the current choice marked independently of focus. Separate previews with space and keep full comment text available on selection.

Use [Allo Variable 1.2.4](https://allo.joshpuckett.me/) under the bundled SIL Open Font License. Set the viewer name at weight 660, headings at 660 and interactive labels at 570. Use optical sizes matched to the role with moderate roundness. Keep system glyph fallback for unsupported scripts. Preserve caption styling separately.

### Preferences

Shelf order changes the visible vertical order and entry point of Home, Library, Videos and Live independently. Keep card identities, within-row order and provider cursors intact. Dynamic video shelves use their heading across feed refreshes.

Offer large, standard and compact thumbnail sizes. Use three, four or five media columns at full width. Default to standard. Keep remote navigation and nearby artwork aligned with the displayed count. Let the viewer adjust interface size to 90, 100 or 110 percent, reduce motion, choose a default video speed and request captions. Offer subtitle text at 80, 100 and 120 percent and a preferred language independent of the interface. Start with the device language. Prefer human captions in the requested language over automatic captions, then try the device language and finally an unspecified library track. Never start unrelated languages automatically. Leave every supported track selectable. Let viewers hide and restore Continue watching, Recently added, YouTube and Watch later on Home while keeping Continue watching, Recently added or YouTube visible. Home omits hidden sections. Watch later belongs to YouTube: with YouTube hidden it is hidden too and Settings says so. If a saved profile hides Continue watching, Recently added and YouTube together, show all four sections on Home and in Settings. Offer independent DeArrow and SponsorBlock controls. Group SponsorBlock and DeArrow under YouTube in Settings. Community lookups require opt-in. Keep device settings available on failure. After a save or cancellation, restore the selected setting even if the last input was touch. Apply saved changes to this viewer only. Restore them on selection and restart.

### Liquid Glass

Offer Liquid Glass in Settings independently of Reduce motion. When enabled, keep subtle directional highlights and tinted, translucent backgrounds on floating controls, sheets and preview labels. Sample only the application’s own featured artwork behind the navigation group. Keep the video on its own hardware surface. With Liquid Glass off, use opaque high-contrast surfaces with the same geometry, target order and labels. Keep focus filled in both modes. Apply the choice as soon as it saves without losing the current collection. Restore it per viewer.

### Queue

Open [[screens/tv-queue.screen]] for the current viewer. Hold OK on a YouTube recording to choose Add to queue or remove the recording from YouTube watch history as in [[screens/youtube-home.screen#Watch history]]. Use a dedicated title page for library details. Hold OK on a library item, or press Info, to see artwork, title, duration, source and synopsis where available. When the title or credits are clipped, offer Full details with the complete title, credits and any synopsis in one scrollable view. If only the synopsis is clipped, offer Full synopsis. Back returns to the same action. For multiple sources, avoid promising the resume time of one server for the others. Offer Play or Open and offer Add to queue only for playable items. Back restores focus. Keep short OK as direct access. Label the secondary action directly. Keep long presses available without instructional hints on shelves, in Library or in the empty queue. Keep the heading in place and give transient confirmation. Menu and Info provide shortcuts on remotes that deliver these keys.

### Library

In Library title details offer Mark watched and Mark unwatched for movies, episodes and seasons. Apply the choice to all matched sources for the selected title. Refresh the visible collection in place after a change, retaining focus when possible. Rebuild Home and Continue watching from the servers on return. Report incomplete changes.

Reserve a fixed sidebar origin throughout loading. Mount at most a row of new cards per frame. When a show is open, keep the series name above the selected season or episode with its available synopsis. Show the focused child as the collection heading. Beside the open list, keep both feature actions fully readable over shaded artwork and omit a repeated series name.

Open the collection list on entry. OK or Right chooses the focused collection and slides the list away. Focus the remembered card or first result when ready. Left at the leading edge brings the list back. Use a tinted well for the current route and a paper fill for focus. Settle vertical moves like Home, with the preceding Library captions fully above the viewport. Moving within a row preserves vertical position. Keep the focused thumbnail whole through the last card. Show a clipped part of the next card at the screen edge when the row continues. After scrolling, show the same amount of the preceding card at the opposite edge. Keep the first card and shelf headings on the normal content inset. When the collection list returns, clip the entire row at the list background throughout the slide and while open. If a season has no backdrop retain its parent show artwork. Calculate image bounds from the remaining width after margins, gutters and padding. Keep missing and loaded images in the same slot. In Plex and Jellyfin libraries use posters for films, series and seasons, landscape stills for episode lists, square covers for albums and a single list for tracks. Preserve the focused item on return. Above the poster grid show the focused title, brief context and up to two lines of synopsis with its own backdrop on the right. Keep the whole first poster row visible. This preview has no separate focus target. Fill its background with the blurred poster while loading and fade in the matching full-resolution still. Respect reduced motion.

When the page contains only tracks, Up and Down move by one title. Use source order. Keep the heading visible and restore the track on return. Other collections use the viewer’s grid density.

Library opens Home with Continue watching, Recently added and suggestions across connected libraries. Follow Home with actual library names in server order, merging equivalent names and including available collections. Keep source management in Settings. Preview the focused or hovered section after a brief pause, cancel abandoned reads, reserve the sidebar and artwork space and never let a late result move focus. Open one card per matched title using the preferred source. Allow switching in the player. If neither service is connected, offer Connected services in Settings. Allow retry after a failed load.

If no viewer is selected, open a dedicated full-screen profile page with a centered horizontal row of saved avatars above names, current viewer marker and a separate add target. Back returns to device navigation. Offer an option to create a named profile. Represent Plex sections with centered labeled media icons instead of empty image wells. Selecting a viewer drops all previous media sessions and clears the old grid before loading that profile. Before the first personal feed, require a viewer choice when several profiles exist. The development YouTube handoff belongs only to the original profile. Never silently carry it to another viewer. See [[specs/tv-library.spec]].

In Settings choose a service to manage the connection or disconnect with confirmation. Pair only on request through the short-lived code screen. Never store a pairing code. Back cancels pairing. Keep server-specific shortcuts accessible through connection management.

Open [[screens/tv-show.screen]] from a show, Go to show or Full details on an associated episode. Hold OK for title actions including Shuffle and play within the selected collection and Add to queue for playable items. Back restores the enclosing collection.
On a root library, hold OK or press Info to open it or add it to Home. Include the server type with the initial name to distinguish libraries. List pinned libraries after the shelves when the Home tab is activated again. Open one directly in Library, with Back to the server’s root. Allow renaming, moving, hiding and removing shortcuts under Home categories, including disconnected ones. Keep one built-in feed visible. If the list is full, show how to remove a shortcut.

Keep card widths and row alignment stable even if fewer than a full row of results load. In an empty folder, keep Library focused and let Back return to the parent collection. Omit a folder only if the source explicitly reports zero children. Use the folder title as the heading. Keep show and season together above episodes and artist and album together above tracks. Preserve that heading after playback, retry and on Back. In an empty folder keep the name alongside the empty message.

## Data

Read launchable TV activities on entry to Apps. Omit this launcher, deduplicate activities by package and sort by display name. Defer installed app labels and icons until Apps opens.

## States

While waiting for the first response, reserve a title area and preview plus the first media row on Home. Use rows in the available content area for YouTube, library, applications and search. Keep navigation actionable and hide placeholders on cancellation, error or an empty result. Pending imagery uses the same frame as the finished tile. Only remove confirmed black letterbox padding on 4:3 YouTube previews. Never stretch or clip authored imagery.

Keep navigation operable while loading. Show a translated status when loading, empty or unavailable. Apps retries discovery. On a failed launch keep focus and offer another choice.

## Lifecycle

When yaai.os is the default Home app, Android can start it before user storage unlocks. Show only the launcher mark until Android unlocks the user. Then load Home normally. Keep viewer data in credential-protected storage. Never take focus from another launcher or app after boot.

Refresh after returning from another application. Preserve the selected package if present. Return to Apps when it disappears. A new Home request returns to Home. Discard obsolete responses. On pause, even if a translucent activity leaves Home visible, end the player and cancel pending playback from Home, search, library and queue. A late result must not start playback, even after returning to the launcher. Allow folder requests from Library, Home and Search to complete. Back during an initial household open reloads the originating collection with fresh row references.

## Props

The system supplies the application list, display names, icons and system destinations.

## Events

Receive directions, activation, Back, Home and discovery results. Emit discovery or explicit launch requests.

## Hooks and callbacks

Focus and hover start the prefetches of [[specs/tv-prefetch.spec#Intents]]: a profile on the profile page, each navigation tab with the tab to its right, the collection below the focused one, the page after a shelf's last request and a held recording or broadcast. None of them changes this screen.

On resume in Apps request discovery. Accept only results for the current request. Leave selection unchanged on departure.

## Behaviours

**Browse**  
Left and Right move within the row. Up and Down move between rows, clamping the column in a short final row. Down enters the grid. Up from the first row returns to the active tab. On Home, align the focused row with the top of the grid on directional input and after late results. Keep the previous row’s captions out of the space beneath the heading, including on the final row. Leave free scrolling available for touch.

**Return**  
Back unwinds nested pages first. At the root return to Home and focus its first primary action. Back again focuses the Home tab.

**Activate**  
OK on an application opens it. Settings always offers device settings, even without a selected viewer. With a viewer selected it also opens their preferences. OK on Apps refreshes the list. Choose Videos to open YouTube collections.

## Navigation

Open [[screens/service-pairing.screen]] when a service issues a TV code.

Open [[screens/livestreams.screen]] from Live beside TV.

Open [[screens/live-tv.screen]] from TV between Live and Apps. Keep the same navbar mounted as it scrolls offscreen on OK or Down. Back from guide content restores focus to TV.

Videos opens [[screens/youtube-home.screen]] for the configured account and returns to the same control.

- Reached from: system Home or app launcher.
- Leads to: installed apps, [[screens/tv-settings.screen]], device settings or the original system launcher.
- Parent: none.
- Child subviews: [[screens/tv-search.screen]] and [[screens/now-playing.screen]] for a selected music track.

## Input and accessibility

Use four directions, OK and Back as above. Pointer activation selects the same target. Restore directional focus after touch and dialog dismissal so the first arrow moves immediately. Identify buttons by name, expose selection, keep the focused row visible and use a contrasting filled shape around focus.

## Covers

- `apps/tv/src/main/res/layout/home.xml`
- `apps/tv/src/main/res/layout/service_setup.xml`
- `apps/tv/src/main/res/layout/setup_action.xml`
- `apps/tv/src/main/kotlin/os/yaai/tv/ServiceSetup.kt`
- `apps/tv/src/androidTest/kotlin/os/yaai/tv/DialogueCheck.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/ProfilePage.kt`

- `apps/tv/src/main/kotlin/os/yaai/tv/TvUpdate.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/NavigationBar.kt`

- `apps/tv/src/main/kotlin/os/yaai/tv/HomeLive.kt`
- `apps/tv/src/guide/groups.rs`
- `apps/tv/src/guide/filters.rs`
- `apps/tv/src/live.rs`
- `apps/tv/src/live/tests.rs`

- `apps/tv/src/test/kotlin/os/yaai/tv/BrowseShelvesTest.kt`
- `apps/tv/src/androidTest/kotlin/os/yaai/tv/BrowseCheck.kt`

- `apps/tv/src/main/kotlin/os/yaai/tv/BrowseShelves.kt`

- `apps/tv/src/lib.rs`
- `apps/tv/src/android.rs`
- `apps/tv/src/main/`
- `apps/tv/src/test/kotlin/os/yaai/tv/PlaybackStartsTest.kt`
- `apps/tv/src/androidTest/kotlin/os/yaai/tv/DetailsCheck.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/HomeActivity.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/SearchPage.kt`
- `apps/tv/src/test/kotlin/os/yaai/tv/SearchPageTest.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/HomeBackdrop.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/OrbitPhotos.kt`
- `apps/tv/src/main/res/drawable/orbit_dim.xml`
