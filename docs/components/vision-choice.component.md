---
description: Review this theme's presentation of a selectable option.
tags: [components]
---

# Vision Choice

## Theme

Vision. Approved.

## Use

Use a row with a leading selection mark for a named selectable option. Use a separate action for returning to the previous screen.

## Variants and states

Standard and compact. Each can be enabled, focused or unavailable. Selection is independent of focus. The gallery crosses each reachable state with each variant and supported mode.

## Parts

Listbox root, item and item indicator. The primitive supplies focus and selection behaviour.

## Tokens

Group adjacent library options on one shared backing. Reserve the leading mark space so text stays aligned when selection changes. Use the content pair at rest and the focused pair with a two-unit outline on focus. Resolve the edge through the option knob. Keep selection visible as a leading accent mark, switching the mark to dark ink inside a focused choice. Unavailable choices keep their name and selection and suppress activation.

Vision supplies choice and heading typography, outline widths, marker size and radius, unavailable opacity and control corners. Use [[specs/token-machinery.spec#Vision roles]] for both modes.

## Input and accessibility

Directions move through available items. OK proposes selection with a reason. Back goes to the host. Announce the translated name, option role, position and selected state. Show focus independently of selection.

## Example

Render one selected option followed by a focused unselected option. Moving focus preserves the selected indicator until the host accepts OK. The gallery also shows a disabled option and a long translated name.

### API

`Variant` chooses Standard or Compact. `State` chooses Enabled, Focused or Unavailable, and `Selection` independently chooses Selected or Unselected.
`OptionPart::from_listbox` projects the translated name and primitive parts, including the zero-based position and complete logical count. The renderer announces the position starting at one.
`describe` binds the option to this theme's semantic tokens. `examples` enumerates combinations of the supplied mode, variant, state and selection tables. The native viewer and [[tooling/gallery.tool]] both cross these examples with every catalogue locale in declaration order.

The collection opens directly when available. Back restores the home entry. The host follows [[specs/theme-contract.spec]] when opening [[screens/sample-library.screen]]. It passes availability to `Route::entry` and to `Route::update` when opening or returning. An unavailable contribution leads to Home.

## Covers

- `packages/vision-components/`
