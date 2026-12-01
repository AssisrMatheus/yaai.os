---
description: The pure message loop and the request token that TEA models and the command runner share.
tags: [specs, tea]
---

# TEA runtime

The smallest shared TEA core: a loop that folds messages into a model through pure logic and returns effect
descriptors, and an ordered token that identifies a request. See [[architecture/tea]] and [[best-practices/tea.rules]].

## Rules

- `Logic::update` takes the model by exclusive reference and a message, and returns the effect descriptors in start order. It performs no I/O, reads no clock and draws no randomness.
- `Loop::dispatch` applies exactly one message and returns its effects to the caller; the loop runs no effect itself.
- `Token::first` starts a run and `Token::following` returns a token that compares greater than its input.
- The crate has no normal dependencies.

## Covers

- `packages/tea/`
