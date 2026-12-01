---
description: How TEA models own state, identify work and keep asynchronous results replayable.
tags: [best-practices, ui, state]
---

# UI state, effects and async data

The model is the only UI state. See [[best-practices/ui.rules]] for components and
[[best-practices/cache-invalidation.rules]] for service cache invalidation.

## Where state lives

### BP-STATE-001: Give state to the model with its lifetime

The shell holds environment state, the theme holds navigation, the hosted screen holds its own task and interaction state, and components receive narrow projections. Keep reusable fetched data in a service-owned cache. Route its changes through messages.
Why: One authoritative owner for each fact makes updates replayable.
Check: review

### BP-STATE-002: Represent restorable navigation as data

Keep category, sort, filter, selected tab and scroll anchor in a typed route or screen model. Only explicitly restorable fields enter history. Decode supplied external links into checked route intents.
Why: Back and re-entry can reconstruct the same logical location.
Check: review

### BP-STATE-003: Keep transient interactions local

Store a draft, open subview or pressed state with its owner. An optional pointer hover never becomes a required route to an action.
Why: Navigation history should contain the locations a person visited.
Check: review

### BP-STATE-004: Justify each shared store

Document the cache owner, keys, invalidation and subscribers before introducing a shared store. A store informs the UI through results or subscriptions.
Why: A second mutable UI state store bypasses message replay.
Check: review

### BP-STATE-005: Scope model projections to rendering boundaries

Give independently changing regions their own cached views. Route each notification to the regions whose rendered inputs changed.
Why: Refreshing one region must not rebuild a neighbouring collection.
Check: test

### BP-STATE-006: Pass the inputs a projection reads

Pass locale, mode, session projection and other required inputs through explicit typed arguments to the view. Keep global renderer access in the adapter.
Why: Hidden reads make replay and preview depend on ambient state.
Check: review

### BP-STATE-007: Keep household and session state out of module scope

Construct each model, cache and command owner at the composition root or its lifecycle owner. Module constants may describe fixed configuration.
Why: A shared process may host more than one session.
Check: review

## Derivations and effects

### BP-STATE-008: Derive presentation from state

Compute a presentation value from its authoritative inputs. Avoid emitting commands solely to mirror one model field into another.
Why: Copying through an effect creates a stale intermediate frame.
Check: review

### BP-STATE-009: Key expensive derived values by their inputs

Cache an expensive projection only with an identified owner, an invalidation key and a measurement. Localised text depends on catalogue identity, effective locale and arguments.
Why: A cache that misses an input can outlive the information it describes.
Check: review

### BP-STATE-010: Keep rendering and derivation pure

Pure UI packages receive all inputs as plain data. Keep GPUI, clocks, random sources, I/O and service implementations outside the pure dependency closure. Bind the same restrictions as BP-TEA-001.
Why: A given model must produce the same presentation every time.
Check: lint

### BP-STATE-011: Describe external work as a command

Update emits typed data describing the operation, its owner and result. Only the command runner starts service work; views and bindings only return presentation or send messages.
Why: One effect boundary makes work visible before it runs.
Check: test

### BP-STATE-012: Process messages in order

Run one update to completion against the model it exclusively owns before processing the next message. Dispatch results as new messages. Do not invoke another update reentrantly.
Why: The same ordered trace can be replayed without timing-sensitive reads.
Check: test

### BP-STATE-013: Dispose runtime resources with their owner

Release subscriptions, timers, tasks and animation resources on owner disposal. Cancel owned work and settle pending model state. A result received after disposal cannot resurrect the owner.
Why: A hidden owner is still live; a removed owner cannot accept new work.
Check: test

### BP-STATE-014: Describe subscriptions at the owning level

Declare which outside events a live owner subscribes to. The runtime connects them to the single ingress and releases their handles on teardown.
Why: A handle created inside an input callback can outlive its model.
Check: review

### BP-STATE-015: Subscribe to only the facts a region presents

Identify the resource and projection for each subscription. Avoid issuing a repaint when its result leaves visible inputs unchanged.
Why: Background updates must not redraw unrelated regions.
Check: test

### BP-STATE-016: Keep imperative resources in adapters

Create a player or native surface when its owning command acquires it. Store handles outside the UI model and route lifecycle and readiness events back as messages.
Why: A serialisable model cannot own a native resource.
Check: review

### BP-STATE-017: Report controlled changes to the owner

The behaviour proposes a value and reason; update can accept, refuse or replace it. Default values initialise the owning model once. Use the accepted value for rendering and accessibility.
Why: Remote, keyboard and assistive inputs must share the same decision point.
Check: test

### BP-STATE-018: Keep frame time out of domain state

Supply presentation time to a small animated view. Store transition endpoints and user-visible state in the model. Keep frame handles and scratch space in the adapter.
Why: A decorative animation must not invalidate the collection it sits in.
Check: review

## Async data

### BP-STATE-019: Fetch at the narrowest common owner

A command requests the service data shared by a screen’s regions. Coalesce duplicate reads in the service and route results to the owner.
Why: Adjacent regions can share one fetch without acquiring each other’s state.
Check: review

### BP-STATE-020: Prepare data off the UI thread

Run source reads, decoding and expensive preparation in service work launched by a command. Return the prepared result as a message.
Why: Finishing synchronous preparation in render delays the next remote press.
Check: review

### BP-STATE-021: Confine platform dependencies to the adapter

A hosted screen and its components use model projections and typed intents. Only the renderer adapter creates native elements and binds input.
Why: The same screen can run in a headless test.
Check: review

### BP-STATE-022: Observe the environment through one ingress

The runtime converts resize, locale, connectivity and player notifications into typed environment or result messages. Update never queries the platform on receipt.
Why: Replay can supply the same inputs without a window.
Check: review

### BP-STATE-023: Render a coherent first frame

Initialise a real loading model while stored settings load. Present the first content frame from one resolved layout, locale, mode and focus target.
Why: A late setting must not reveal one frame of another theme or language.
Check: test

### BP-STATE-024: Model every independently recoverable async state

Represent loading, ready, empty, refreshing, partial, failed and cancelled outcomes where supported. Give each failure a visible local recovery using the six-button remote.
Why: Unmodelled failures leave users stranded.
Check: test

### BP-STATE-025: Preserve visible content during refresh

Keep the previous data, stable focus and scroll anchor while a refresh is pending. Apply a newer result only to its owning request.
Why: A refresh should not throw the user back to the start of a row.
Check: test

### BP-STATE-026: Distinguish immediate feedback from delayed progress

Acknowledge each intent in its update and expose running work as a cancellable task. A longer progress treatment may follow a short runner-managed hold. Never delay the initial acknowledgement.
Why: Brief work can finish without a spinner while still confirming that OK was received.
Check: test

### BP-STATE-027: Reconcile optimistic changes by identity

Apply an optimistic intent in update and retain enough previous state to undo that operation. A matching result confirms, rejects or cancels it. An older failure must preserve any later accepted intent for the same item.
Why: delayed failures can otherwise erase newer user input.
Check: test

## Covers

- `apps/`, `packages/` (UI state, effects and data loading)

## References

- [Async UI and agent diagnostics](https://www.solidjs.com/blog/solid-2-0-the-long-hold/)

- [Elm architecture](https://guide.elm-lang.org/architecture/)
- [Schooler message routing](https://github.com/AssisrMatheus/schooler/tree/f1b273a98dddbaf24e8d72d8f280b2b310234efd/docs/architecture/matheus)
