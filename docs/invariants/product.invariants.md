---
description: Product invariants for yaai.os.
tags: [invariants, product]
---

# Product invariants

## INV-PRODUCT-001: No app ads or unrelated suggested content

Active · Decided: 2026-11-26, owner

No screen, surface, feed, empty state, notification, or API response in `yaai.os` may display advertisements, sponsored placements, upsells, or unrelated suggested content. Every item shown to the user must come from the user's own media, explicitly configured sources, or an explicit user query.

Owner decision, 2026-12-12. The sole exception is advertising Twitch includes in a requested live broadcast when an ad-free stream is unavailable. Play that stream intact. This permits no separate ad request, sponsored shelf or unrelated suggestion.

Explained in [[product/SKILL]].
