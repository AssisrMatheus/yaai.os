---
description: Review this theme's presentation of a selectable option.
tags: [components, old]
superseded_by: '[[components/vision-choice.component]]'
commit: pending
---

# Hearth Choice

## Theme

Hearth. Approved.

## Use

Use a row with a leading selection mark for a named selectable option. Use a separate action for returning to the previous screen.

## Variants and states

Standard and compact. Each can be enabled, focused or unavailable. Selection is independent of focus. The gallery crosses each reachable state with each variant and supported mode.

## Parts

Listbox root, item and item indicator. The primitive supplies focus and selection behaviour.

## Tokens

Use this theme's foreground on surface, focused edge, selected fill, and the option's semantic-backed edge knob. Its mode supplies the paired surface and foreground.

Hearth supplies choice text and heading typography, action and option edge widths, marker size and radius, and unavailable opacity through its semantic set.

## Input and accessibility

Directions move through available items. OK proposes selection with a reason. Back goes to the host. Announce the translated name, option role, position and selected state. Show focus independently of selection.

## Example

Render one selected option followed by a focused unselected option. Moving focus preserves the selected indicator until the host accepts OK. The gallery also shows a disabled option and a long translated name.

### API

`Variant` chooses Standard or Compact. `State` chooses Enabled, Focused or Unavailable, and `Selection` independently chooses Selected or Unselected.
`OptionPart::from_listbox` projects the translated name and primitive parts, including the zero-based position and complete logical count. The renderer announces the position starting at one.
`describe` binds the option to this theme's semantic tokens. [[tooling/gallery.tool]] enumerates the cross-product in all three locales.

The collection opens directly when available. Back restores the home entry. The host follows [[specs/theme-contract.spec]] when opening [[screens/sample-library.screen]]. It passes availability to `Route::entry` and to `Route::update` when opening or returning. An unavailable contribution leads to Home.

## Covers

- `packages/hearth-components/`
