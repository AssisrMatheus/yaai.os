# T-160: Publish standard TV builds regardless of repository visibility

- Owner Codex main. Attempts 1/3. Depends on T-157. No children.
- Scope TV release tooling, CI documentation and release. Keep the fixed destination, standard variant, signing and digest checks.
- Done when tool tests pass, main and release tag agree, and the uploaded APK digest matches. Check Shield after reported reset.
- 2026-12-19 Initial publication stopped on public visibility before any push. Owner explicitly authorized public release and requested visibility-neutral tooling.

2026-12-19 Codex main attempt 1. 2eee407 removes the GitHub visibility query and retains the pinned upstream, release-only APK, ABI, signer and digest checks. cargo test -p tv-release passed 5 tests. Scoped Clippy, formatting and doc-links clean. Release preflight previously refused public origin. Shield accepted the in-place standard update then rebooted. Monitor before final rollout.

2026-12-19 Codex validate_release, attempt 1, PASS. Five tool tests passed. Verified the pinned upstream, visibility-neutral publication and matching local and remote SHA-256. Remote main and tv-v0.3.1 both resolved to 90c2ea53 at publication.

Codex main accepted. Shield recovered after a cold boot and retained profiles. Installed 0.3.1 in place and verified the installed APK digest and channel picker on HDMI. The cause of the prior reboot remains unknown.
