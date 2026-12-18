---
description: How themes route intents, restore focus and keep navigation responsive.
tags: [best-practices, ui, navigation, old]
superseded_by: '[[best-practices/navigation.rules#BP-NAV-003: Prefetch on focus intent]]'
commit: 37e232f4
---

# Navigation: BP-NAV-003

### BP-NAV-003: Prefetch on deliberate intent

Issue a cancellable, paced command on sustained focus or equivalent pointer or touch intent. Repeated focus traversal coalesces work. Avoid a fetch for every mounted poster.
Why: A user crossing a virtualised grid should not request every destination.
Check: review
