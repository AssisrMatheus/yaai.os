---
description: Research on allocation in the TEA update path and how to measure it.
tags: [research, performance, tea]
---

# Allocation

Research only. Read 2026-12-01. **Inference** marks a reading of the evidence.

## Evidence

- `Vec::new` does not allocate until elements are pushed.
- A `#[global_allocator]` wrapper can count allocations in a test.

## Implications

`Logic::update` returns `Vec<Effect>`. An update with no effects therefore allocates nothing for them ([[specs/tea-runtime.spec]]). The command runner's focus test counts allocations around complete dispatch loops ([[specs/command-runner.spec]]).

**Inference.** An update that changes the model in place avoids cloning large collections. Item storage stays outside focus transitions, as [[architecture/tea]] records. No TV frame budget has been measured.

## References

- [Vec::new](https://doc.rust-lang.org/std/vec/struct.Vec.html#method.new)
- [GlobalAlloc](https://doc.rust-lang.org/std/alloc/trait.GlobalAlloc.html)
