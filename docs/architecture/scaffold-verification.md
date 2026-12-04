---
description: What the architecture scaffold demonstrates, how to verify it and which decisions still need acceptance.
tags: [architecture, verification]
---

# Architecture scaffold handoff

The Native app composition root hosts the approved sample library, two bundled theme programs and the same three plugin contributions. Use `pnpm --filter @yaai/native build`, then `target/release/yaai-native --theme hearth` or `--theme orbit`. Use `bin/gallery check` to enumerate cases or `bin/gallery open hearth` to look at them. Directions, OK and Back operate the household UI. The shared implementation contracts and extension routes start in [[architecture/extend]].

## Decisions fixed by the owner

- **INV-UI-001**. Shells, themes, screens, subviews, components and native UI represent state as plain data. Only pure update changes it. Input and external events arrive as messages, view projects the model and commands describe effects.
- **INV-UI-002**. Shared behaviours and control primitives carry no look, text or renderer. Theme components compose primitives. Screens compose components.
- **INV-UI-003**. Each theme owns an independent three-tier token set. Components consume semantic purposes, including component knobs backed by semantic tokens. Misuse fails a check.
- **INV-UI-004**. Before reporting a UI change done, review it against the UI, state, tokens, motion, accessibility, navigation, forms and assets rules.
- **INV-UI-005**. Use classic ICU MessageFormat catalogues for text in core, plugins, themes, accessible names and native surfaces.
- **INV-UI-006**. Commands start I/O and expensive work off the UI thread. Only bounded message handling and visible rendering belong on it.
- **INV-UI-007**. Four directions move focus, OK activates and Back dismisses or returns. No task requires a pointer, Menu, long press or additional keys.
- **INV-LAYERS-001**. UI reaches services only by commands. Services receive adapters and repositories by injection. Adapters own external systems and repositories own data access. Neither imports UI. The composition root wires the implementations.
- **INV-PLAYBACK-001**. Never request or accept subtitle burn-in. Offer text tracks rendered by the native player. Exclude image-based tracks, bitmap rendering and OCR.
- **INV-PLAYBACK-002**. Buffer the whole media, whatever its kind or source, within the free disk space. The progress bar shows how far the buffer reaches.
- **INV-STRUCTURE-002**. A platform shell may use Kotlin, Swift or C# as required by its OS, solely to start Rust and host native surfaces.
- **INV-DOCS-006**. List the public references supplied by the owner. Sources the owner marks private are never named, quoted or linked anywhere in the repository, including references, briefs, comments and commit messages.

The owner chose _plugin_, approved bundled activation and accepted a shared logical contribution with a separate flow per theme. Hearth enters the library directly. Orbit opens its rail and uses OK to enter. The owner selected SmartTwitchTV and SmartTube as design references for independent future source implementations. The registered locales are English, Canadian French and Brazilian Portuguese. See [[adr/0015-bundle-plugins.adr]], [[adr/0016-semantic-screen-contract.adr]] and [[adr/0021-service-stream-references.adr]].

## Implementation and review evidence

| Boundary                | What was exercised                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             |
| ----------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| UI and effects          | Pure update accepts or refuses typed change proposals. Reducers own selection and focus separately. The command runner bounds work, catches panics, orders writes and settles each task once. Cancellation races the worker's atomic commit claim. The regression test reproduced a false rollback when that claim was replaced with a read. See [[architecture/async]] and [[specs/example-service.spec]].                                                                                                                                                                                                                                                                    |
| GPUI                    | Input listeners dispatch messages. Independently cached sibling regions project the shell, virtual collection and focus. The first nested implementation rendered the collection four times for four focus moves. The sibling boundaries reduced this to zero. Exclusive model updates avoided 32,768,000 bytes of copying across 1,000 moves in the allocation control. See [[architecture/tea]], [[research/allocation]] and [[research/sample-library-performance]].                                                                                                                                                                                                        |
| Behaviour ports         | Roving focus and single selection reproduce UI SDK beta.23 at revision 941398ec. Controlled proposals carry reasons, and only the host update accepts them. The listbox composes both with named accessible parts. Each has a headless test and runnable example. See [[architecture/ui-construction]], [[specs/roving-focus.spec]], [[specs/selection.spec]] and [[specs/listbox.spec]].                                                                                                                                                                                                                                                                                      |
| Theme design systems    | Primitive, semantic and component token types carry theme identity and value kind. Raw constructors require a private owner key. A mode replaces paired semantic roles. The two themes use different palettes, names and components. Compile-fail and source fixtures cover tier violations, forbidden props, raw appearance and foreign dependencies. The gallery enumerates 144 variant, state, selection, mode and locale combinations. See [[specs/token-machinery.spec]], [[specs/architecture-checks.spec]] and [[tooling/gallery.tool]].                                                                                                                                |
| Translation             | FormatJS parses classic ICU at build time and generates typed message arguments. ICU4X formats numbers, dates, cardinal and ordinal plurals. Tests cover plural and select categories, invalid syntax, missing keys, argument mismatches, locale fallback and all three declared locales. Window titles changed by remote action without restarting. See [[specs/message-catalogue.spec]].                                                                                                                                                                                                                                                                                     |
| Rules for visual review | Emil informed interrupted motion and immediate feedback on repeated directions. Frontend Design informed type hierarchy around requested content. Impeccable informed adaptive layouts, translation expansion and interrupted states. UI UX Pro Max informed semantic roles, paired states and gallery coverage. Owner-supplied tier and change procedures became theme-local Rust rules. Hover maps to directional focus, breakpoints to size and distance, and CSS values to typed GPUI projections. Browser compositor hints, Tailwind generators and marketing layouts were excluded. The local review rubric uses these rules directly. See [[research/ui-rule-sources]]. |
| Playback                | The player seam validates the full plan before opening. Native players expose text tracks and actual output observations. A media server can prepare a separate text resource. Bitmap cues and burn-in are rejected. Moonfin and Swiftfin exposed the importance of surface choice for HDR. Silo and Media3 clients demonstrated capability-driven playback selection. Reference approaches, licences and unanswered questions are recorded per client in [[research/video-playback]] and [[research/media-sources]].                                                                                                                                                          |
| Playback spikes         | Linux X11 composited an interactive transparent GPUI control over a native LibVLC clip. Only the 96×96 control region changed. Android TV's API 36 emulator returned to the launcher twice during Vulkan startup before remote input or video could be verified. No physical display or receiver was measured. See [[research/platform-spikes]] and [[specs/player.spec]].                                                                                                                                                                                                                                                                                                     |
| Dependency policy       | The measured GPUI pair is pinned to 0.3.14. Its 15 licence exceptions and 29 duplicate skips cover exact releases. Repository lint additionally accepts six approved unmaintained advisories only for the audited paths through 2026-12-31 UTC. Raw cargo-deny reports them independently. See [[research/renderer-dependencies]].                                                                                                                                                                                                                                                                                                                                             |

## Rendering limits

The Linux sample-library window showed 12 of 10,000 logical titles with 37 live elements at 1080p and 4K. At 4K, p95 input-to-presentation was 14.613 ms for an in-viewport focus move and 14.618 ms for a scroll. Each 24-input phase had zero missed eligible refreshes. In the separate flat-colour benchmark, 529 live elements met the workstation budget. The two fixtures measure different workloads. Timing, device, exclusions and reproduction commands are in [[research/sample-library-performance]] and [[research/rendering-performance]].

## Final verification on 2026-12-01

The final matched workstation run used `YAAI_RENDER_LAB=1 pnpm test`. All four compositor sessions passed validation on their first attempt. Each phase comprised 24 real remote inputs. Across all four sessions the 96 in-viewport focus moves rebuilt the indicator 96 times and the collection zero times.

| Output    | Logical rows shown | Emitted live elements | Focus p95 (ms) | Scroll p95 (ms) | Missed eligible refreshes |
| --------- | -----------------: | --------------------: | -------------: | --------------: | ------------------------: |
| 800x480   |                  7 |                    27 |         14.640 |          14.641 |                         0 |
| 1280x720  |                 12 |                    37 |         14.641 |          14.640 |                         0 |
| 1920x1080 |                 12 |                    37 |         14.642 |          14.639 |                         0 |
| 3840x2160 |                 12 |                    37 |         14.640 |          14.640 |                         0 |

The frozen pnpm install, formatter and formatting check, Rust formatting, strict workspace Clippy, workspace Rust tests (183 passed), typecheck, pnpm lint, direct bin/lint, doc-links, Linux release build and 144-case gallery check passed. All 28 Turbo test tasks and nine repository hook tests passed. The optional lab workflow and main workflow passed actionlint locally. GitHub-hosted runs and a remote lab runner were outside this verification.

On Linux, AT-SPI reported logical focus after Down and activated and selected a title. French and Brazilian Portuguese appeared without restarting. The UI review exercised both theme routes, all 72 gallery positions per theme, portrait at 390 × 844 and ultrawide at 3440 × 1440. The portrait reflow kept the French setting in two whole-word lines. English, Canadian French and Brazilian Portuguese also compiled for x86_64 Android. The native TV UI remains a proposal.

## Proposals awaiting acceptance

- [[adr/0017-version-capabilities.adr]] proposes SemVer releases with independently versioned capability families.
- [[adr/0018-sqlite-query-builder.adr]] proposes Diesel's schema-typed builder on a dedicated SQLite worker. The example exercises the repository seam in memory.
- [[adr/0019-gpui-renderer.adr]] proposes the measured Linux GPUI pin. Iced remains an alternative. The matched 3,528-element dashboard recorded 31.912 ms GPUI and 18.052 ms Iced p95 input-to-presentation.
- [[adr/0020-native-android-tv.adr]] proposes a native Android TV renderer over the shared Rust TEA models and behaviours. Implementation requires owner acceptance of the shell-language amendment.

Before distributing service playback, establish provider and store permission for the selected approaches. Retest on a matching-ABI or physical TV and verify native Wayland video, Dolby Vision profile/container combinations, HDR10/HDR10+ and receiver audio with subtitles and controls. The delivery and hardware matrix is in [[specs/player.spec]]. Hosted Ubuntu cold-build duration requires a hosted run.

## Changed files and entry points

Use `git diff --name-status 3b79771..HEAD` for the exact file inventory from the pre-scaffold commit. The main executable is in `apps/native`. Start at [[architecture/extend]] for the corresponding Rust workspaces and authoring routes. [[specs/SKILL]] indexes the executable contracts, [[research/SKILL]] indexes the primary-source comparisons, and [[tooling/SKILL]] indexes the gallery and benchmark.

The fresh-reader pass found the adapter and theme routes and identified one ambiguity about where to record a new theme's navigation. Each theme now has an indexed flow spec. The contribution guide distinguishes catalogue messages from TEA messages and external adapters from renderer adapters. The UI review also reproduced a cancellation race, a nested-cache regression and a setting-label concatenation. Their fixes are covered by the command-runner regression, product capture and typed catalogue tests.

## Superseded pages

The current page and its dated archive are paired below. The archive frontmatter identifies the superseding commit.

| Current page                                   | Archived text                                                      |
| ---------------------------------------------- | ------------------------------------------------------------------ |
| `docs/glossary.md`                             | `docs/.old/glossary.2026-12-01.old.md`                             |
| `docs/architecture/open-decisions.md`          | `docs/architecture/.old/open-decisions.2026-12-01.old.md`          |
| `docs/best-practices/SKILL.md`                 | `docs/best-practices/.old/SKILL.2026-12-01.old.md`                 |
| `docs/best-practices/accessibility.rules.md`   | `docs/best-practices/.old/accessibility.rules.2026-12-01.old.md`   |
| `docs/best-practices/assets.rules.md`          | `docs/best-practices/.old/assets.rules.2026-12-01.old.md`          |
| `docs/best-practices/data-boundaries.rules.md` | `docs/best-practices/.old/data-boundaries.rules.2026-12-01.old.md` |
| `docs/best-practices/data-store.rules.md`      | `docs/best-practices/.old/data-store.rules.2026-12-01.old.md`      |
| `docs/best-practices/design-tokens.rules.md`   | `docs/best-practices/.old/design-tokens.rules.2026-12-01.old.md`   |
| `docs/best-practices/forms.rules.md`           | `docs/best-practices/.old/forms.rules.2026-12-01.old.md`           |
| `docs/best-practices/i18n.rules.md`            | `docs/best-practices/.old/i18n.rules.2026-12-01.old.md`            |
| `docs/best-practices/motion.rules.md`          | `docs/best-practices/.old/motion.rules.2026-12-01.old.md`          |
| `docs/best-practices/navigation.rules.md`      | `docs/best-practices/.old/navigation.rules.2026-12-01.old.md`      |
| `docs/best-practices/performance.rules.md`     | `docs/best-practices/.old/performance.rules.2026-12-01.old.md`     |
| `docs/best-practices/ui-state.rules.md`        | `docs/best-practices/.old/ui-state.rules.2026-12-01.old.md`        |
| `docs/best-practices/ui.rules.md`              | `docs/best-practices/.old/ui.rules.2026-12-01.old.md`              |
| `docs/invariants/docs.invariants.md`           | `docs/invariants/.old/docs.invariants.2026-12-01.old.md`           |
| `docs/invariants/structure.invariants.md`      | `docs/invariants/.old/structure.invariants.2026-12-01.old.md`      |
| `docs/product/SKILL.md`                        | `docs/product/.old/SKILL.2026-12-01.old.md`                        |
| `docs/product/vision.md`                       | `docs/product/.old/vision.2026-12-01.old.md`                       |
| `docs/repo/ci.md`                              | `docs/repo/.old/ci.2026-12-01.old.md`                              |
| `docs/repo/documentation.md`                   | `docs/repo/.old/documentation.2026-12-01.old.md`                   |
| `docs/repo/lint-rules.md`                      | `docs/repo/.old/lint-rules.2026-12-01.old.md`                      |
| `docs/repo/structure.md`                       | `docs/repo/.old/structure.2026-12-01.old.md`                       |
| `docs/screens/SKILL.md`                        | `docs/screens/.old/SKILL.2026-12-01.old.md`                        |
| `docs/screens/_template.screen.md`             | `docs/screens/.old/_template.screen.2026-12-01.old.md`             |
| `docs/screens/sample-library.screen.md`        | `docs/screens/.old/sample-library.screen.2026-12-01.old.md`        |
| `docs/specs/SKILL.md`                          | `docs/specs/.old/SKILL.2026-12-01.old.md`                          |
| `docs/repo/commits.md`                         | `docs/repo/.old/commits.2026-12-01.old.md`                         |
