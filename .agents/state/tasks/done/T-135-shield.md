# T-135 TV 0.1.8 on Shield

Main session, attempt 1. Depends on T-134. Scope limited to TV version metadata, main and Shield sif. Owner explicitly requested public publication with the packaged TV registration. Verify release tag and digest. Verify main, APK signature and digest, in-place install, launch and HDMI picker. Evidence in work/t135.

## Attempt log

Started on d4f49bea, Shield 0.1.7.

2026-12-16 Signed local bin/tv-release --json build, Gradle tests and signer verification succeeded. adb install -r updated Shield sif in place, version 1008, cold start OK. HDMI picker changed from lime to sea glass and focus was restored. Owner approved publishing the packaged TV registration publicly. Used GitHub CLI for this release because the standard publisher requires a private repository. Release tv-v0.1.8 points to 94b0bca7. GitHub, Shield and local SHA-256 match. Private target/debug 20710700 KiB retained. Independent validation assigned to Claude Opus 5.5 medium.

Independent validation PASS, job 37cbd818-baf0-4030-b7e8-74ac7695915a. Confirmed version, ARM ABIs, signing identity, remote tag, digest and HDMI captures. The public GitHub CLI upload including TV registration was explicitly requested for this version. It remains an exception to the private publication procedure. The APK is the signed release variant, not the household variant. Fetched the remote tag locally. Left release automation unchanged.
