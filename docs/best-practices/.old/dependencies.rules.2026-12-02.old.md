---
description: Superseded dependency audit rule before approval of unavoidable duplicate versions.
tags: [best-practices, dependencies, old]
superseded_by: '[[best-practices/dependencies.rules#BP-DEPS-012: Check advisories, licences and sources]]'
commit: pending
---

# Dependencies: Dependency audit

### BP-DEPS-012: Check advisories, licences and sources

`cargo deny check` passes for advisories, bans, licences and sources, including duplicate versions and wildcard requirements.
Why: known vulnerabilities and unknown sources are caught before merge.
Check: lint
