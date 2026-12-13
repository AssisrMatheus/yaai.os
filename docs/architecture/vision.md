---
description: Vision theme presentation on television and desktop, including focus, materials and typography.
tags: [architecture, tv, theme]
---

# Vision

The theme name is `vision`. Use [[research/vision]] for landscape observations and copy limits.
The desktop and Android hosts map the same purposes onto their own renderers.
Keep provider data, the queue and preference identity outside the theme.

## Reading order

On [[screens/tv-home.screen]] keep navigation fixed, a shared left edge and enough space
for a complete first row. A feature begins with its title. Group credit and timing below it.
Omit a repeated category. Reserve the picture column even while loading. Align the preview to the trailing edge. Keep library categories in place while restoring a provider. Cancelling clears pending geometry and restores the heading with focus in the list. A wide film still
reaches the right edge. Video uses the whole 16:9 frame, with title outside. Music uses a
square sleeve and the right column for credits or lyrics. Never repeat a generic help line.
Use the named app and its own artwork in Apps. Keep device settings reachable offline.

Keep the viewer name on one line and truncate long names before the local clock. A warm light fill with dark text means
the remote would act here. A saved choice keeps its indicator as focus moves. The active route
can use a shorter baseline mark while focus is in the grid. Back restores the calling target.
Use menus for finite choices, a stack for collections and a confirmation for destructive actions.
Keep current values aligned opposite setting labels. Compress distant metadata before primary text.
Allow long translated labels to wrap. A row is at least 48 dp high. The viewer's 90, 100 and
110 percent options remain separate from the thumbnail size choice and caption size.

When opening a playable sibling, keep the current player until the replacement plan arrives.
Use the selected occurrence for a queue choice. Never match artwork just by title.
For a page containing only audio tracks, use a single vertical list with one title per row.
Keep the album heading and artist credit. Omit repeated sleeve downloads. Restore the viewer’s grid on exit.

Settings occupies the canvas. Center the section name above a stable illustration on the left and the preference list on the right,
as in the [Apple TV photo](https://www.tomsguide.com/tvs/how-to-download-tvos-26-public-beta-on-your-apple-tv-4k). The root uses the wordmark and viewer name. Inside a section keep its Nucleo symbol stable. Align names and trailing values. Use the [Nucleo UI 18 chevron](https://nucleoapp.com/icon/chevron-right) only for disclosures. One warm row marks
focus. Use the same frame for value selection, category actions and return. Reserve dialogs for
text entry and failures. See [[screens/tv-settings.screen]].

## Native roles

The Android build resolves the same typed Vision canvas, content, accent, secondary text,
artwork, control and panel radii as GPUI. Generate platform resource names from those roles.
Keep Android-specific type rendering and material alpha in its adapter.

Use ink for the canvas, warm paper for text and focus, mist for credits and the viewer accent for played progress. Diffuse the accent into ink at 16% for glass panels and tool backings. Keep opaque panels solid. Use Allo with system fallback. Keep numeric clocks tabular.
Display titles use tight tracking and a three-line ceiling. Use a quieter, one-line credit.
Keep the same weight on focus. Use existing licensed Nucleo shapes with monochrome tint.
Group transport by purpose as in [Apple Music on TV](https://support.apple.com/en-gb/guide/tv/atvbef12564e/tvos).
Keep queue, credits and lyrics accessible from the player.

Use circular corners in native outlines. Artwork has an 8 dp radius to protect the image.
The tile adds 4 dp of inset, so its outer radius is 12 dp. A 24 dp panel with 12 dp of
padding contains 12 dp rows. Keep capsules for the continuous navigation group and
circles for standalone transport icons. Focus never resizes its owner.

## Motion and material

Directional focus and selection change on input. Fade a replacement still from partial
opacity to full in 160 ms using ease-out cubic (0.215, 0.61, 0.355, 1). Cancel the old
transition on a new identity. Reduced motion presents the final value immediately.
Do not animate the layout or the player clock. Seek owns its preview until OK or Back.

Use the retained, worker-downsampled artwork under navigation. The light edge follows
the silhouette. Sheets and media controls use tinted surfaces without video sampling.
In opaque mode use a solid panel with the same foreground pair and dimensions.
The independently composited decoder surface never feeds the UI shader.
Use [[screens/vision-gallery.screen]] for local control checks.

## Covers

- `packages/theme-vision/examples/android_roles.rs`
- `apps/tv/src/main/res/`
- `apps/tv/src/main/AndroidManifest.xml`
- `apps/tv/src/main/kotlin/os/yaai/tv/HomeBackdrop.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/NavigationBar.kt`
- `apps/tv/src/main/kotlin/os/yaai/tv/TileArt.kt`

## Discovery at two depths

The landscape Netflix Wednesday sequence changes the allocation of space once a viewer begins to browse. Adopt the change of emphasis while preserving the stable mixed order of TV Home. At entry reserve up to 240 logical units according to density for a two-line title, credit, timing and two 44-unit actions. A wide still reaches behind the controls. A video keeps its authored frame alongside the text. Only the current focus receives paper fill. The secondary action gives a short path to details or queue without long press. The first tile remains one Down from navigation.

From the second row onward remove the feature from layout and stop requesting its logos. Keep the category heading, navigation and artwork grid. Align the current row after reflow so rapid changes in direction cannot leave the target outside the viewport. Reflow once at the boundary without animating layout or delaying input. Return to the lead title on Back.

## Title page

Use the selected still at the right edge of a full-screen ink canvas. Keep the original ratio of posters and sleeves. Reserve the left reading column for the title, source and timing, a three-line synopsis and a narrow stack of actions. Focus Resume, Play, Open or source selection first. Use the same rows as other TV choices for queue and extended text. Back from the reader restores the selected row, Back from the page restores its calling card or feature action.

## Skip bands

SmartTube's SponsorBlockController.toSeekBarSegments computes start and end ratios against playback duration. SponsorBlockData maps sponsor to green. Use a vivid green band with square time boundaries and a narrow dark separation against the profile’s played progress. Paint above elapsed and buffered ranges but below the thumb. Keep the original accepted ranges after a skip. No second lookup, per-tick JNI call for display, or viewer identity crosses this boundary. Apply the same two-second duration tolerance as [[specs/youtube-source.spec]]. The existing provider only requests sponsor skips. Never invent categories or shade unreported gaps.

## Focused rail

The Netflix television sequence enlarges the title being explored. Give the active row an artwork-led focus while keeping other titles identifiable. Leave the first row compact under the feature. Deeper down, enlarge the current card, reveal the remainder of the row on either side and reserve enough space to see the following row. Move real controls, including hit regions and accessibility bounds. Keep the grid’s logical order, column count and remote behavior. On horizontal input retarget scale and translation from their current values over 135 ms using ease-out cubic (0.215, 0.61, 0.355, 1). Focus contrast changes immediately. Settle vertical row changes over 190 ms with the same curve. Snap under reduced motion. Reset transforms on collection replacement.

Keep text for the principal destinations. Give Search, Queue and Settings compact Nucleo symbols, exposed names and a tooltip below the icon after 700 ms of hover or focus. Do not shift adjacent destinations as focus changes.

## Anchoring choices

Keep playback choices above the trailing controls, leaving the center of the video clear. Use a bottom sheet only for the contextual shelf. Give collection pickers a leading drawer and queue management a trailing drawer. An occurrence is a title with a subordinate source line. Show a Nucleo check only on a saved choice. Retain the focus and cancellation behavior of the native list. In a carousel, clip only the selected title to its artwork, show its title and metadata across the reading width beneath it and retain up to two smaller title lines under neighbors. Text stays at reading size while the imagery expands.

## Retained navigation lens

The Shield uses an Android 30 hardware Canvas above a separate video surface. Keep a small diffusion bitmap on the artwork worker. Draw it through a rounded-rectangle mask with a second, inset edge sample compressed toward the lens center. Use a narrow directional glint to separate the edge from the page. This is a bounded approximation of refraction without color splitting. No camera or video sampling, CPU meshes, repeated full-screen blur or image readback. Opaque navigation disables both samples. On art changes invalidate the entire navigation group including the rim. Never reuse partial samples across a new image.

For a hypothetical partial renderer, propagate damage forward through every pass. A bilinear reduction by two can reach one input texel either side. Sum the per-level support times the input pixel pitch at that level, then add reconstruction support at the final pitch, the largest displacement and an antialias fringe. Round outwards and union old and new shape bounds. Feed that union through any later layer that samples it. Our full replacement of a bounded sample requires no dirty-region heuristic.

## Thumbnail time

Use tabular white digits on a compact ink backing, inset from the lower trailing edge of authored video artwork. Use four logical units of corner radius so the backing remains distinct from an interactive control. Counteract carousel enlargement to keep time subordinate to the title. Omit absent times. Keep controls and navigation monochrome. Reserve duotone for status or illustration where separate parts carry separate meanings.

For YouTube use the supplied lower-edge history treatment. The bright leading segment shows the provider's watched fraction and a muted tail shows the remainder. Never calculate a playback position from it. A single live lozenge in vermilion takes precedence over the time and track. Other provenance stays next to the featured title so thumbnails have at most one badge. Do not turn an unknown history state into a first-watch claim.

## Focus on imagery

In the first Home and YouTube rows, trace the thumbnail perimeter in paper with a narrow inset of dark space. Align the caption to the picture and keep it outside the outline. This keeps the art as prominent as the deep row while giving the feature room. Use the same focus boundary around a profile portrait. A check beside the name identifies the current viewer independently of focus. Reserve one grapheme for an initial and a larger monochrome identity glyph for profile creation.

## Playback shelves

Use the same ink, heading face, two-line titles and paper focus as discovery. One bottom material holds both horizontal rows. Each queue item pairs its title with a source. Channel and library cards add the available thumbnail. Keep the small art radius inside the larger control corner. The outer surface uses the panel radius to group both rows. Window each row independently to keep offscreen work bounded. Loading, missing results and failures occupy the row slot. Bind imagery without changing geometry. Preserve direct access to the separate queue management drawer.

## Viewer color

Sea is the original accent. Sky, lilac, rose and amber are equal alternatives for the active route, settings artwork and played media. Pair each with the dark canvas and always name a swatch in the viewer’s language. Keep paper for focus, dark ink for focused content, red for live, green for skipped sponsors and neutral buffer and remaining ranges. Use the same viewer accent on all elapsed tracks, including YouTube history, video and audio, the current lyric, progress indicators, primary actions and active navigation. Mix the viewer color into ink at 24% near the Settings illustration and 9% at midpoint. Music and featured video blend the accent into the artwork sample at 35% before darkening. Preserve original artwork, legibility masks and native video pixels. Preview by tinting the Settings artwork and backdrop locally. Only saved values affect the rest of the theme.

## Collection navigation

Outside Home, reserve a leading column for available collections or recent searches. Slide the list away on content entry and restore full width. Mark the current route with a tinted surface alone, remote focus in paper and inactive labels in the foreground color. Use control corners, a minimum 48-unit target and up to two lines. Fit whole 16:9 thumbnail slots to the available content width after sidebar and outer padding. Reduce grid columns by one when the sidebar is present. Never impose this on a single-column track list. In Library use 2:3 posters at four, five or six across beside the sidebar, square sleeves at three, four or five and 16:9 episodes at two, three or four. The 8 dp artwork corner fits inside the focus outline with a 4 dp inset. Mixed movie and episode shelves use matching landscape backgrounds and episode stills rather than shrinking episodes inside portrait slots. Artwork uses contain scaling, including posters and square sleeves. Do not crop authored text.

Library rows settle vertically like Home shelves. Align the focused row's top edge with the top of the viewport so no title or year from the preceding row remains, and let the following row show clipped below when more follow. Reserve trailing space so the final row reaches the same position with its focused thumbnail whole. Replay the 190 ms settle only when focus moves to another row. Left, Right and late layout passes keep a running settle untouched. Snap on collection entry or replacement, on a column change and under reduced motion.

## Loading and density

Retain existing preference values. Map the three stored density levels 4, 5, 6 to large, standard and compact media sizes respectively. A standard card is about 200 logical units wide. Derive height from 16:9. Remove a column when the category list is visible. Keep application icons independent. Draw initial media placeholders as one noninteractive canvas using the same width calculation as the real grid. Use static tonal variation so no animation competes with decode or accessibility. Replace with the actual rows independently of image arrival. Use a compact activity indicator for ongoing playback waits. Leave timeline, current image and available actions intact.

With three large tiles, reserve 176 dp for the feature and 288 by 162 dp for its video. Keep one title line above the credits and controls. Four and five tiles retain the two-line title. Initial loading and content resolve the same geometry. Delay the rotating wait mark by 220 ms, cancel on recovery or detachment and leave the text announcement independent of motion.

In the playback sheet, reserve three choices per row or two at large scale. Place a 90 by 51 dp image 16 dp from each cell start. Use the 8 dp artwork radius and a 4 dp radius on the two short placeholder lines to distinguish text from buttons. The row stays at its final height while awaiting a response. Replacing one row never restarts the other.

For a 4:3 YouTube container test both outer eighths for letterboxing on the artwork worker. Allow compression noise at the two seams. Require black across the outer portion of each band and check the inner rows for signal. Preserve non-black edges, unrelated aspect ratios and unpadded artwork. Use the same decoded frame for grids, feature, queue and related videos.

### Library preview

A compact 128 dp reading area above posters follows the Plex landscape reference. Use 94 dp at large poster size, dropping the synopsis before reducing controls. When focus changes, set the title immediately and request only the settled selection’s secondary artwork after 160 ms. Keep one backdrop and reuse its downsample for navigation. A later result cannot cross a row, viewer or page. Stretch a low-pass sample of the current poster across the image area immediately. Keep the actual poster intact in its grid slot. Fade the sharp still over that sample for 220 ms with ease-out cubic. Cancel on new focus, release the old still and switch directly for reduced motion. Missing backdrops retain the blurred artwork. Decode only a settled feature to the native application viewport, without enlarging smaller sources. Use the original image endpoint, not an intermediate thumbnail rendition. Keep credentials, limits and validation identical to ordinary covers.

### Home thumbnail selection

All Home media slots are 16:9. First try the current provider’s landscape still, then other verified matches on the same query. If none is wide, use a landscape detail of the cover for media, never a small portrait inside a wide slot. Original cover proportions remain available in Library. Never recrop authored YouTube thumbnails. Extend their edges with a soft sample when required. Prepare derived frames on the artwork worker and retain the current nearby-row limit.

### Service preview

Use the tvOS Settings split for the Library entrance. The leading list owns input. The larger right pane identifies the focused service with a landscape composition, its name and the viewer. One still takes the lead, with two smaller stills beside it when three are available. Use the artwork radius and a narrow gutter to show they belong together. Without artwork, center the monochrome Nucleo library or profile symbol in the viewer color. Keep a single title for profile switching. No action, instruction or badge belongs on the illustration.

Borrow up to three decoded Home thumbnails per service on entry. Use only the current viewer’s matching source choices. Never request a provider merely by moving focus. Release the borrowed images when leaving this entrance. Swap the illustration immediately with a short opacity settle, or instantly under reduced motion.

A viewer glyph distinguishes the name beneath a service from a destination. Keep pending tiles quiet. Once the provider supplies no usable picture, replace the empty well with a centered monochrome media symbol on the viewer-tinted surface. Preserve the exact artwork bounds and title. A successful late image takes priority.

### Home row mounting

At rest mount the first two rows, enough for the feature and a glimpse of the following row. When the feature collapses, keep the focused row and two successors available. Pointer scrolling advances the window at row boundaries. Preserve attached rows on reversal. Do not enqueue another layout every frame when focus is stationary. The provider list and its stable action mapping remain complete, while decoded artwork stays within the existing five-row window.

Use the same diffuse-to-sharp transition for a Home library feature as for a poster grid. Never present a thumbnail as the final still while the original request is pending. Resolve to the best available landscape thumbnail only when the original is unavailable. Opaque controls retain the artwork transition. Reduced motion swaps immediately. Keep YouTube's authored image in its own frame.

### Queue artwork

Reserve the same landscape footprint in the drawer and below transport. Request the queued video’s own backdrop first, then its primary image. Crop portrait fallback artwork to a landscape detail off the UI thread. Keep the square album sleeve intact over a diffuse extension and the full authored YouTube image visible. An occurrence’s opaque server key and media kind determine its request, never the displayed title.

### Buffered extent

The playback rail layers a low-luminance remaining track, a neutral buffered span, the viewer’s primary played span and a paper playhead. Use a perpendicular end mark to make a short buffer legible on a long recording. Preserve true positions. Sponsor bands sit above the track and below the playhead. Keep sampling the buffered end while paused. A full rail requires the end of the playable range or verified cache completion for every direct stream.
