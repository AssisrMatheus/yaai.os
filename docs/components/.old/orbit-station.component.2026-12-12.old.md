---
description: Review this theme's presentation of a selectable option.
tags: [components, old]
superseded_by: '[[components/vision-choice.component]]'
commit: 3156706
---

# Orbit Station

## Theme

Orbit. Approved.

## Use

Use a station on the horizontal navigation rail for a named selectable option. Use a separate action for returning to the previous screen.

## Variants and states

Station and destination. Each can be enabled, focused or unavailable. Selection is independent of focus. The gallery crosses each reachable state with each variant and supported mode.

## Parts

Listbox root, item and item indicator. The primitive supplies focus and selection behaviour.

## Tokens

Use this theme's signal on field, orbit halo and a semantic-backed station halo knob. Its mode supplies the paired surface and foreground.

Orbit supplies rail and title typography, station and halo widths, signal marker size and radius, and unavailable opacity through its semantic set.

## Input and accessibility

Directions move through available items. OK proposes selection with a reason. Back goes to the host. Announce the translated name, option role, position and selected state. Show focus independently of selection.

## Example

Render one selected option followed by a focused unselected option. Moving focus preserves the selected indicator until the host accepts OK. The gallery also shows a disabled option and a long translated name.

### API

`Variant` chooses Station or Destination. `State` chooses Enabled, Focused or Unavailable, and `Selection` independently chooses Selected or Unselected.
`OptionPart::from_listbox` projects the translated name and primitive parts, including the zero-based position and complete logical count. The renderer announces the position starting at one.
`describe` binds the option to this theme's semantic tokens. [[tooling/gallery.tool]] enumerates the cross-product in all three locales.

The rail opens first. OK on an available category enters the collection. Back restores focus to the category. The host follows [[specs/theme-contract.spec]] when opening [[screens/sample-library.screen]]. It passes availability to `Route::entry` and to `Route::update` when opening or returning. An unavailable contribution leads to Rail.

## Covers

- `packages/orbit-components/`
