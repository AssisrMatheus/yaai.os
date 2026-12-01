---
description: Owner decisions governing layers.
tags: [invariants]
---

# layers invariants

## INV-LAYERS-001: Keep the four layers directed

Active · Decided: 2026-12-01, owner

UI reaches services only by commands. Services receive adapters and repositories by injection. Adapters own external systems and repositories own data access. Neither imports UI. The composition root wires the implementations.
