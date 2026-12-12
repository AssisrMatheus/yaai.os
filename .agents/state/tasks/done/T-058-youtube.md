# T-058: Vision youtube

- Goal: G3
- Agent: youtube implementer
- Oracle: TV unit tests and interaction review against the assignment
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Vision youtube per assignment in mailbox.

## Done when

- [x] All assigned interactions meet mailbox criteria
- [x] Applicable regression checks and docs are current

## Notes / evidence

- Write scope and exclusions:
- Governing references:
- Evidence and artifact locations:

## Questions

Append dated questions, options, recommendations and answers.

## Attempt log

Append attempts, validations, escalations and closure per docs/agents.md.
2026-12-12 Codex Astra implementation 1. Preserve provider shelf boundaries, separate independent cursors, bind channel reads to the verified owner. Oracle cargo test -p yaai-youtube-source and Android Rust cross-check.

2026-12-12 T-058 attempt 1 READY FOR VALIDATION. Scope apps/tv/src/youtube.rs, youtube/{choices,grants,home}.rs and packages/youtube-source/src/{lib,tv,tv/home,tv/actions,tv/actions/uploads}.rs, docs/specs/youtube-source.spec.md and its history. T-057 owns chat modules. Rust actions 0/5 preserve Home groups and indices, 36 extends a shelf, 37 routes chat, 38 extends the verified channel, 39/40 load Watch later independently. Action 8 already confirms direct saves. Existing reply actions retain both lists. Action 29 uses verified channel metadata and the newest uploads, prefers same-owner alternative shelves and falls back to other uploads.

Read vendor SmartTube ChannelPresenter and MediaServiceCore BrowseHelper, TV Home and next fixtures. Reviewed with yaai-code-review in changes mode against Rust, errors, ownership, module design, data boundaries, security and testing. BP-RUST-060 resolved by constructing tile metadata without unchecked indexing. BP-SEC-017 restricted channel art origins, verified owner identity and retained signed owner fallback. BP-DATA-034 covers duplicate suppression. No open findings in scope.

cargo test -p yaai-youtube-source (117 passed), cargo clippy -p yaai-youtube-source --all-targets -- -D warnings, cargo clippy --locked --release --target armv7-linux-androideabi -p yaai-tv -- -D warnings with Android NDK 27.2.12479018, scoped rustfmt --check, scoped bin/doc-links check and git diff --check passed. Workspace fmt and doc-links identified concurrent edits outside scope, reported to parent. No signed account requests or physical TV checks. Parent integrates Kotlin, checks real channel data and fills the superseding commit in docs/specs/.old/youtube-source.spec.2026-12-12.old.md.

2026-12-12 PASS and closed by Codex. Acceptance reviewer passed provider shelves, separate continuations, channel ownership and Watch later. See e3d67ed, work/vision/channel70.png and grid76.png. No subscription or playlist writes exercised.
