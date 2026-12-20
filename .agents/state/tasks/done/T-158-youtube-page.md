# T-158: Remember YouTube channel per grant

- Parent T-157, attempt 1/3, owner store worker. No dependencies. Main records results.
- Done when migration preserves existing grants, selected numeric page ID survives rotation and clears on removal, scoped profile tests pass.
- Scope packages/profile-store and docs/specs/profile-store.spec.md.

2026-12-19 Codex store worker, attempt 1. Added nullable profile_youtube.page_id, validated per-grant reads and writes and upgrade coverage. cargo test -p yaai-profile-store passed 29 tests, including isolation, removal and migration. Main verified migration and restart with the copied Shield database. See T-157.

2026-12-19 Independent validation PASS, Codex, attempt 1. Reviewed working tree against ceb37da including new files. T-157 signed history, T-158 storage and migration, T-159 Vision picker and Settings accepted. No fresh device authorization. Scoped Rust and Android tests passed. Android-target Clippy still reports 32 errors in untouched files. Shared dev build measured 27,264,700 KiB, inspected dry run and cleaned to zero before release work.
