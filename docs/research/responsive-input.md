---
description: How screen geometry, viewing distance and six-button navigation affect layout, focus and the input model.
tags: [research, ui, input, accessibility]
---

# Layout and directional focus at viewing distance

Checked 2026-12-01. Android TV describes focus groups, a single focused target and navigation by four directions, centre and Back. Its layout guide uses a 960 by 540 logical design space and reserves 48 units horizontally and 27 vertically at each edge for overscan. Its typography guide recommends larger text with distinguishable letterforms. Impeccable’s native adaptation guidance changes composition by size and usage context.

## Project inferences

Treat logical width, height, density, text scale, safe insets, reading direction and viewing distance as environment inputs. Large resolution alone cannot imply TV distance. A theme can place the same contribution in a single column on a phone, bounded shelves on TV, or adjacent regions on an ultrawide display. Keep critical controls, labels and the _outside_ of the focus indicator within the TV safe area. Reflow or scroll text at larger scales. At 960 by 540 logical units, start TV body text at 16 units and review the result from across the room; this starting value is a project judgement, not a measured readability guarantee.

| Screen input      | Logical actions and ownership                                                                                                                                         |
| ----------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Remote            | Four physical directions move focus, OK activates exactly once per press, Back dismisses or returns. Repeat moves focus but never repeats a destructive confirmation. |
| Keyboard          | Arrows, Enter and Escape map onto shared actions. Optional Tab traversal follows reading order. Optional shortcuts have a six-button route.                           |
| Gamepad           | D-pad and configured confirm/cancel buttons map to the same actions. Analogue repeat, when supported, is paced in the input adapter.                                  |
| Touch and pointer | Preserve origin, location and pointer identity. Hit testing maps to the same part identity. Hover and swipe can accelerate actions already reachable by remote.       |

The model owns stable item identity and remembers the last focused item per region. Prefer the established neighbour in the same row before moving between groups. At an edge follow the documented wrap or exit policy. Recover by stable identity after a resize or reorder. For virtual content, reveal the target before attempting native focus. Back restores the prior stable target or its nearest surviving neighbour.

Distinguish physical _left/right_ from logical _previous/next_. In right-to-left layouts a physical Left moves to the neighbour on the left; advancing inline order may therefore move left. Mirror semantic navigation once in the behaviour, with reading direction supplied as input. Full RTL UI verification awaits a rendering implementation.

Test a route to every action from entry and back, using six remote inputs alone. Include an absent item, modal dismissal, cancellation, a disabled control, repeated focus movement and return to a scrolled row. Review a compact phone, TV safe area and ultrawide monitor with expanded text. See [[best-practices/accessibility.rules]], [[best-practices/forms.rules]] and [[best-practices/navigation.rules]].

## Linux renderer observation

On 2026-12-01 the original 390 × 844 kiosk capture gave the French language action 126 pixels. Its label broke inside the word “interface” across six lines. The same label at 3440 × 1440 fit in the right-hand settings region. This motivated a single-column layout at compact portrait widths with original TV geometry preserved. See [[specs/gpui-adapter.spec]].

The follow-up ran the release Linux app inside private Fakeland kiosk outputs at 390 × 844 and 3440 × 1440. From the initial Hearth library, OK selected the first title, Right focused the language setting, two OK presses changed English to Canadian French and then Brazilian Portuguese, and Back returned to the translated category menu. Captured pixels showed nine complete rows above the portrait settings. Its French label fit in two lines with no word split and the focus outline, saved status and Back action stayed inside the safe area. Ultrawide showed twelve complete rows beside the settings and the Portuguese language label fit on one line. These observations cover the three shipped locales at the default text scale on simulated Linux outputs.

## References

- [Android TV focus system](https://developer.android.com/design/ui/tv/guides/styles/focus-system)
- [Android TV typography](https://developer.android.com/design/ui/tv/guides/styles/typography)
- [Android TV layouts and overscan](https://developer.android.com/design/ui/tv/guides/styles/layouts)
- [Impeccable native adaptation](https://github.com/pbakaus/impeccable/blob/f203ac0b2912b3ae147bc1a6a2c82ddb940d2e3e/.agents/skills/impeccable/reference/adapt.native.md)
- [WCAG 2.2](https://www.w3.org/TR/WCAG22/)
