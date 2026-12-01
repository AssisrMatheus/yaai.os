---
description: Earlier commit message checks.
tags: [repo, commits, old]
superseded_by: '[[repo/commits#What runs]]'
commit: ee68d26
---

# Commit message checks

| Hook                | Runs                                                                               | On                               |
| ------------------- | ---------------------------------------------------------------------------------- | -------------------------------- |
| `.husky/commit-msg` | `commitlint --edit`, then `bin/doc-links commit <msg-file>` when the binary exists | the message and staged docs/code |
