# T-025: YouTube replies and comment votes

- Goal: G3
- Agent: Antigravity
- Oracle: cargo test --offline -p yaai-youtube-source and scoped Clippy
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Extend the signed Rust TV comments adapter with reply pagination, modern comment shapes and provider-issued like and unlike actions. Preserve existing callers. Prefer explicit provider evidence to guessing endpoints. Do not send mutations live.

## Done when

- [x] Rust exposes reply cursor and safe vote capability on comments and replies. Opaque tokens stay out of Debug. Validate provider responses, handle unsupported states and failures.
- [x] Offline tests, docs and review. Consult vendor/MediaServiceCore as reference only.

## Notes / evidence

May write packages/youtube-source/src/tv.rs and src/tv/comments.rs, tests/fixtures/comments* and docs/specs/youtube-source.spec.md comments section and this log. No other edits, network, devices, auth or browsers.

## Questions

## Attempt log

### Attempt 1 (2026-12-12)

- Updated `docs/specs/youtube-source.spec.md#comments` first (`INV-DOCS-001`).
- Moved TV comments into `packages/youtube-source/src/tv/comments.rs` and re-exported `Comment`, `CommentId`, `CommentPage`, `Comments` from `packages/youtube-source/src/tv.rs` (no `lib.rs` edits; all existing callers preserved).
- Public API added/preserved:
  - Preserved: `Comment { id, author, text, published }`, `CommentId::as_str`, `CommentPage { comments, next_page_token }`, `Comments::{Disabled, Page}`, `YouTubeClient::comments`, `YouTubeClient::more_comments`.
  - Added on `Comment`: `reply_cursor(&self) -> Option<&str>`, `is_liked(&self) -> Option<bool>`, `can_like(&self) -> bool`, `can_unlike(&self) -> bool`.
  - Added on `YouTubeClient`: `comment_replies(&self, token: &AccessToken, reply_cursor: &str) -> Result<CommentPage, SourceError>`, `set_comment_like(&self, token: &AccessToken, comment: &Comment, liked: bool) -> Result<(), SourceError>`.
- Supports classic `commentRenderer`, TV `detailViewEndpoint` (including `reloadContinuationData`, engagement panel, overlay panel, and deferred active-comment vote resolution matched by `CommentId`), `commentRepliesContinuation`, and modern `onResponseReceivedEndpoints` / `onResponseReceivedActions` + `commentViewModel` + `frameworkUpdates.entityBatchUpdate.mutations`.
- Custom `Debug` on `Comment` and `CommentPage` keeps opaque continuation and action tokens redacted.
- Added offline fixtures `comments-tv.json`, `comments-tv-replies.json`, `comments-modern.json`, `comments-modern-replies.json`.
- Self-review (`yaai-code-review`, 7 rule pages): 1 finding (`BP-DATA-001` / `BP-MOD-021`: `has_positive_reply_count` missing `repliesCount.accessibility.accessibilityData.label` fallback used by `MediaServiceCore`), fixed and tested; 0 open findings.
- Checks: `cargo test --offline -p yaai-youtube-source` (59 passed), `cargo clippy --offline -p yaai-youtube-source --all-targets -- -D warnings` (clean), `cargo fmt -p yaai-youtube-source -- --check` (clean), `RUSTDOCFLAGS="-D warnings" cargo doc --offline -p yaai-youtube-source --no-deps --document-private-items` (clean), `cargo check --offline -p yaai-native` (clean), `bin/doc-links check` (0 findings).

### Validation 2026-12-12 Claude Opus 5.5 attempt 1 PASS

317bf58. 59 tests and Clippy, fmt, native check passed independently. Validated cursor isolation, parent exclusion, deferred identity check, vote directions and redaction. Live vote response and modern provider shapes remain for T-003. Debug artifacts 3,267,460 KiB below threshold. Adapter accepted.
