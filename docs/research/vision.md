---
description: Landscape evidence, copy budgets and comparison criteria for the Vision TV theme.
tags: [research, tv, design]
---

# Vision reference study

## Read the picture first

The [Netflix TV sequence](https://downloads.ctfassets.net/4cd45et68cgf/61IUzZnwqhPnnjpf5OhOmf/400fcfd2c00744f7375bac0b584cd8b4/Wednesday-slide16.gif?w=2000) decodes to 191 frames at 1080 × 605.
I sampled one frame per second. The following proportions are estimates inside the pictured TV bezel.
The opening feature takes about 70% of the height. Under the logo sit one fact line,
three lines of synopsis and two actions. Only a sliver of the first rail remains.
Around the second sample the rail moves up. By the third, the feature has gone,
the navigation remains and one wide selection occupies about half the row.
Three lines of description follow the selected image. Neighbouring posters have no helper text.
Later rails repeat that structure. No resting row needs instructions for directional movement.

On the 1280 × 720 Shield baseline at abe2fa5, the first row starts around two thirds down.
It includes a full row of five, two lines of labels and the beginning of the next row.
Keep this browsing advantage. A wide selection that changes every sibling's position
would also work against the stable mixed feed in [[screens/tv-home.screen]].
Reserve one fixed editorial area for the selection. Preserve text inside video thumbnails.
The three supplied mobile stills show embedded title treatments and compact actions.
They are portrait evidence only. The headed web session exposed no measurable billboard.

## How much copy earns space

These are proposed limits for authored English copy, derived from the TV comparison.
Line counts include wrapping at the viewer's scale. Shorten labels before reducing type.
Never truncate a recovery instruction, identifying source difference or confirmation consequence.
Allow the full provider title in Details and preserve accessible names.

| Surface           | Resting budget                                                         | When to add more                                                                              |
| ----------------- | ---------------------------------------------------------------------- | --------------------------------------------------------------------------------------------- |
| Navigation        | One name per destination, zero descriptions                            | One focused name for an unfamiliar icon                                                       |
| Mixed Home        | One title up to three lines, one identity line and one timing line     | One category only if it distinguishes the item. Omit the eyebrow when the row already says it |
| Rail              | One heading, zero subtitles, two title lines per tile                  | One temporary hold hint for the entire row until learned                                      |
| Video             | Channel once, title and duration or Live                               | Put dates and views in details when they compete with the title                               |
| Film details      | One title, one fact group, up to three synopsis lines before expansion | Offer full text and distinguish editions only when there is a choice                          |
| Music             | Track and artist, album once if distinct                               | Lyrics get the reading space. No instructions between lines                                   |
| Playback          | Time pair and zero descriptions at rest                                | One focused action name on dwell. One heading per populated contextual row                    |
| Search            | One input prompt, one heading per group                                | A single reason and retry for a failed group. No empty-history tutorial                       |
| Settings          | One label and current value per row                                    | Up to two lines for the focused setting when its effect is hard to predict                    |
| Apps and profiles | One name per item                                                      | One disambiguator for duplicates                                                              |
| Pairing           | One instruction, address and code                                      | One expiry or recovery message replacing the instruction                                      |
| Confirmation      | One question, up to two consequence lines, two named actions           | Default to the safe action                                                                    |
| Empty or failed   | One cause, one next action                                             | Add a second sentence only when it explains what remains available                            |

Count the heading, the selected item and each visible status independently. Remove repeated section
names, action echoes and generic welcomes. Keep a unique remote shortcut discoverable.
For example, when a row already says Continue watching, the feature can say the year and time left.
A disconnected library needs a reconnect action. An empty queue needs the gesture for adding a title.

## Control evidence

In the [visionOS Community kit](https://www.figma.com/design/zu4ZGXwVf0eHFkV6YolaYk/visionOS-26--Community-?node-id=221-56229)
the supplied node is the cover. Metadata gives the following file units, without a TV conversion.

| Node      | Evidence                                                                                      | Interpretation                                                                      |
| --------- | --------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------- |
| 104:31506 | Material sheet shows a bright selected fill, separate control states and three text strengths | Keep the strongest contrast for remote focus. Mark persistent selection separately  |
| 501:4163  | Header examples show title alone, subtitle above or below. Variant 501:4164 measures 680 × 84 | Default to title alone. Use the extra line for a distinction the title cannot carry |
| 487:15548 | Alert action variants include 487:15549 at 280 × 44. Destructive text stays distinct          | Name the consequence with a verb even without color                                 |
| 106:93209 | Small hover text pill measures 85 × 26                                                        | Unsuitable as a TV target                                                           |
| 487:12321 | Segment variants separate count, selection and disabled state                                 | Use for modes in one task, keep destinations separate                               |

## Materials and measurement

The [renderer reference](https://github.com/SaMaili/liquid-glass-renderer/tree/255d1a1)
has a thirteen-sample downsample pass with axial taps reaching about 3.92 step units.
No root licence file was present in the inspected checkout. Use independent implementations.
For each axis, sum each stage's maximum tap offset plus sampler support in that stage's texels,
multiplied by its input texel pitch in screen pixels. Add maximum refraction in screen pixels
and round outward. Invalidate old and new moving bounds and propagate through subsequent layers.
A whole replacement still invalidates its entire sampled region. Test incremental results against
full redraws before enabling any smaller region. Media3's separate surface stays outside this path.

The inherited cold runs had 17 janky frames of 65 and 13 of 63 with p95 of 93 and 73 ms.
The live process snapshot had 40 of 371 and p95 of 48 ms, GPU p95 of 14 ms.
Its history mixes workloads. It cannot establish a change in cold performance.

## Implementation comparisons

The Netflix web Home captures from Mobbin, screens 5332472b-3278-4883-ade7-ca509256ea99, 9ee0498c-9807-411f-aa2f-f95d4cd319c4, 633eebb6-bb22-427d-bfbd-545a692ab3b3 and d4bf96f6-7935-452b-b25f-aadf77ad3ce2, show Wednesday, Outer Banks, The Last House on the Left and Grey’s Anatomy. The first three let imagery carry the canvas behind a left-aligned title, about two lines of copy and paired actions. The fourth places a genre menu below the navigation. Use this evidence for visual hierarchy only. The Wednesday TV sequence remains the directional reference. Preserve a complete authored frame for channel thumbnails.

The [Nucleo UI collection](https://nucleoapp.com/license) supplies the 18-unit artwork. Use one ink for navigation and controls. Preserve secondary opacity only where two parts communicate different meanings. Keep the same glyph throughout selection. Follow the Apple TV photo for a stable title and independent disclosure arrows. Never substitute text punctuation or emoji for missing artwork.

## Helium measurements

The signed-in Netflix desktop page in Helium exposed a 1031 by 510 CSS pixel viewport at the profile step. The heading was 32 px at 700, account labels 18 px at 500 and the image square 128 px with 12 px corners. Five items were 168 px apart inside 160 by 206 targets. The larger focus wrapper used a 16 px corner and a 150 ms color transition. No household details are needed to reproduce those relationships.

At 1463 by 726, navigation was 80 px tall, the billboard 1367 by 627 inset 48 px with a 24 px corner, logo 439 by 176 and synopsis 527 by 84 at 20 px. Actions were 48 px tall. The desktop rail contained five 267 by 150 images at an 8 px gap with 12 px corners. The centered hover preview expanded to 401 px wide with controls below the image. The detailed title panel was 850 px wide with a 479 px image and a 754 px reading area. Episodes use numbered thumbnails, title, duration and synopsis. The Recently Added ribbon was visible in the artwork without a distinct DOM label. The billboard paired informational callouts in the bottom right. Do not import Netflix recommendations or badges into user libraries.

The TV adaptation uses a single centered profile row, the same consistent initials and colors for each viewer, a short label and a separate Add profile target. Use a clear focus surround. Keep the first content row visible on Home and expand details to the television edges. No hover delay on the remote. Private evidence including presentation rules is under work/vision/netflix-helium.

### Helium flow study

The follow-up desktop pass contains 41 screenshots and 18 presentation stylesheet extracts in the private netflix-helium/flows directory. CSSOM omitted URLs and browser-redacted fragments. Use the computed values and screenshots to interpret incomplete rules. The complete observation log is REPORT.md. Measured desktop pointer dwell was about 430 ms before a roughly 300 ms expansion. Keyboard focus immediately outlined the card. Five-card paging took about 750 ms. Keep immediate remote focus, shorten movement to one retargetable step and reserve the larger preview for sustained attention. Home navigation should never wait for the desktop dwell interval.

The seasons dropdown included episode counts. Season replacement was immediate. Rows numbered episodes beside artwork and gave watched items a thin progress line. Continue Watching appeared empty on My Netflix for this session. It gives no evidence for a populated Home row. Retain the viewer’s chosen category order. Confirmed recency can mark an image, while prediction and promotional claims have no place in a personal library.

### Shield lens comparison

The debug gallery (revision 13406ad rendering, 720p SDR capture) warmed each case before resetting Android gfxinfo and sampling four seconds of continuous redraw. At 100 percent the moving opaque, flat diffusion, 48-wide edge, 96-wide edge and smoothed 96-wide edge cases rendered 246, 245, 245, 242 and 245 frames. Static glass rendered 245. Reduced motion at 110 percent rendered 246. All reported 0 janky frames, p95 5 ms total and 3 ms GPU. See private lens17a through lens17g captures and framestats. Histogram precision does not distinguish smaller differences. These runs exclude initial decoding and cannot predict cold Home, thermal limits or native video cost.

Use the 48-wide bilinear cascade for stills. It retained readable labels with no obvious block structure in the sampled Shield frames. The finer sample quadruples retained texel memory (5,184 to 20,736 bytes for this chart) without a clear legibility gain. A second transformed sample only in the curved edge adds a restrained response to nearby color. Opaque mode skips both texture samples. Keep native video on its own surface and use tint and edge light over playback. No framebuffer readback. Continuous live backdrop capture, full-resolution blur, smooth unions and spectral separation were not benchmarked.

Replace the small texture and invalidate the entire navigation boundary on artwork change. For future partial redraw, sum one input texel per bilinear reduction at its original pitch and one final texel for reconstruction. For exact halves this is (2^n minus 1) plus 2^n source pixels per axis. Transform to screen space, add maximum edge displacement (4 dp horizontal and 3 dp vertical) and one antialias pixel, round outward and union old and new bounds. Further kernel support must be added at its own pitch. No tiled path is enabled or validated.

The [YouTube Watch later collection](https://mobbin.com/screens/956abd37-8082-4deb-9633-75c93eab3fd4?utm_source=codex&utm_medium=ai-assistant&utm_source_platform=mcp) shows a persistent leading navigation column with a distinct current entry, a collection cover and ordered videos with duration over artwork. On television retain the first column. Give the remaining width to media, avoiding a duplicate static cover and small pointer-only affordances.

### Installed TV apps

At 320 dpi the stable SmartTube app showed four complete video cards and a partial next card. In the 640 by 360 review copy the unfocused pictures occupy about 134 by 74 px, approximately 201 by 111 dp. With the menu open three complete pictures remain. SmartTube 1b7f90c defines 200 by 110 dp and 14 sp badges in smarttubetv/src/main/res/values/dimens.xml. GridFragmentHelper adjusts width and height together with the available space. Use four 16:9 slots at the standard Home density and three beside navigation, allowing two larger or four compact cards in the latter. Keep independently selected text scale. Evidence smartRef22 and smartOpen22.

The installed Jellyfin TV app kept the selected series backdrop behind two lines of episode context and a low progress line. The installed Plex client used vertical posters for movie shelves below a wide feature. Use a quiet progress track, protect the reading side of a still and preserve the source ratio. These are observations from the physical Shield, not inferred phone behavior. Private captures jellyContinue22 and plexFeatured22.

### Library grids

The Plex Shield capture after reopening shows seven complete portrait covers across the frame with a collapsed sidebar, one partial cover and a thin progress line. Jellyfin uses wide episode stills and taller covers for titles. With Vision’s persistent categories, reserve the same approximate poster width over five columns at standard density. Keep the title available below the cover for accessibility, missing imagery and unfamiliar scripts.
