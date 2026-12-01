---
description: How code validates input at trust boundaries, layers services and adapters around external systems, models domain data, and reads or writes it.
tags: [best-practices, data, old]
superseded_by: '[[best-practices/data-boundaries.rules]]'
commit: pending
---

# Data boundaries

### BP-DATA-012: Reach the external system only through its service

Code outside the adapter's module imports only the service and the domain model, never the adapter, its client or its generated types (module privacy or import rules).
Why: one leak makes the seam decorative.
Check: review
