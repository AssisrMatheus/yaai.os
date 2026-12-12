# T-055: Android TV catalogue

- Goal: G3
- Agent: orchestrator
- Oracle: catalogue tests, Android resource build and language fixtures
- Attempts: 2/3
- Depends on: none
- Children: none

## Objective

Localise TV from the native message catalogue.

## Done when

- [x] All supported locales cover TV controls, player and recovery.
- [x] Generated Android resources follow catalogue ownership and fallback.
- [x] Translation checks and a household build pass.

## Notes / evidence

Parent owns generation and review. Translation worker owns only non-English tv files in work/vision.

## Questions

None.

## Attempt log

Attempt 1. Translate TV strings into Canadian French and Brazilian Portuguese.
Job e0f9a341-a0ed-4251-aa8f-e038488a80f5, Claude Opus 5.5 medium.
196 messages plus geometric separator. Native catalogue tests and clippy passed, localized4 build passed.
Debug Shield fr4 and pt4 validate French and Portuguese. First preview applied override too late, fixed
with a themed context. French wordmark wrap fixed after frnav2. Keep provider titles in source language.

Attempt 2, 2026-12-12. Implementation worker, OpenAI Codex GPT-6.3 Astra.
The first review found plural French switch labels, spacing used for layout and stale locale proof.
Updated packages/i18n/messages/tv/{en,fr-CA,pt-BR}.json and packages/i18n/examples/support/mod.rs.
ViewerSettings.kt uses setting-off for switches and puts hidden-category in SettingRow.value.
Kept track-off plural for subtitles. Shortened default-captions and default-rate, used Ajustes for
device-settings in pt-BR and replaced padding in setting-summary, time-pair and yt-list-saved.
Keep label and value separate so the renderer can lay them out and announce them together.

Passed cargo test --locked -p yaai-i18n (16 catalogue, 13 generator, 1 doctest),
cargo fmt -p yaai-i18n -- --check, cargo clippy --locked -p yaai-i18n --all-targets -- -D warnings,
pnpm exec oxfmt --check packages/i18n/messages/tv, bin/lint packages/i18n and bin/doc-links check.
cargo run --locked -p yaai-i18n --example tv_resources -- target/t055.a62PlDhD produced 200 strings
per locale. French XML retains U+00A0 before both question marks and distinguishes Désactivé from
Désactivés. Self-review found no open issues under BP-I18N-001/007/009/020/023, BP-UI-008,
BP-STATE-008 and BP-A11Y-004. Parent retains Android build, fresh locale gallery and device proof,
including large text, remote navigation and announcements. Independent validation pending.
Independent PASS at 5b4292c after attempt 2. 214 matched keys, XML, nine locale captures, catalogue, generator and household build verified. TalkBack device testing remains with T-051.
