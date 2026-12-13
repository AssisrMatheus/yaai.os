# T-063: scopes

- Goal: G3
- Agent: scopes implementation
- Oracle: Exercise on TV emulator then Shield via Elgato
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Restore track and quality choices by viewer and series, movie collection or YouTube with global subtitle styling.

## Done when

- [x] Restore track and quality choices by viewer and series, movie collection or YouTube with global subtitle styling
- [x] Applicable regression checks and docs are current

## Notes / evidence

## Questions

## Attempt log

2026-12-12, attempt 1, implementation Codex GPT-6.3 Astra. Bind viewer and server to validated show, film collection or title IDs. Restore compatible choices on player readiness and keep caption appearance viewer-wide. Parent owns Gradle, emulator and Shield checks.

Implemented direct, queue and sibling playback identity and private audio, subtitle, resolution, delivery, alternate file and speed choices. Plex uses grandparent and collection keys. Jellyfin uses SeriesId, TmdbCollection or one visible box set. Missing or ambiguous membership falls back to the title. Only an exact technical file match or sole equal height is restored. Library grouping remains per server. YouTube streams and recordings use one viewer scope.

Ran cargo test and cargo clippy --all-targets -- -D warnings, each scoped with -p yaai-tv -p yaai-plex-source -p yaai-jellyfin-source. All 162 tests passed and Clippy is clean after extracting metadata parsing and boxing the stream reply. Scoped cargo fmt -- --check, git diff --check and bin/doc-links check passed. First parent Android build caught an unfinished caption role flag. Replaced with a typed automatic field and the next Android build passed. Three initial PlaybackPreferencesTest cases passed. Parent reruns final Kotlin tests, JNI and device checks including am instrument -w -e check scopes os.yaai.tv.test/os.yaai.tv.DialogueCheck. The instrumentation fixture is isolated from household preferences.

Changes review against Rust, errors, ownership, module design, boundary, testing and UI/state rules found two issues. BP-STATE-020 moved the first Android preference read to the resolver and BP-STATE-027 defers speed persistence until the hardware confirmation. No open findings in this scope. Parent workspace lint reports the same 175 unrelated findings under .claude/skills.

2026-12-12 integration, dc353c3. Emulator scopes instrumentation passed including file-height fallback. Plex sh-subtitles, sh-restored and sh-offSet show English external subtitles restored on reopening a film and the prior Off choice restored manually. Cross-episode and franchise identity and unsupported choices are covered by fixtures. No household trilogy test.

2026-12-12 closure. Independent Codex validation PASS on 54ebba8..dc353c3. Android and workspace checks, evidence, test limits and cleanup in handoff/2026-12-12-vision-collections.md.
