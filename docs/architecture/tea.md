---
description: Map the ordered message stream to independently rendered GPUI regions.
tags: [architecture]
---

# The Elm Architecture over GPUI

The shell owns the environment and the address of each hosted instance. A theme owns its navigation model. A screen knows its own logical actions and emits intents to its host. A component knows its primitive and its theme's semantic tokens. A native surface uses the same message loop.

| Elm    | yaai.os                                       | GPUI mechanism                                                                                 |
| ------ | --------------------------------------------- | ---------------------------------------------------------------------------------------------- |
| Model  | Plain state per independently changing region | Entity owns one projection plus adapter resources held outside the model                       |
| Msg    | Environment, intent or result                 | A listener translates input and dispatches a message                                           |
| init   | Initial state and effect descriptors          | Composition root constructs owners on opening                                                  |
| update | Pure transition on a message                  | Dispatch applies it and notifies only entities whose projected values changed                  |
| view   | Read-only presentation                        | Render builds elements for its region. Cache the child view at the parent boundary             |
| Cmd    | Typed work description                        | A retained background task starts the work. A foreground continuation dispatches its result    |
| Sub    | Registered external message source            | Retained observe/subscribe handles forward to the single bus and are disposed with their owner |

Broadcast environment messages such as locale and viewport to interested owners. Route directional input to the open subview first, otherwise to the focused screen. Use present-tense verbs for intents (SelectItem), past participles for results (SelectionSaved). A result carries one outcome and its instance generation and request ID. Hidden owners receive their results. Closed owners invalidate their generation.

Keep collection content and viewport separate from the focused-ID projection. Within a viewport, notify only the old and new focus decorations or a single cached focus overlay. Crossing its edge also updates the virtualised viewport. Keep animated controls in their own small render owner. Focus is meaningful model state; a GPUI focus handle merely synchronises OS input.

| Screen document                     | Reproduction                                         |
| ----------------------------------- | ---------------------------------------------------- |
| Data, States                        | Model and variants                                   |
| Events, Props                       | Inbound messages, outbound intents and parent data   |
| Behaviours, Input and accessibility | Composed primitive interactions and message mappings |
| Lifecycle, Hooks and callbacks      | Initialisation, subscriptions, commands and disposal |
| Navigation                          | Intents the hosting theme interprets                 |

## Recorded deviations

| Difference from a single root implementation                     | Evidence and limit                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| ---------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Partition render owners while preserving a single ordered stream | The published GPUI desktop benchmark reports about 3.6 ms per 1,000 live elements and roughly 20× lower unrelated update cost across a cached view. On the Linux example, four focus moves rendered the collection four times with nested caches and zero times with sibling caches. At 4K the sibling collection stayed cached for all 24 focus inputs. See [[research/sample-library-performance]]. The listbox allocation test establishes zero reducer allocations for a pair of focus moves. Neither establishes a TV frame budget. |
| Ownership of the next model                                      | Exclusive update of 4,096 u64 rows across 1,000 focus moves allocated zero bytes. Cloning before the same messages allocated 32,768,000 bytes in 1,000 allocations. Use an exclusive model borrow in the loop and return small Copy primitive state by value. Reproduce with `cargo test --release -p yaai-command-runner --test focus_allocations`.                                                                                                                                                                                     |

Test by feeding a message sequence into update and comparing its final model, effects and affected regions. No window or wall clock is needed. See [[research/tea]], [[specs/tea-runtime.spec]], [[specs/listbox.spec]] and [[invariants/ui.invariants]].

## References

- [Elm guide](https://guide.elm-lang.org/architecture/)
- [GPUI desktop benchmark](https://blog.zortax.de/posts/benchmarking-gui-frameworks)
- [Benchmark source](https://github.com/zortax/gui-bench)
