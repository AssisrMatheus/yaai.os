# T-056: Vision subtitles

- Goal: G3
- Agent: subtitles implementer
- Oracle: TV unit tests and interaction review against the assignment
- Attempts: 2/3
- Depends on: none
- Children: none

## Objective

Vision subtitles per assignment in mailbox.

## Done when

- [x] All assigned interactions meet mailbox criteria
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions: Subtitle*.kt, RecordingCaptions.kt, SettingsPage.kt, res/values/subtitles.xml, SubtitleControlsTest.kt, docs/screens/tv-subtitle-controls.screen.md, docs/screens/tv-settings.screen.md. HomeActivity, ViewerSettings, i18n catalogues, profile-store and shared docs ship as work/vision/subtitle.patch (against HEAD).
- Governing references: INV-PLAYBACK-001, INV-UI-005/007/008, docs/screens/tv-subtitle-controls.screen.md, docs/screens/tv-settings.screen.md#subtitles, docs/specs/profile-store.spec.md#preferences.
- Evidence and artifact locations: work/vision/subtitle.patch. Sources: Apple TV subtitle styles (support.apple.com/guide/tvapp/atvb5ca42eb9/web), tvOS 26.4 in-playback styling (gearpatrol.com/tech/apple-tv-tvos-26-4-subtitle-styling), Netflix TTSG general requirements (backlothelp.netflix.com/hc/en-us/articles/215758617), 47 CFR 79.103 display settings, Rivulet SubtitleAdjustments.swift and Moonfin SubtitleOffsetPolicy.kt (vendor/).

## Questions

Append dated questions, options, recommendations and answers.

## Attempt log

Append attempts, validations, escalations and closure per docs/agents.md.

- 2026-12-12 attempt 1 (subtitles sub-agent): default look is Clear (white, drop shadow, no box); Settings > Subtitles adds style, color, position with a live sample; More > Adjust subtitles opens a top-corner panel with timing (0.1 s, 0.5 s after ten repeats, ±10 s, reset), size, style and position. Timing covers app-loaded text tracks; embedded tracks read Not adjustable until VideoSurface shifts the text renderer. Unit tests added; not compiled or run (no Gradle in scope). Parent applies the patch, builds, runs Rust and TV tests and checks on the Shield.

- 2026-12-12 validation of attempt 1 (OpenAI GPT-6), FAIL on e96c61b plus working tree. A cue starting at 0 ms displays at 100 ms with a 400 ms delay because both clock and cursor clamp to zero. Reset remains actionable at zero and arrow targets are 20 dp.
- 2026-12-12 attempt 2 (OpenAI GPT-6, subtitles implementer). SubtitleTiming.kt preserves negative time and RecordingCaptions.kt clears once before zero. SubtitleControlsTest.kt exercises a 400 ms delay, forward and backward seeks and native track reads. SubtitlePanel.kt projects availability into focus, accessibility and pointer state, sizes targets to 48 dp and scrolls within space estimated for two raised subtitle lines. Self-review against BP-A11Y-013/017/022, BP-TOKEN-016/028, BP-MOTION-001 and BP-TEST-005/007. Scoped git diff --check and target/release/doc-links check exited 0 (zero findings). Parent runs Gradle and validates timing, reset, six-button routing, pointer feedback, return focus, large text and overlap. Native authored positions and longer cues still require device observation.

2026-12-12 PASS and closed by Codex. Attempt 2 passed independent review after 6e841a4 preserved the selected transport action. Ten subtitle unit tests passed. On the Shield adjust80.png, plus80.png, minus80.png and adjustBack80.png confirm no strip overlap on the sample, a 100 ms delay, disabled reset at zero and More focus on dismissal. Embedded tracks still use authored timing.
