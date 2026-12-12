---
description: How interface text is localised natively in Rust, from ICU message bundles through a build-time generator to typed keys rendered with ICU4X, and where negotiation, caches and platform player strings sit.
tags: [architecture, i18n]
---

# Localisation

Every interface string lives in one Rust crate, `packages/i18n` (`yaai-i18n`). The shipped path is native: no
JavaScript engine, no browser `Intl`, no TypeScript. The contract is [[specs/message-catalogue.spec]]; the survey
behind the choices is [[research/localisation]]; the coding rules are [[best-practices/i18n.rules]].

## Pipeline

```mermaid
flowchart LR
  C["messages/catalogue.json\nlocales + bundle owners"] --> B
  M["messages/&lt;bundle&gt;/&lt;locale&gt;.json\nICU MessageFormat 1"] --> B["build.rs\nformatjs_icu_messageformat_parser"]
  B -->|missing key, undeclared file,\nunsupported syntax| X["build error"]
  B --> G["OUT_DIR/catalogue.rs\nLocale, Bundle, Message, static trees"]
  G --> R["Message::render\nICU4X plurals, decimal, date"]
  F["Formatters\none entry per declared locale"] --> R
```

1. **Sources.** `messages/catalogue.json` declares the locales, default first (`en`, `fr-CA`, `pt-BR`), and each
   bundle with its owner: `core`, `tv` and `you-tube` (host), `vision` (theme), `sample` (plugin). Each bundle has one file
   per locale, `messages/<bundle>/<locale>.json`, holding `key: "ICU message"`, so an owner edits only its own files.
2. **Generation (build time).** `build.rs` reads the files and calls the pure generator in `build/generate.rs`. ICU
   syntax is parsed only by `formatjs_icu_messageformat_parser`, FormatJS's Rust parser, used as a crates.io
   build dependency rather than copied source. The generator refuses an incomplete, undeclared or unsupported
   catalogue and writes `catalogue.rs` into `OUT_DIR`: `Locale`, `Bundle`, the `Message` enum with typed arguments,
   and each message as a `static` tree per locale. The output is a build artefact, so it cannot drift from its source.
3. **Rendering (run time).** `Message::render(locale, &mut formatters)` finds the static tree for `(message, locale)`
   with an exhaustive `match` and walks it with ICU4X: `PluralRules` (cardinal and ordinal) for `plural` and
   `selectordinal`, `DecimalFormatter` for `number` and `#`, `DateTimeFormatter` for `date`.

## Typed keys

`sample.item-name` with `Title {number, number}` becomes `Message::SampleItemName { number: i64 }`. A misspelt key or
a missing argument is a compile error at the call site, and the parser's AST never reaches the shipped binary.
Locales agree on each message's arguments or the build fails, so one variant renders in every locale.
`Message::bundle()` names the owning bundle and `Bundle::owner()` its owner.

ICU `select` keys cannot contain `-`, so a select over a locale uses `Locale::selector()` (`en`, `fr_CA`, `pt_BR`).
`Locale::name_message()` returns `Message::CoreLanguageName` with that selector: each language's name in itself.

## Locale negotiation and fallback

`negotiate(tag)` runs once where a locale request enters (the platform locale at start, a saved setting): it matches
a declared locale by language and region, then by language (`fr-FR` gives `fr-CA`), and otherwise answers
`Negotiation::Undeclared(Locale::En)`. That is the only fallback. A declared locale must translate every key, which
the build enforces, so a screen never mixes languages. `Locale::next()` cycles `en`, `fr-CA`, `pt-BR` for the
interface-language setting, which shows the translated label and `name_message()` of the current locale.

## Caches and their invalidation

- **Formatter cache.** ICU4X formatters cost more to build than a render. `Formatters` keeps each locale's plural
  rules and number formatter after its first render, and one date formatter per length used. It holds at most one
  entry per declared locale, needs no invalidation (locale data is compiled in), and is owned by the composition
  root and passed in.
- **Rendered strings.** The crate caches no rendered text. A view that keeps rendered strings keys them by
  `(Message, Locale)`, so a locale change never returns stale text; when the active locale changes it drops the
  entries of the old locale. Message text changes only with a new build, so there is no runtime invalidation of
  catalogue content.
- In the Elm architecture ([[architecture/tea]]) the model holds the active `Locale`; changing language is a message
  that updates it, and every view renders again with the new locale. No global locale exists.

## Native shells and platform players

Playback uses Media3 `SurfaceView` on Android and `AVPlayerLayer` on Apple, with yaai.os controls composited above
([[architecture/platforms]]), so every control label comes from this catalogue. Strings the operating system draws
itself (permission dialogs, system media notifications, caption-style menus and native
Apple TV controls) follow the app's language. Each shell therefore sets its app locale to the negotiated `Locale` and
declares exactly the catalogue's locales: per-app language on Android, `CFBundleLocalizations` on Apple. Titles and
descriptions shown by the system are content, in the content's own language (`BP-I18N-012`).

For Android system views the build renders the typed TV messages once per locale. The Android resource compiler receives quoted text with positional slots for runtime values. Keep format arguments in the typed Rust templates, where catalogue coverage checks them. The generated language list supplies resource selection and the system locale declaration. Keep purely geometric spacing in the theme.

## Where it sits

- `yaai-i18n` depends on ICU4X only at run time; it knows no screen, theme or plugin types. Callers pass `Message`
  values.
- Themes keep their own design systems; their names and modes live in their own bundles (`vision`).
- Plugins contribute strings under their plugin id. Until plugins ship their own catalogues, this crate holds every
  bundle, and each bundle's files belong to its owner.

## Licences

`formatjs_icu_messageformat_parser` and `formatjs_icu_skeleton_parser` are MIT and are build dependencies only. ICU4X
crates and their compiled data are Unicode-3.0. Both are in the workspace `cargo deny` allow-list, and
`cargo deny check licenses` passes with the crate in the workspace.

## Covers

- `packages/i18n/` the catalogue crate
