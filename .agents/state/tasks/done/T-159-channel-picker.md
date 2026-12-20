# T-159: TV YouTube channel picker

- Parent T-157, attempt 1/3, TV UI worker. Main records results. No dependencies for implementation.
- Done when one-time YouTube choice after sign-in, existing unchosen sign-ins and Settings change path show localized channel rows with current mark and clear stale content after a choice.
- Scope Kotlin TV, TV locale resources and screen docs.

2026-12-19 Codex UI worker and main, attempt 1. Localized picker after successful pairing and migrated grant, one prompt per viewer, Settings → Connected services → YouTube. Main adapted the dialog to the full Settings canvas, glass panel and focused avatar preview, corrected cropped rows. See T-157 emulator evidence. Gradle testDebugUnitTest and assembleRelease pass.

2026-12-19 Independent validation PASS, Codex, attempt 1. Reviewed working tree against ceb37da including new files. T-157 signed history, T-158 storage and migration, T-159 Vision picker and Settings accepted. No fresh device authorization. Scoped Rust and Android tests passed. Android-target Clippy still reports 32 errors in untouched files. Shared dev build measured 27,264,700 KiB, inspected dry run and cleaned to zero before release work.
