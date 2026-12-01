---
description: How images, artwork, icons, fonts and native video surfaces are described, sized, loaded, optimised and kept accessible.
tags: [best-practices, ui, assets]
---

# Images, icons, fonts and embeds

A media centre is mostly artwork; these rules keep it sharp, light and stable. Untrusted markup and uploads are also
covered by [[best-practices/security.rules]].

## Images

### BP-ASSET-001: Carry URL, alt text and both dimensions

Image data carries its URL, alt text, width and height, and every read selects all four.
Why: an image without dimensions has no box, and one without alt text has no meaning.
Check: review

### BP-ASSET-002: Fall back to the slot's ratio, never zero

When a source lacks dimensions, use the slot's expected ratio; treat zero as missing.
Why: zero dimensions collapse the box and shift the layout.
Check: review

### BP-ASSET-003: Derive requested image size from layout

Choose the requested pixel bounds from the slot’s logical width, columns, gutters and device scale. Limit the request to available source dimensions.
Why: A card should not download a full-screen poster.
Check: review

### BP-ASSET-004: Load images within the visible budget

Request visible thumbnails through a command, prefetch a bounded range around the viewport at lower priority, and cancel or coalesce requests as focus moves. Decode off the UI thread.
Why: A fast scroll should not start one unbounded task per item.
Check: review

### BP-ASSET-005: Use declared quality tiers

Image quality is one of a few declared tiers (photographs around 75, flat artwork and text around 90), each listed in configuration; a new tier needs a measurement.
Why: every extra tier is another variant to encode and cache.
Check: review

### BP-ASSET-006: Serve the most efficient format first

Offer AVIF before WebP where both are supported.
Why: the first acceptable format wins, so order decides what is served.
Check: review

### BP-ASSET-007: Cap sizes at the source resolution

The ladder of generated widths stops at the largest size the source keeps.
Why: upscaling re-encodes the same pixels at a larger cost.
Check: review

### BP-ASSET-008: Restrict image sources to authorised origins

The source adapter accepts artwork only from configured origins and approved paths, including the household’s configured local media server. Restrict redirects to authorised origins.
Why: Untrusted artwork metadata must not turn the media client into an arbitrary network fetcher.
Check: review

### BP-ASSET-009: Cache long only when URLs change with content

Use long cache lifetimes for images only when a replaced file gets a new URL.
Why: a long-cached URL whose content changes shows the old image.
Check: review

### BP-ASSET-010: Import static images and compress them first

Import static images so tooling reads their dimensions, and compress them before committing.
Why: dimensions come for free and the repository stays small.
Check: review

### BP-ASSET-011: Let resizing services do their own work

Images from a service that resizes by URL are requested at the needed size from that service, not passed through a second optimiser.
Why: two transformations cost twice and lose quality.
Check: review

### BP-ASSET-012: Use a loader with a measured purpose

Prefer a source adapter’s documented image variants. Add a custom decoder or resizer only when the source cannot meet the requested display size or format. Apply the same origin restrictions.
Why: Every extra transformation adds cost and another input boundary.
Check: review

## Icons

### BP-ASSET-013: Use theme-owned icon components

Render vector artwork through theme components with semantic colour, size and accessible purpose. Preserve its original view box and allow the layout to scale it.
Why: An icon fits the theme and remains legible at different densities.
Check: review

### BP-ASSET-014: Decide decorative or labelled at the use site

An icon's props force a choice at each use: hidden as decoration, or given a translated label; the icon's declaration never decides.
Why: the same icon is decoration beside text and the only name of an icon-only button.
Check: review

### BP-ASSET-015: Optimise vector sources

Strip metadata, editor groups and ids from SVG sources and reduce precision before committing.
Why: every icon ships in the bundle.
Check: review

### BP-ASSET-016: Keep one icon folder

Keep icons in their theme’s asset directory and reference each used asset by its typed identifier.
Why: a theme can inventory exactly the icons it ships.
Check: review

### BP-ASSET-017: Import stock icons by name

Import stock icons by name; never import a whole set or look icons up by string; an external icon name maps through an explicit table.
Why: open-ended asset lookup can require packaging an entire set.
Check: review

### BP-ASSET-018: Render static icons from declared assets

Use a typed component over a declared vector or raster asset. Give each use an explicit decorative or named role. Keep vector path data out of screens.
Why: Reusable assets share sizing, accessibility and validation.
Check: review

### BP-ASSET-019: Sanitise remote vector markup before inlining

Inline a remote SVG only after fetching it on the trusted side, checking its content type and sanitising it; otherwise render it as an image without inlining.
Why: SVG can carry scripts.
Check: review

## Fonts and native surfaces

### BP-ASSET-020: Ship fonts with tested fallback coverage

Choose licensed faces by script, provide metric-compatible fallback where feasible and load only faces required for first paint. Test mixed-script titles and translated controls in the TV layout.
Why: A missing glyph or mismatched fallback can conceal an action.
Check: review

### BP-ASSET-021: Open media on the native player’s surface

Render a poster and focusable Play action until playback is requested. The command starts the native surface. Overlay controls must preserve output signal and audio format. Admit only explicitly requested content.
Why: Starting playback early wastes resources and can expose unrelated content.
Check: review

### BP-ASSET-022: Parse pasted media URLs into ids

Parse any accepted form of a pasted media URL into an id in one shared helper that returns nothing for unrecognised input.
Why: one bad paste drops one item instead of breaking a section.
Check: test

## Covers

- `apps/`, `packages/` (image helpers, icon components, fonts and native surfaces)

## References

- [Frontend Design](https://agenticskills.io/skills/frontend-design)
- [Impeccable](https://impeccable.style/)
- [Android TV typography](https://developer.android.com/design/ui/tv/guides/styles/typography)
