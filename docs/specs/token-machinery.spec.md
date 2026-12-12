---
description: The shared tier machinery and the theme-owned token sets that reproduce one design system per theme.
tags: [specs, ui, design]
---

# Token machinery

`token-kit` holds the tier machinery every theme shares. The bundled theme crate (`theme-vision`) owns a
complete three-tier token set built with it ([[architecture/design-system]], INV-UI-003). The compiler rejects
misuse; tests check contrast and modes.

## Rules

### Theme ownership

- `token-kit` declares no token name and no value. A theme crate declares every name and value of its set
  (BP-TOKEN-001).
- A theme is a zero-sized type implementing `Theme`. Its `Key` type has a private constructor, so only the theme's
  own crate can call `Primitive::new` for it. Code outside the theme that forges a key fails to compile.
- A theme crate uses `token-kit` for its visual system and the core manifest types for bundled registration. No theme, plugin or other package depends on a theme crate except a
  composition root or that theme's own component package.

### Kinds

- Each token kind specifies its unit. Colour carries opaque sRGB, length carries logical pixels, relative length scales with the window rem, opacity carries a fraction, and typography pairs a rem size with a font weight. A kind
  is a type parameter, so a token of one kind never stands for a token of another.
- A new kind is a new type implementing `Kind`, with its raw value type.

### Tiers

- `Primitive<T, K>` is the only tier that stores a raw value (BP-TOKEN-002).
- `Semantic<T, K>::alias` accepts only a `Primitive` of the same theme `T` and kind `K`. Passing a semantic token,
  a primitive of another kind or a primitive of another theme fails to compile.
- A semantic token never exposes its primitive; `resolve` returns the raw value for the renderer adapter, so a
  caller cannot depend on the palette (BP-TOKEN-003).
- A theme crate keeps its primitives in a private module. Importing it from another crate fails to compile.

### Pairs and modes

- `Pair<T>` holds a surface and the foreground drawn on it. `Pair::new` takes both; neither half can be set alone.
- A theme's semantic set stores each surface purpose as a `Pair`. A mode replaces whole pairs; replacing a surface
  without its foreground fails to compile (BP-TOKEN-012).
- Each theme lists its modes in a `Mode` enum with `Mode::ALL`. `semantics(mode)` returns the immutable set for
  that mode; a component reads the set and never inspects the mode (BP-TOKEN-005, BP-TOKEN-013).
- Every mode of a theme resolves only to primitives the theme declares. A test fails when a mode introduces a raw
  value of its own.

### Component knobs

- `Knob<T, K, C>` is the component tier: one retunable part of component `C`, backed by a semantic token of theme
  `T` and kind `K` (BP-TOKEN-009).
- `Knob::new` and `Knob::retune` accept only a `Semantic` of the same theme and kind. A primitive, another kind or
  another theme's purpose fails to compile, and a knob of one component is not a knob of another.
- Each `ComponentId` a theme declares names one documented component (`docs/components/<theme>-<name>.component.md`).

### Contrast

- `contrast::ratio` computes the WCAG 2.2 contrast of two colours, independent of their order, without the standard
  library.
- Thresholds are named: `TEXT` is 4.5, `LARGE_TEXT` and `NON_TEXT` are 3.
- For every mode, a theme test checks each pair's foreground on its surface against `TEXT`, each state fill against
  the surface beside it against `NON_TEXT`, and each focus edge against every colour it can border against
  `NON_TEXT` (BP-TOKEN-011).

### Theme sets

- A theme crate has a private `primitives` module, a public `semantics` module (`Mode`, the semantic set and
  `semantics`) and a public `knobs` module (its `ComponentId` types and default knobs). The component gallery,
  not the theme crate, renders component variants and states.
- The theme's contrast test reads every pair and every knob in each documented state from `semantics` and `knobs`
  for every mode.
- Semantic accessors are named kind, role, variant and state in that order (`colour_edge_focused`,
  `radius_option`); primitive names carry the scale (`UMBER_900`, `RADIUS_12`) (BP-TOKEN-010).
- Values are proposed for owner review together with the components that use them.

### Vision roles

Linux, macOS and Android composition roots share the renderer-free `theme_vision::semantics` API.
Call `semantics(Mode::Glass)` or `semantics(Mode::Opaque)`. Resolve a pair's `surface()` and
`foreground()` together. Colours resolve to eight-bit sRGB channels and lengths to logical pixels.
The upper edge uses `colour_panel_top()` and the lower edge uses the content pair. Only the panel backing takes `opacity_panel()`. Keep text, artwork and focus opaque.

| Purpose                            | Semantic accessor                                       | Value               |
| ---------------------------------- | ------------------------------------------------------- | ------------------- |
| Canvas and primary                 | `colour_canvas()`                                       | #090D14 and #FAF8F2 |
| Surface and primary                | `colour_content()`                                      | #19232E and #FAF8F2 |
| Focus and ink                      | `colour_focused()`                                      | #FAF8F2 and #090D14 |
| Secondary text                     | `colour_secondary()`                                    | #C2CED7             |
| Accent                             | `colour_accent()`                                       | #8BE4CF             |
| Control, artwork and panel corners | `radius_option()`, `radius_artwork()`, `radius_panel()` | 12, 8 and 24        |

### Compile-fail examples

- Each rejection above is a `compile_fail` doctest beside a compiling twin that differs in one place, so the
  failing example fails for the stated reason and not a typo.
- `token-kit` covers token access through a forged key, wrong tier, wrong kind, incomplete pairs, component knobs
  and wrong theme with two local themes. Each theme crate covers its private primitives, its unforgeable key and
  its own pairs and knobs.
- `cargo test -p <crate>` runs the doctests.

## Covers

- `packages/token-kit/`
- `packages/theme-vision/`
