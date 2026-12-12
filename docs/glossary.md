---
description: The domain language of yaai.os; names in code and docs use these terms.
tags: [glossary]
---

# Glossary

Names in code and docs use these terms (INV-DOCS-009). Add a term when a change introduces one; settle a conflicting
or fuzzy term here before using it.

## Product

**Now Playing**: The music view for the current recording, its artwork, credits and transport.

**Home OS**: The software a household runs on the screen of its media center as its starting point. yaai.os is a home
OS.
_Avoid_: launcher, dashboard

**Media center**: The device, usually a TV or a computer attached to one, where a household watches, listens and plays.

**Screen**: One full view of an app, the equivalent of a page on a website or a stack on a mobile app. Every screen
has its own doc under `docs/screens/`.
_Avoid_: page, route

**Subview**: A view that opens on top of or inside a screen, such as a drawer, a dialog, a drawer sheet or a stacked
view. A subview has its own doc, like a screen.
_Avoid_: modal, popup

## Documentation

**Encyclopedia**: The `docs/` folder as a whole: the source of truth for rules, specs, invariants, decisions and
screens, which code reproduces.

**Scope**: A folder under `docs/` that owns one area and has its own index.

**Index**: The `SKILL.md` of a scope, which routes a task to one page. `docs/SKILL.md` is the root index.
_Avoid_: table of contents, README

**Doc kind**: The type of a doc, named by its file ending (`.screen.md`, `.adr.md`, `.invariants.md`, ...), which
fixes the structure the doc must have. A page with no kind ending is a plain page.
_Avoid_: doc type, template type

**Invariant**: A rule that always holds, identified as `INV-<DOMAIN>-NNN`.

**ADR**: An architecture decision record: one decision that is hard to reverse, surprising without context or a real
trade-off, identified as `ADR NNNN`.
_Avoid_: decision log

**Spec**: A doc page that states, as checkable rules, what a piece of code must do.

**`.old`**: The folder of a scope that keeps superseded doc text, each entry pointing at its replacement and the commit
that replaced it.
_Avoid_: archive, deprecated

**Citation**: A reference from code or a test to the doc, invariant or ADR that governs it, written in the comment
above the item.

**Covers**: The section of a doc that lists the code paths it governs; the reverse of a citation.

**Best-practice rule**: One checkable coding rule in `docs/best-practices/`, identified as `BP-<AREA>-NNN`, with a
reason and the way it is checked (lint, test or review).
_Avoid_: guideline, convention

## Repository

**Workspace**: One unit of the monorepo with its own manifest, of one kind: app, package or tool.

**App**: A workspace under `apps/` that runs as a product a user starts. An app never imports another app.

**Package**: A workspace under `packages/` that apps and other packages import.

**Tool**: A workspace under `tooling/` that runs as a CLI for development and is never shipped.
_Avoid_: script, utility

**Entry point**: An executable POSIX `sh` file under `bin/` that invokes a tool or runs a small standalone command.

**Vendor**: External source code copied into `vendor/` to read, never edited and never committed.

**Data store**: Anything that keeps the product's data across runs, such as a database or an embedded store. The device store uses SQLite. Its schema belongs in a data-model spec.
_Avoid_: DB, persistence layer

## Agents

**Agent runtime**: A program that runs a coding agent in this repository (Claude Code, Codex, Antigravity, ...). Each
reads `.agents/` through its own folder of links.
_Avoid_: harness, client

**Skill**: A `SKILL.md` with a `name` and a `description` saying when to use it. A runtime skill in `.agents/skills/`
holds a procedure; a docs index is also a skill file but only routes.

**Hook**: A command an agent runtime or git runs on an event (before a tool call, at commit), which can block the
action by exiting 2.

**Self-review**: The adversarial review an agent runs on its own diff against the best-practice rules before
reporting a code change done. Its findings block until each is fixed or justified.

**Code mode**: Running many tool calls as one script instead of one call per turn. psychoscript is the code mode of
this repository.

## Product architecture

**Plugin**: An installable unit that declares capabilities and registers contributions with the core.
_Avoid_: module, package, extension

**Contribution**: One named capability a plugin makes available to the registry.
_Avoid_: widget

**Registry**: The core's inventory of validated contributions, indexed by identity and kind.
_Avoid_: global service locator

**Theme**: A program that owns navigation, tokens and components for one presentation of the entire app.
_Avoid_: skin

**Mode**: A named set of semantic overrides inside one theme.
_Avoid_: theme

**Source**: A plugin capability that supplies the requested media and negotiates a playback plan.
_Avoid_: provider feed

**Behaviour**: One renderer-free interaction that proposes changes with reasons.
_Avoid_: handler

**Control primitive**: A renderer-free control combining behaviours, state, parts and accessibility semantics.
_Avoid_: unstyled component

**Part**: A named surface of a control primitive exposed to a renderer adapter.
_Avoid_: DOM node

**Component**: One theme's typed presentation of a primitive, with documented variants and localised labels.
_Avoid_: widget, service

**Token**: A typed appearance decision belonging to one theme.
_Avoid_: style constant

**Primitive token**: A raw value in one theme's private palette or scale.
_Avoid_: control primitive

**Semantic token**: A purpose in one theme resolved to a primitive token.
_Avoid_: palette value

**Component token**: A knob for one component whose value is a semantic token.
_Avoid_: raw override

**Service**: Business logic that receives its external dependencies from the composition root.
_Avoid_: manager

**Adapter**: An implementation of a seam. A platform adapter wraps an external API, a repository implements a data seam, and a renderer adapter projects primitive parts.
_Avoid_: helper

**Repository**: The data-access seam that owns queries and transactions.
_Avoid_: service

**Command**: Plain data describing work issued by update and interpreted by the command runner.
_Avoid_: callback

**Locale**: Language and regional conventions for the interface.
_Avoid_: content language

**Message catalogue**: A namespace of typed ICU messages and translations shipped by one owner.
_Avoid_: string table

**Model**: Plain data describing UI state.
_Avoid_: entity

**Message**: A typed input to update.
_Avoid_: event callback

**Update**: The pure transition from model and message to next state and commands.
_Avoid_: handler

**View function**: A pure projection from model to the presentation a renderer consumes.
_Avoid_: GPUI view

**Screen diagram**: The implementation-neutral arrangement in a screen document’s View section.
_Avoid_: view function

**GPUI view**: A renderer-owned entity that implements Render and can be cached as one region.
_Avoid_: model

**Subscription**: A runtime-owned source of outside messages.
_Avoid_: listener in state

**Popup behaviour**: The interaction for opening and dismissing an anchored surface. The user-facing surface is a subview.
_Avoid_: popup screen

**Shell model**: The TEA owner that receives environment input and routes messages to themes and screen instances.
_Avoid_: native shell

**Platform shell**: The OS-specific entry point that starts Rust and hosts platform surfaces.
_Avoid_: shell model

**Task**: A visible instance of a command with an owner, request identity and terminal outcome.
_Avoid_: detached job

**Intent**: A present-tense message asking the owner of state to perform an action.
_Avoid_: direct mutation

**Result message**: A past-participle message carrying a command's identity and terminal outcome.
_Avoid_: callback state

**Profile**: One household member's separate settings, connections, history and personal data on a device.

**Queue**: A profile's ordered list of media entries and its current selection. The same item can appear more than once.
