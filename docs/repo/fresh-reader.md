---
description: How to evaluate a contributor route from a clean session and use the result to improve it.
tags: [repo, workflow, docs]
---

# Fresh-reader evaluation

Use this when a change affects how someone finds a runnable feature, its governing contract or its verification. A link check can prove that a page exists. A reader starting with a task can show whether that page leads them to the right action.

## Run the pilot

1. Choose a commit and a question before reviewing the change. For the first baseline, use all three questions below. On a later change, repeat the affected question.
2. Give a fresh session the repository at that revision, the question, and a request for the paths and commands supporting its answer. Give it ordinary repository access in read-only mode. Keep prior chat, suggested routes, earlier results and scoring notes out of its brief. Follow [[repo/delegation]] when dispatching a reader.
3. Check the answer against the files at that revision. Does the route exist? Does the cited contract govern this task? Would the proposed command or interaction exercise the claimed behaviour? A command the reader proposes still needs to be identified as unexecuted unless someone ran it.
4. Record one row per question in the PR description, or in the commit body for a local change. Include the revision, runtime and model, question, answer with evidence, verdict and any correction. Mark **pass** when the contributor could act unaided, **partial** when a concrete correction was needed, and **miss** when the answer led nowhere or to the wrong action.
5. Fix the first place the reader went astray. Examples include stale start instructions, a routing row that uses unfamiliar words, or two pages that disagree. Repeat the same question in a fresh session at the revised commit and compare the evidence. If the original route worked, record the pass.

## Pilot questions

- What can I run today?
- Where does a new theme's navigation belong?
- Where would I add an external media adapter, and how would I verify the change?

## Using the results

Keep the decision on its governing page so future readers can reach it from any supported runtime. Keep the observation with the change that produced it. A recurring correction can justify a better pointer or a deterministic check under [[repo/workflow]]. Consider a shared automated run once repeated evaluations yield actionable findings and the scoring criteria hold up across readers.

## References

- [Notion, A New Shape for Work](https://www.notion.com/a-new-shape-for-work)
