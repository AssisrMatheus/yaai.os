---
description: What the native message catalogue must do; the checkable rules of its bundles, build-time generator, typed Rust keys, locale negotiation, ICU4X rendering and caches.
tags: [specs, i18n, old]
superseded_by: '[[specs/message-catalogue.spec]]'
commit: 3156706
---

# Message catalogue

`packages/i18n` (`yaai-i18n`) holds every interface string of yaai.os and renders it natively in Rust; nothing in the
shipped path runs JavaScript or reads a browser `Intl`. Messages are ICU MessageFormat 1 in JSON bundles; the build
parses them with FormatJS's Rust parser and generates typed Rust, and the runtime walks the generated tree with
ICU4X. Design: [[architecture/localisation]]. Survey: [[research/localisation]]. Cross-cutting rules:
[[best-practices/i18n.rules]].

## Rules

### Locales

- `messages/catalogue.json` holds the one ordered list of declared locales; its first entry is the default
  (`BP-I18N-002`). The declared locales are `en`, `fr-CA` and `pt-BR`, and `en` is the default.
- The build generates `Locale` with one variant per declared locale (`En`, `FrCa`, `PtBr`), `Locale::ALL` in list
  order, `Locale::DEFAULT`, `tag()` returning the BCP 47 tag, `selector()` returning the tag with `-` as `_` for ICU
  `select` keys, and `next()` cycling through `ALL` and back to the first.
- `Locale::name_message()` is `Message::CoreLanguageName` selecting on `selector()`; it renders each locale's own
  name (`English`, `Français (Canada)`, `Português (Brasil)`).
- `negotiate(tag)` parses a BCP 47 tag once, where the request enters (`BP-I18N-003`). It returns
  `Negotiation::Declared` for a declared locale matched by language and region, then by language alone, and
  `Negotiation::Undeclared(Locale::En)` for any other well-formed tag; a malformed tag is an `InvalidLocaleTag`
  error. It never panics.
- Fallback to the default happens only in `negotiate`, and only for an undeclared language (`BP-I18N-021`). A
  declared locale is never rendered from another locale's text.

- Compose the shell’s theme, mode and interface-language setting labels as complete ICU messages with typed name arguments. Preformat these and the native window titles once per shipped locale before rendering. The active locale and component state select a cached value.

### Bundles

- `messages/catalogue.json` declares each bundle and its owner: `host`, `theme` or `plugin`. The bundles are `core`
  (host), `hearth` and `orbit` (themes) and `sample` (plugin, named by its plugin id). The standalone YouTube screen uses the host-owned `you-tube` bundle.
- Each bundle has one file per declared locale, `messages/<bundle>/<locale>.json`, holding an object of
  `key: "message"`; its keys are addressed as `bundle.key`. An owner changes only its own bundle's files.
- The build generates `Bundle` (one variant per bundle, `ALL`, `name()`, `owner()` returning `Owner`) and
  `Message::bundle()`; every key's prefix is its bundle's name.

### Generation

- `build.rs` parses every message with `formatjs_icu_messageformat_parser` (requiring an `other` case) and nothing
  else; the crate contains no ICU grammar of its own and vendors no parser source (`BP-I18N-019`).
- The build fails, naming the bundle, locale and key, when a bundle lacks a file for a declared locale, a file names
  an undeclared bundle or locale, a declared locale lacks a key the default locale defines or defines one it lacks
  (`BP-I18N-020`), a message does not parse, a message uses a construct the renderer does not render (`time`, tags,
  number styles or skeletons, date styles other than `short`, `medium` and `long`), an argument has two kinds, or a
  locale takes different arguments from the default.
- Each key becomes one `Message` variant (`sample.item-name` → `SampleItemName`) whose fields are its arguments:
  `i64` for `number`, `plural` and `selectordinal`, `Date<Iso>` for `date`, `&str` for a plain or `select` argument
  (`BP-I18N-009`). `Message::KEYS` lists every `bundle.key` in order.
- Generation is deterministic: the same sources produce byte-identical Rust.

### Rendering

- `Message::render(locale, formatters)` renders one message in exactly one locale (`BP-I18N-005`).
- A `plural` or `selectordinal` case is chosen by an exact `=n` match on the argument, then by the ICU4X cardinal or
  ordinal category of the argument minus `offset`, then `other`; `#` prints the argument minus `offset` with the
  locale's number formatter (`BP-I18N-006`).
- A `select` renders the case named by its argument, or `other`.
- `number` arguments and `#` use ICU4X `DecimalFormatter`; `date` arguments use ICU4X `DateTimeFormatter` with a
  year-month-day field set at the message's length (`BP-I18N-010`).
- Text arguments are inserted verbatim; no message produces markup (`BP-I18N-008`).
- An overflowing plural offset or unloadable locale data is a `RenderError`; rendering never panics.

### Locale cache

- `Formatters` builds a locale's plural rules and number formatter on its first render and each date formatter on
  first use of its length, then reuses them. It holds at most one entry per declared locale, is owned by its caller,
  and needs no invalidation because locale data is compiled in; the crate keeps no global state (`BP-I18N-022`).
- The crate caches no rendered text. A caller that caches rendered strings keys them by message and locale and drops
  the old locale's entries when the active locale changes, so a locale switch never shows stale text. Message text
  changes only with a new build.

### Platform strings

- Every control label of the native shells comes from this catalogue. A shell sets its app locale to the negotiated
  `Locale` and declares exactly the catalogue's locales, so strings the operating system draws (Media3 and AVKit
  system surfaces, notifications, permission dialogs) appear in the same language.

### Translation completeness

- Every key renders non-empty in every declared locale, and the catalogue tests' sample covers `Message::KEYS`.
- A non-default locale's text equals the default locale's text only for a key listed as an intended cognate in the
  catalogue tests, so an untranslated copy fails the tests (`BP-I18N-023`).

### Accepted couplings

- The generator depends on `formatjs_icu_messageformat_parser`'s `MessageFormatElement` tree and its rule that `select`
  keys hold no `-`; the runtime depends on ICU4X 2 compiled data (`BP-MOD-016`).

## Covers

- `packages/i18n/` the catalogue crate: manifest, bundles, generator, runtime and tests

## References

- [ICU MessageFormat user guide](https://unicode-org.github.io/icu/userguide/format_parse/messages/)
- [ICU4X](https://github.com/unicode-org/icu4x)
- [formatjs_icu_messageformat_parser](https://crates.io/crates/formatjs_icu_messageformat_parser)
