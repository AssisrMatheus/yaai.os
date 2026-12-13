---
description: What yaai.os is, who it is for, and what is still undecided.
tags: [product, vision, old]
superseded_by: '[[product/vision]]'
commit: 5908a13
---

# Vision

yaai.os ("yet another ai os") is a home OS: the homepage of your media center. You turn on the TV and land on your
own things, not on someone else's catalogue.

## What it is

- The first screen of the media center and the place you return to.
- It shows what the household chose to put there: its media, its apps, its shortcuts.
- It carries no ads and no unrelated suggested content, anywhere in the product (INV-PRODUCT-001). Content appears
  because a person in the household asked for it, not because a provider wants it seen.

## Who it is for

A household that watches, listens and plays on one shared screen, driven from a remote, a keyboard, a gamepad or a
touch screen.

## Not decided yet

The role of AI remains open.

## How the home OS works

The household starts its apps and plays media from selected sources. Plugins register capabilities in a small core. A code-defined theme chooses navigation and how to present them. The whole UI uses TEA. Linux and Android TV are the first platform investigations. macOS, iOS, Apple TV and native Windows are product targets. See [[architecture/layers]] and [[invariants/ui.invariants]].
