---
description: Which precedents govern message routing, effects and render ownership?
tags: [research]
---

# TEA from Elm to GPUI

Checked 2026-12-01. Elm's guide separates model, update and view. Schooler's shell broadcasts environment changes, routes user input to its overlay or focused screen, and delivers results by owner. Its task wrapper captures a cancellable context, announces work, recovers a panic and returns a result. The wrapper lives outside the model. Reviewed revision f1b273a98dddbaf24e8d72d8f280b2b310234efd, including packages/teakit/task.

The sibling game renderer's data-driven-state-rendering and state-and-reducer specs separate the pure transition from a commit pass. They take time as input, keep GPU objects outside state and document departures that avoid per-frame work. Its JavaScript import zones suggest a Rust equivalent: restrict the entire pure dependency closure and the standard-library APIs it can call.

Inference for yaai.os: keep one ordered message stream and give independently changing regions separate render owners. Record replayable addresses as data. An executor handle belongs to the shell runtime. The cost of the proposed split must be measured on each target.

## References

- [Elm architecture](https://guide.elm-lang.org/architecture/)
- [Schooler architecture at the reviewed revision](https://github.com/AssisrMatheus/schooler/tree/f1b273a98dddbaf24e8d72d8f280b2b310234efd/docs/architecture/matheus)
- [Schooler task wrapper](https://github.com/AssisrMatheus/schooler/tree/f1b273a98dddbaf24e8d72d8f280b2b310234efd/packages/teakit/task)
- [GPUI](https://gpui.rs/)
