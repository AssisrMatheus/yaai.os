---
description: How TEA packages keep update pure, route typed messages and make command execution replayable.
tags: [best-practices, tea, ui]
---

# The Elm Architecture

These rules apply to the shell, themes, contributed screens, components and any native shell UI. See [[invariants/ui.invariants]] and [[best-practices/ui-state.rules]].

### BP-TEA-001: Restrict the pure package and its dependency closure

Place the UI model, update and logical view in pure crates. Restrict normal dependencies, features and callable APIs so those crates cannot reach renderer state, service implementations, operating-system resources, network or filesystem I/O, clocks, randomness or mutable process globals. Exercise the check with a forbidden dependency and a forbidden standard-library call.
Why: Cargo edges alone cannot prevent time or I/O through the standard library.
Check: lint

### BP-TEA-002: Keep every model replayable

Store plain data and stable identities. Supply time and derived environment facts as inputs. A headless trace feeds a starting model and ordered messages into update and asserts the resulting model and effect descriptors.
Why: a changed focus, started task or requested navigation can be reproduced without a live window.
Check: test

### BP-TEA-003: Give each message one family and owner

Environment messages describe external changes. Intents use present-tense verbs. Results use past participles and carry an operation identity and typed outcome with its value or failure. A message reaching a component contains only the context it needs.
Why: family and owner determine routing even when several screens request the same operation.
Check: review

### BP-TEA-004: Route messages through one ingress

The shell broadcasts environment changes to live interested owners, sends input to the active subview or focused screen, and directs result messages to their initiating owner even while hidden. Ignore disposed owners and stale request generations.
Why: changing screens during an operation must not lose its result or deliver it to the next occupant.
Check: test

### BP-TEA-005: Run each command through the task wrapper

Emit a descriptor from update. The runner starts work off the UI thread, registers its owner and cancellation scope, and delivers one terminal result for success, failure, cancellation or recoverable task panic. Handle completion racing cancellation once. Tasks never borrow or mutate the model.
Why: every accepted operation has a visible lifetime and exactly one opportunity to reconcile optimistic state.
Check: test

### BP-TEA-006: Pace operations at issue and execution

Describe debounce, throttle, rate-limit, queue or batch policy where a command is issued. Test with injected time. Define a key, bound queued work and specify how completion and cancellation settle every affected original intent.
Why: timers in views disappear on navigation and cannot coordinate requests for one resource.
Check: test

### BP-TEA-007: Bind platform input as messages

A GPUI listener or native callback translates its event into a typed message. Keep a single update authority for each owned model. Notify only changed rendered projections and keep task handles outside the model.
Why: mutating a renderer entity directly would create a second path around replay.
Check: review

### BP-TEA-008: Record measured deviations

Record a departure from textbook TEA with the operation, comparison, hardware and governing invariant. A proposed optimisation without a measurement remains a proposal. Purity and visible effects remain mandatory.
Why: the project can revisit a performance trade-off when the renderer or hardware changes.
Check: review

## Covers

- `apps/`, `packages/` (TEA models, runtime adapters and command routing)

## References

- [Elm architecture](https://guide.elm-lang.org/architecture/)
- [Schooler architecture](https://github.com/AssisrMatheus/schooler/tree/f1b273a98dddbaf24e8d72d8f280b2b310234efd/docs/architecture/matheus)
- [Schooler task wrapper](https://github.com/AssisrMatheus/schooler/tree/f1b273a98dddbaf24e8d72d8f280b2b310234efd/packages/teakit/task)
- [TanStack Pacer](https://github.com/TanStack/pacer)
