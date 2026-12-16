---
description: Compose a slowly moving image from light, curves and a custom palette in a development window.
tags: [screens, development]
---

# Dusk

## Name

Dusk, a standalone development screen.

## Description

Experiment with space and landscape compositions. Compare effects by switching them off and back on without losing their settings.

## View

```text
+----------------------+-------------------+
|                      | Dusk   Regenerate |
|                      | Palette   −     + |
|     Live preview     | Selected colour   |
|                      | Control group     |
|                      | Effect sliders    |
+----------------------+-------------------+
```

## Data

A local seed, an ordered palette with at least one colour, and effect strengths. No network or viewer data.

## States

The preview starts blank while the first frame renders. Keep the last frame during edits. Show a failure if rendering fails.

## Lifecycle

Start from defaults. A seed fixes the composition, grain, dust and stars. Time drives camera travel, zoom, vortex rotation, bend, flow and light around their base values at display cadence. On resize or display-scale changes, redraw at the physical size of the preview, keeping the seed, phase and object proportions. Preserve pure black in deep shadows. Pausing freezes the current phase and renders only on edits. Closing discards edits.

## Props

No external inputs or return value.

## Events

Control edits request a frame. Focus, selection and group changes only update the inspector.

## Hooks and callbacks

Replace the preview when the current frame arrives. Release superseded images.
On Mac keep full-colour frames on the GPU through presentation. The frame counter reports preview throughput, which can fall when the window loses focus.

## Behaviours

Start on Nebula. Choose Flow, Orbit, Dunes, Facets or Nebula to start a composition with matching strengths. Keep the current palette.
Nebula adds glowing gas and dark dust lanes behind the landscape and sphere. Adjust Nebula for brightness, Cloud scale for size and Filaments for fine structure. The other presets start with Nebula off. Enable it to layer clouds over their sky. Current controls cloud drift. Regenerate changes the cloud pattern.
Left and Right on Regenerate revisit seeds. Changing seed resets the phase. Camera sets the range of camera motion. Open on Speed with independent Position, Zoom and Rotation speeds. Each can freeze at its current point while the others continue. The background travels less than the foreground. Master speed scales all motion. The Speed group sets separate rates for winding, revolution, pan, zoom, roll, bending, flow and lighting. Zero or bypass freezes that channel. Changing a rate preserves its phase. Black point sets the shadow cutoff. Regenerate changes composition and preserves all controls. Select a colour and adjust its red, green and blue channels. Add a colour or remove the selected one until one remains. Switch groups to edit geometry, light and finishing effects. Toggle a row or drag its track to set strength.

## Navigation

Launch directly from development tools. No parent, child or link from the app.

## Input and accessibility

Focus starts on Regenerate. Up and Down cycle rows, Left and Right adjust values or cycle choices, OK activates and Back closes. Pointer users click controls and drag sliders. Show focus, numeric values and the selected colour index.

## Covers

- `apps/native/examples/dusk/metal.rs`
- `apps/native/examples/dusk/main.rs`
- `apps/native/examples/dusk/model.rs`
- `apps/native/examples/dusk/gpu.rs`
- `apps/native/examples/dusk/dusk.wgsl`
