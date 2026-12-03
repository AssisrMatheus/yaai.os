---
description: When to add a dependency, how it is declared, checked, pinned and upgraded, and how its documentation is read.
tags: [best-practices, dependencies, old]
superseded_by: '[[best-practices/dependencies.rules#BP-DEPS-012: Check advisories, licences and sources]]'
commit: pending
---

# Dependencies: BP-DEPS-012

### BP-DEPS-012: Check advisories, licences and sources

`cargo deny check` passes for advisories, bans, licences and sources, including duplicate versions and wildcard requirements. Prefer a single version where compatible; when supported dependencies require incompatible versions, the owner authorises an exact-version duplicate skip after reviewing their reverse dependency paths and confirming the security, licence and source audits pass. Document the reason beside the skip, retain the ban on unreviewed duplicates, and remove the skip when versions converge. No further owner approval is required for these unavoidable duplicate skips.
Why: known vulnerabilities and unknown sources are caught before merge.
Check: lint
