---
description: Review this theme's presentation of a selectable option.
tags: [components]
---

# Hearth Choice

## Theme

Hearth. Proposed for owner review.

## Use

Use a row with a leading selection mark for a named selectable option. Use a separate action for returning to the previous screen.

## Variants and states

Standard and compact. Each can be enabled, focused or unavailable. Selection is independent of focus. The gallery crosses each reachable state with each variant and supported mode.

## Parts

Listbox root, item and item indicator. The primitive supplies focus and selection behaviour.

## Tokens

Use this theme's foreground on surface, focused edge, selected fill, and the option's semantic-backed edge knob. Its mode supplies the paired surface and foreground.

## Input and accessibility

Directions move through available items. OK proposes selection with a reason. Back goes to the host. Announce the translated name, option role, position and selected state. Show focus independently of selection.

## Example

Render one selected option followed by a focused unselected option. Moving focus preserves the selected indicator until the host accepts OK. The gallery also shows a disabled option and a long translated name.
