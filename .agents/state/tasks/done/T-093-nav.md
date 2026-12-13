# T-093: TV navigation

- Goal: G3
- Agent: orchestrator
- Oracle: cargo test -p yaai-tv return_and_activate and emulator D-pad traversal
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Rename the YouTube tab and reorder TV navigation.

## Done when

- [x] Search icon, Queue icon, Home, Library, Videos, Live, TV, Apps, Settings icon appear in remote order.
- [x] Videos opens YouTube and other commands retain their destinations.

## Notes / evidence

TV Home, nav diagrams, remote example, Android layout and controller, Rust Home and tests. Exclude provider branding. Evidence in work/nav.

## Questions

None.

## Attempt log

2026-12-12 orchestrator GPT-6.3 attempt 1. Align layout, focus and command indices with tv-home.screen.

HomeActivity, home.xml, lib.rs, TV messages, screen diagrams and remote instructions changed. Fixed the stale retry label seen during emulator testing. Android assembleDebug and testDebugUnitTest, cargo fmt, workspace Clippy and tests, pnpm format:check, typecheck, test and bin/doc-links check passed. pnpm lint retained 175 unrelated .claude findings. Self-review found no outstanding issues against navigation, UI, Rust, localization and testing rules.

2026-12-12 independent Codex validation PASS, attempt 1 against 69392e8. cargo test -p yaai-tv return_and_activate passed. work/nav/videos-final.png, live-final.png and apps.png confirm order and routing. Library also checked. YouTube feed unavailable. Closed at 512a53d. Private debug target 19597920 KiB, below threshold.

2026-12-12 requested Shield deployment. Household build from b752d4a, matching certificates, adb install -r succeeded. Device SHA-256 fc54ea25dc580cbc045c43e03b5705ba85bc35eefc88dda33c2dad55d7d9a938 matches build. HDMI confirmed all nine destinations in order at work/nav/shield-home-nav.png. Home focused. Private debug target 19597920 KiB.
