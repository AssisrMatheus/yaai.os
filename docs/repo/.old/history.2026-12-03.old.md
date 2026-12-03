---
description: The .old pattern; where superseded docs go, how they are named, and how they point at their replacement and commit.
tags: [repo, docs, history, old]
superseded_by: '[[repo/history]]'
commit: 19d638b
---

# Documentation history: `.old/`: When text moves to `.old/`

When the user driving the agent decides a change that overwrites or rewrites text under `docs/`, the agent moves the
old text into the `.old/` folder of the scope that held it, in the same commit as the new text.

- Rewording that keeps the meaning (a typo, a broken link, formatting) stays in git history only.
- A change of meaning (a rule, a decision, a behaviour, a definition) moves the old text.
- A deleted page with no successor still moves; its `superseded_by` names the scope index.
