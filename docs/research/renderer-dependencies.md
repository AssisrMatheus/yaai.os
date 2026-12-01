---
description: Resolved GPUI licence exceptions, duplicate versions and distribution obligations for the Linux renderer.
tags: [research, dependencies, rendering]
---

# Linux renderer dependency audit

On 2026-12-01, cargo-deny 0.20.2 checked a locked fixture containing only the published
`gpui-pre` and `gpui-pre-platform` crates at `=0.3.14`. Both disabled default features and the platform
crate enabled `x11` and `wayland`. The original workspace policy reported 13 licence failures and 16 duplicate
families for `--target x86_64-unknown-linux-gnu`. Without a target filter it reported 15 and 27 respectively.
The extra licence findings came from the Apple build dependency `cbindgen` and the Windows font dependency
`dwrote`. The full graph includes target-specific dependencies even when the build product is Linux.
See [[research/gpui]] for the platform evidence and [[repo/lint-rules#Bindings]] for the policy.

## Licences and distribution

The exact crate releases and additional SPDX terms are listed in `packages/lints/cargo-deny.toml`.
BSD-2-Clause, BSD-3-Clause and ISC require retaining applicable copyright and licence notices.
Keep the full texts with binary distributions and respect the BSD-3-Clause endorsement restriction.
For `encoding_rs`, BSD-3-Clause applies alongside the chosen MIT or Apache-2.0 terms.
Preserve Zlib notices in source distributions and mark altered sources. Retain the CC0 dedication
with the component record. For distributed MPL-covered code, tell recipients how to obtain the corresponding
source, including modifications to covered files, under MPL-2.0. Check the actual artefact for included code
and notices when packaging. An entry needed only to resolve another target does not establish that it ships.

## Duplicate versions

These are the all-target diagnostics from the isolated graph. The gate tests the newest member of each cohort
normally. Every skipped member has an exact version. Review the full cohort when the lock changes because
replacing the sole unskipped member can still produce a passing check.

| Crate              | Resolved versions           |
| ------------------ | --------------------------- |
| `bitflags`         | 1.3.2, 2.13.2               |
| `font-types`       | 0.11.3, 0.12.7              |
| `getrandom`        | 0.2.17, 0.3.4, 0.4.3        |
| `hashbrown`        | 0.14.5, 0.16.1, 0.17.2      |
| `heck`             | 0.4.1, 0.5.0                |
| `miniz_oxide`      | 0.8.9, 0.9.1                |
| `objc2`            | 0.5.3, 0.6.5                |
| `objc2-app-kit`    | 0.2.2, 0.3.2                |
| `objc2-foundation` | 0.2.2, 0.3.2                |
| `png`              | 0.17.16, 0.18.1             |
| `r-efi`            | 5.3.0, 6.0.0                |
| `read-fonts`       | 0.37.0, 0.41.0              |
| `roxmltree`        | 0.20.0, 0.21.2              |
| `rustc-hash`       | 1.1.0, 2.1.3                |
| `serde_spanned`    | 0.6.9, 1.1.3                |
| `skrifa`           | 0.40.0, 0.44.0              |
| `spin`             | 0.9.9, 0.10.1               |
| `syn`              | 2.0.119, 3.0.10             |
| `thiserror`        | 1.0.69, 2.0.21              |
| `thiserror-impl`   | 1.0.69, 2.0.21              |
| `toml`             | 0.8.23, 1.2.3+spec-1.1.0    |
| `toml_datetime`    | 0.6.11, 1.1.3+spec-1.1.0    |
| `toml_edit`        | 0.22.27, 0.25.21+spec-1.1.0 |
| `windows-sys`      | 0.48.0, 0.61.2              |
| `winnow`           | 0.7.15, 1.0.5               |
| `zbus`             | 5.19.0, 6.6.0               |
| `zbus_macros`      | 5.19.0, 6.6.0               |

**Inference.** Repeating the two-root fixture isolates the renderer's transitive requirements from unrelated
workspace dependencies. Compare its diagnostics against the locked workspace graph before extending the policy.

## Gate results

On 2026-12-01 the locked fixture passed the all-target licence, ban and source checks with the exceptions.
A second locked graph provided negative controls. The same configuration rejected the ISC licence of
`inotify 0.11.5`, the unrelated `base64 0.22.1/0.23.1` duplicate and the additional
`windows-sys 0.52.0` alongside the unskipped `0.61.2`.

## Advisory remedies

On 2026-12-01 the full fixture check exited 1 against RustSec database revision
`8b46c1ad6c00f8bf237b4b12a64652364eb3b2e8`. All six records classify the crate as unmaintained
and list no patched or unaffected version. The paths below were observed with
`cargo tree --target x86_64-unknown-linux-gnu -e normal -i <crate>`.

| Advisory          | Resolved crate         | Linux path and upstream remedy                                                                                                                    |
| ----------------- | ---------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------- |
| RUSTSEC-2026-0543 | chrono 0.4.45          | GPUI and its scheduler depend on chrono. Upstream users can migrate to jiff or time.                                                              |
| RUSTSEC-2026-0206 | rustybuzz 0.20.1       | GPUI uses usvg 0.46.0 for SVGs. Moving the SVG stack to a harfrust-based release removes rustybuzz.                                               |
| RUSTSEC-2026-0192 | ttf-parser 0.25.1      | GPUI imports it directly. Fontdb and rustybuzz also depend on it. Migrating each caller to skrifa would remove the parser.                        |
| RUSTSEC-2026-0371 | zbus_names 4.3.5       | GPUI Linux uses D-Bus through accessibility, desktop portals and the keyring. zbus 5 uses the standalone crate. zbus 6 provides the names module. |
| RUSTSEC-2026-0370 | zvariant 5.15.1        | zbus 5, the accessibility stack and oo7 still import zvariant. Migrate callers to zbus 6 wire types or zgvariant for GVariant.                    |
| RUSTSEC-2026-0372 | zvariant_derive 5.15.1 | zvariant imports this host procedural macro. zbus 6 supplies the replacement derive macros.                                                       |

The first five packages have normal Linux library consumers. The last executes during compilation.
Resolving the published `0.3.15` renderer pair with the same features removed rustybuzz and left five
advisory errors. That comparison tested dependency resolution only. Changing the Linux renderer pin would
also require a fresh licence and duplicate audit and renderer measurements.

The installed cargo-deny 0.20.2 parser accepted only `id` and `reason` for advisory-ID ignores.
A configuration probe using a nonexistent advisory ID rejected both `allow` and `expiry`.

**Inference.** A leaf upgrade within this lock cannot clear any of the six advisories.

**Owner decision, 2026-12-01.** Accept those six findings through 2026-12-31 UTC for the named crate
versions and audited dependency paths into the pinned GPUI pair. The repository lint runner verifies the
locked crates.io releases and parent edges before it accepts an upstream finding. A changed release or new
path requires review. Beginning 2027-01-01 UTC the same findings fail the runner. Raw cargo-deny continues
to report the RustSec records.

The same day, the Linux workspace resolved the approved pins. Raw cargo-deny failed on exactly those six
advisories and passed licences, bans and sources. The lint runner accepted all six audited paths. An isolated
copy of the two-root fixture exited 0 through the runner. Adding `inotify 0.11.5` and `windows-sys 0.52.0`
to that copy retained all six advisory decisions and changed the runner exit to 2 for the unrelated findings.

## References

- [Published GPUI manifest](https://docs.rs/crate/gpui-pre/0.3.14/source/Cargo.toml)
- [Published platform manifest](https://docs.rs/crate/gpui-pre-platform/0.3.14/source/Cargo.toml)
- [cargo-deny licence exceptions](https://embarkstudios.github.io/cargo-deny/checks/licenses/cfg.html)
- [cargo-deny duplicate version rules](https://embarkstudios.github.io/cargo-deny/checks/bans/cfg.html)
- [SPDX licence texts](https://spdx.org/licenses/)
- [Mozilla distribution guidance](https://www.mozilla.org/en-US/MPL/2.0/FAQ/)
- [RustSec advisory database at the inspected revision](https://github.com/RustSec/advisory-db/tree/8b46c1ad6c00f8bf237b4b12a64652364eb3b2e8/crates)
- [Published comparison manifest](https://docs.rs/crate/gpui-pre/0.3.15/source/Cargo.toml)
- [cargo-deny advisory scope and expiry](https://embarkstudios.github.io/cargo-deny/checks/advisories/cfg.html)
