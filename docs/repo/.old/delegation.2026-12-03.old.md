---
description: When to delegate to sub-agents, how to pick providers and models in T3 Code, and how to write and verify sub-agent briefs.
tags: [repo, agents, delegation, old]
superseded_by: '[[repo/delegation#Main loop first]]'
commit: pending
---

# Delegation: Main loop first

A single session with focused docs and skills beats a multi-agent relay on quality, cost, and latency whenever the work shares context. Keep work in the main session by default:

- Chained edits on the same files or data where one step feeds the next.
- Work that requires a long brief going out and a lossy summary coming back.
- Small tasks cheaper to finish directly than to brief and verify.

Delegate to a sub-agent only when one of these holds:

1. **Parallel independent slices**: self-contained pieces with disjoint write paths and a clear contract.
2. **Black-box verification**: fresh eyes judging a diff against governing docs and deterministic check outputs without seeing the implementer's reasoning.
3. **Context isolation**: a broad lookup, research sweep, or verbose investigation that would flood the main context.

**Split by context, never by problem type.** One sub-agent owns one self-contained slice end to end rather than passing partial work through a chain of specialists.
