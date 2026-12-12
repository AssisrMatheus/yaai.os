---
description: Inspect the approved theme components in every supported mode, interaction state and locale.
tags: [tooling, ui, old]
superseded_by: '[[tooling/gallery.tool]]'
commit: pending
---

# Component gallery

## Synopsis

`bin/gallery check` checks the component document registry. `bin/gallery open hearth` or `bin/gallery open orbit` opens the Linux renderer's gallery.

## Commands

`check` compares the registered gallery components with the component documents, excluding the template. The canonical matrix crosses two variants, three exclusive interaction states and both selection values for every supported mode and locale. Hearth uses Evening and Daylight. Orbit uses Night and Dawn. The 144 cases include selected unavailable options, because a saved choice may become unavailable. The viewer uses the same option descriptors as the product.

`open` starts the selected theme in gallery mode. See [[components/.old/hearth-choice.component.2026-12-12.old]] and [[components/.old/orbit-station.component.2026-12-12.old]] for the parts and actions.

## Options

The gallery covers English, Canadian French and Brazilian Portuguese. The theme argument to `open` selects the initial collection.

## Exit codes

0 on success, 2 for an unknown command, theme or missing gallery entry, and 1 for a build, filesystem or launch failure.

## Output

A successful check reports the number of components and cases. Diagnostics identify the document or invalid argument to correct.

## Covers

- `tooling/gallery/`
- `bin/gallery`
