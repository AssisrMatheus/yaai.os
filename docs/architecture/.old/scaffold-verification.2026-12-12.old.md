---
description: Earlier sample routes before theme retirement.
tags: [old, theme]
superseded_by: '[[architecture/scaffold-verification]]'
commit: 3156706
---

# Earlier sample routes

The Native app composition root hosts the approved sample library, two bundled theme programs and the same three plugin contributions. Use `pnpm --filter @yaai/native build`, then `target/release/yaai-native --theme hearth` or `--theme orbit`. Use `bin/gallery check` to enumerate cases or `bin/gallery open hearth` to look at them. Directions, OK and Back operate the household UI. The shared implementation contracts and extension routes start in [[architecture/extend]].

The owner chose _plugin_, approved bundled activation and accepted a shared logical contribution with a separate flow per theme. Hearth enters the library directly. Orbit opens its rail and uses OK to enter. The owner selected SmartTwitchTV and SmartTube as design references for independent future source implementations. The registered locales are English, Canadian French and Brazilian Portuguese. See [[adr/0015-bundle-plugins.adr]], [[adr/0016-semantic-screen-contract.adr]] and [[adr/0021-service-stream-references.adr]].

| Theme design systems | Primitive, semantic and component token types carry theme identity and value kind. Raw constructors require a private owner key. A mode replaces paired semantic roles. The two themes use different palettes, names and components. Compile-fail and source fixtures cover tier violations, forbidden props, raw appearance and foreign dependencies. The gallery enumerates 144 variant, state, selection, mode and locale combinations. See [[specs/token-machinery.spec]], [[specs/architecture-checks.spec]] and [[tooling/gallery.tool]]. |
