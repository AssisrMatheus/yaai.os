---
description: Bind the sample library and theme projections to a Linux GPUI window.
tags: [specs, ui, linux]
superseded_by: '[[specs/gpui-adapter.spec]]'
commit: f7d2091
---

# GPUI adapter

The Linux shell composes the fixture service and opens [[screens/sample-library.screen]] using the paired renderer and platform in [[research/gpui]].

## Rules

- Resolve theme-owned typography, outline widths, selection marker and disabled appearance when the active theme or mode changes. The renderer translates the resolved values to GPUI units. Keep rem-based type responsive to the viewing-distance class.

- Launch the YouTube proof of concept with `cargo run -p yaai-linux -- --youtube`. This standalone launch mode reads Google TV OAuth client configuration from the environment and opens the selected video with the system YouTube URL handler.

- Open Hearth with the first item focused by default. Orbit opens at its category rail. Route keyboard arrows, Enter and Escape through the same message dispatcher as control activation.
- Use the active theme's component projection and the catalogue for visible text. Changing locale or mode refreshes visible content.
- Retain separate cached collection and focus entities. A focus move within the viewport updates its decoration. Materialise the visible subset of the 10,000-title fixture.
- Scale the base type, controls and viewport together on TV-sized displays. At 720p, 1080p and 2160p, the default layout shows 12 titles. At 800 × 480 it shows seven.
- On a narrow portrait window, give the collection and settings the full safe width, place settings below the list, and reserve space for a wrapped language label, status and task actions. Retain the language action’s six-button route after reflow.
- Submit selection commands to the command runner and return each terminal result to its issuing screen.
- With `YAAI_BENCH_TRACE=1`, report cumulative render counts and the current visible row, logical item and live element counts to standard error outside render.

## Covers

- `apps/linux/`
- `packages/ui-gpui/`
