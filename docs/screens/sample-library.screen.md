---
description: Browse placeholder titles and change a saved selection using a remote.
tags: [screens]
---

# Sample library

## Name

Sample library, a contributed screen. Approved by the owner.

## Description

Browse the household's sample collection. OK saves a selected title through the example service. The theme supplies the route and the presentation.

## View

    Category     Library                 Interface language
    Titles       Focused option          Selected indicator
                 Next option
    Task status                          Cancel / Retry

The alternate theme places categories on a rail, then enters titles with OK. Both hosts expose the same selection and task state.

## Data

Stable placeholder item IDs, localised names, selected ID and the last confirmed selection. The fixture has 10,000 logical items. Materialise only the visible range plus at most one overscan item at each edge. Repeated directional updates over this model and its presentation projection allocate no heap memory.

## States

Ready shows the collection. Empty offers Back. Pending shows the optimistic selection and a cancellable visible task. Failure restores the confirmed selection and offers Retry. Cancellation restores the confirmed selection. A late result cannot change a newer selection.

## Lifecycle

Opening restores focus by ID if the item exists, otherwise starts on the first available item. Hiding retains the pending result address. Closing cancels owned work and invalidates its address.

## Props

Receives the category, locale, reading direction, stable collection and prior focus. Returns a selection intent, locale intent or Back request.

## Events

A direction proposes a focus move. OK on an item proposes selection. Language change arrives as an environment message. A result carries its request identity and outcome.

## Hooks and callbacks

The host starts visible work from a command. Completion is delivered to this screen instance even when another screen is in front.

## Behaviours

Move focus with roving focus. Reveal the destination when it crosses the viewport edge. Select through the listbox; moving focus alone never saves. OK on the language setting cycles through English (en), Canadian French (fr-CA) and Brazilian Portuguese (pt-BR). OK on Cancel requests cancellation of the visible task. The terminal result reconciles the selection. An item cannot start another save while the current one is settling. OK on Retry repeats the last failed action.

## Navigation

The theme opens the contribution from its registered category. Back returns to the prior theme location with focus restored. The example opens no subview. Right from any item reaches the language setting. Down from the setting reaches Cancel or Retry when available. Left returns to the collection. Back returns to the theme. After an action disappears, focus returns to the language setting.

## Input and accessibility

| Modality          | Move, activate, return                              |
| ----------------- | --------------------------------------------------- |
| Remote            | Four directions, OK, Back                           |
| Keyboard          | Arrows, Enter, Escape                               |
| Gamepad           | D-pad, primary, secondary                           |
| Touch and pointer | Target an option, tap or click, visible Back action |

Use up/down for the vertical collection and left/right for adjacent controls. The rail uses left/right within the rail and enters the collection with OK. Stop at edges. Announce the localised title, position and selection. Announce task completion once. The host consumes the selection and language changes through [[specs/theme-contract.spec]]. Focus and selection remain distinguishable across the room.

## Covers

- `packages/sample-library/`
- `packages/library-control/`
