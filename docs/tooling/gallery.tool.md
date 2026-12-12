---
description: Inspect the approved theme components in every supported mode, interaction state and locale.
tags: [tooling, ui]
---

# Component gallery

## Synopsis

`bin/gallery check` checks the component document registry. `bin/gallery open vision` opens the native GPUI gallery on Linux and macOS.

## Commands

`check` compares the registered gallery components with the component documents, excluding the template. The canonical matrix crosses two variants, three exclusive interaction states and both selection values for every supported mode and locale. Vision uses Glass and Opaque. The 72 cases include selected unavailable options, because a saved choice may become unavailable. The viewer and the checker use the same iterator from Vision, with locale varying fastest. The viewer uses the same option descriptors as the product.

`open` starts the selected theme in gallery mode. See [[components/vision-choice.component]] for the parts and actions.

## Options

The gallery covers English, Canadian French and Brazilian Portuguese. Use directions to inspect cases, OK to compare modes and Back to return to the sample app.

## Exit codes

0 on success, 2 for an unknown command, theme or missing gallery entry, and 1 for a build, filesystem or launch failure.

## Output

A successful check reports the number of components and cases. Diagnostics identify the document or invalid argument to correct.

## Covers

- `tooling/gallery/`
- `bin/gallery`
