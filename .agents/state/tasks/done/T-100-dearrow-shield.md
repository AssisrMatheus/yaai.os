# T-100: DeArrow on Shield

- Goal: G3
- Agent: Codex orchestrator
- Oracle: Compare Shield search for dtp6b76pMak with its live hash bucket and SmartTube Stable with both switches off and on.
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Verify community titles and frames on the installed household app.

## Done when

- [x] The yaai.os title and thumbnail match the eligible community submission and SmartTube with both options enabled.
- [x] The SmartTube baseline differs and its settings are restored.

## Notes / evidence

- Scope limited to Shield verification and records. See docs/screens/youtube-home.screen.md and docs/specs/youtube-source.spec.md.
- Evidence under work/dearrow100/.

## Attempt log

2026-12-13 Codex, attempt 1 at 1815016. ytprefs.png shows DeArrow on. results.png matches dtp6b76pMak.json and frame.jpg at 1536.414019 seconds. SmartTube Stable 31.63 shows the original split artwork in stable.png with both options off (soff.png), then the same sofa frame and “Using the Apple Vision Pro” in compared.png with both on (son.png).
SmartTube switches restored in restored.png. No changes to yaai.os settings or binaries.

Home restored on the same profile (home.png). During navigation an unintended video opened briefly and was backed out. Private target/debug measured 20667056 KiB, below cleanup threshold.

### Validation 2026-12-13, Codex GPT-6, attempt 1, PASS

Independent review against 1815016 confirmed both replacements against the live data and SmartTube captures, the original baseline and both switches restored. Records only. Closed for this search sample.
