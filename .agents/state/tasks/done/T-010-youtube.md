# T-010: YouTube on Android

- Goal: G3
- Agent: youtube worker
- Oracle: cargo test and clippy for owned package, inspect real implementation and deterministic edge tests
- Attempts: 1/3
- Depends on: none
- Children: none

## Objective

Cross-compile existing real YouTube account and TV source for ARMv7 Android with verified platform TLS. Preserve desktop behaviour and API. Own packages/youtube-source and docs/specs/youtube-source.spec.md.

## Done when

- [x] Objective covered by deterministic tests and governing spec
- [x] Scoped checks and self-review pass

## Notes / evidence

Parent T-003 owns workspace registration, lockfile, spec index, live checks and integration. Follow docs/architecture/layers.md. No hardware, server, credentials or browser access.

## Questions

None pending.

## Attempt log

2026-12-12 worker Codex Astra medium attempt 1. Keep the desktop curl path. Android uses the existing TV reqwest and native-tls stack with vendored OpenSSL and platform trust roots. Verify the ARMv7 build plus offline request and body limit tests on the host.

2026-12-12 attempt 1 continued. Changed `packages/youtube-source/{Cargo.toml,src/lib.rs,src/android.rs}`, `docs/specs/youtube-source.spec.md` and Cargo-generated dependency entry in the shared lockfile. Android uses the TV stack's reqwest 0.12.28 (MIT/Apache-2.0) with native-tls 0.2.18. Inspected the installed OpenSSL implementation for Android system root loading and hostname checks. Desktop retains curl and the same API.

- With NDK 27.2.12479018 prebuilt Linux x86_64 bin on PATH, ANDROID_NDK_ROOT set to the NDK, CC_armv7_linux_androideabi and CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER set to armv7a-linux-androideabi30-clang and AR_armv7_linux_androideabi set to llvm-ar, `cargo build --offline --locked -p yaai-youtube-source --target armv7-linux-androideabi` and `cargo test --offline --locked -p yaai-youtube-source --target armv7-linux-androideabi --no-run` exited 0. NDK llvm-readelf showed ELF32 ARM, libdl.so and libc.so on `target/armv7-linux-androideabi/debug/deps/yaai_youtube_source-4abc8151d581de40`.
- `cargo test --offline --locked -p yaai-youtube-source` passed all 25 host tests, including three in `src/android.rs`. `cargo clippy --offline --locked -p yaai-youtube-source --all-targets -- -D warnings` passed on host and with `--target armv7-linux-androideabi`. Scoped cargo fmt, cargo doc with -D warnings, doc-links and spec oxfmt checks exited 0.
- Self-review found no open issues in the owned files against Rust, errors, ownership, module design, security, data boundaries, layers, testing and dependencies. Checked BP-SEC-005/011/019, BP-DATA-022, BP-RUST-056/061/064, BP-MOD-014, BP-TEST-006/013 and BP-DEPS-004/010/023. No on-device TLS handshake or server access. Next, T-003 handles integrated live checks and validation.

### Validation 2026-12-12, Codex Astra, PASS

25 host tests, ARMv7 test linkage, build and Clippy. Android source accepted the new grant and loaded 20 videos. Independent scoped Cargo tests and Clippy passed. No blocking scoped findings. Live integration belongs to T-003. Shared cleanup at idle boundary, target/debug 2848708 KiB retained.
