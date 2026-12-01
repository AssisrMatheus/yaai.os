---
description: Research notes on localising a native Rust interface; ICU MessageFormat, CLDR plural rules, ICU4X, the Rust MessageFormat parsers surveyed and their licences.
tags: [research, i18n]
---

# Localisation research

Research only: the decisions are in [[architecture/localisation]] and [[specs/message-catalogue.spec]]. Sources were
read on 2026-12-01 unless a line says otherwise. A line starting with **Inference** is a reading of the evidence,
not a statement by the source.

## Constraints from the product

- The interface is native Rust with no JavaScript runtime in the shipped path, so browser `Intl` and JavaScript
  message libraries can only run at build time, if at all.
- The declared locales are English (`en`), Canadian French (`fr-CA`) and Brazilian Portuguese (`pt-BR`), with English
  as the fallback for anything undeclared.
- Rules in [[best-practices/i18n.rules]] require message keys for all copy, plural and selection in the message, and
  locale-aware number and date formatting.

## Message syntax

ICU MessageFormat 1 is the de-facto message syntax: placeholders `{name}`, `{n, number}`, `{d, date, long}`, cardinal
`{n, plural, one {# item} other {# items}}`, ordinal `selectordinal`, and `select`. `#` inside a plural prints the
count minus any `offset:`. Source: ICU user guide, _Formatting Messages_
(<https://unicode-org.github.io/icu/userguide/format_parse/messages/>).

Plural categories (`zero`, `one`, `two`, `few`, `many`, `other`) come from CLDR plural rules, per language and
separately for cardinals and ordinals. Source: CLDR _Language Plural Rules_
(<https://www.unicode.org/cldr/charts/47/supplemental/language_plural_rules.html>). French and Portuguese both use
`one` for 0 and 1 in cardinals, unlike English (same source).

MessageFormat 2 is a newer Unicode syntax with its own Rust crates (`mf2`, `mf2-syntax`, `ox_mf2_parser`, seen on
crates.io). **Inference:** MF1 is what translators and translation tools read today, and every MF2 crate found is at
an early version, so MF1 is the lower-risk choice now.

## Locale data in Rust: ICU4X

ICU4X is the Unicode Consortium's Rust implementation of ICU. Version 2.4 provides `icu_plurals` (cardinal and
ordinal `PluralRules`), `icu_decimal` (`DecimalFormatter`), `icu_datetime` (`DateTimeFormatter` with field sets such
as `YMD`) and `icu_locale_core` (BCP 47 parsing), each with a `compiled_data` feature that embeds CLDR data in the
binary. Licence Unicode-3.0. Source: ICU4X repository (<https://github.com/unicode-org/icu4x>) and the crates'
manifests, version 2.4.0.

Checked by running it on 2026-12-01: French `DecimalFormatter` groups `1234567` with narrow no-break spaces, the
long French date of 2026-12-01 is "1 décembre 2026", and English ordinal rules give `two` for 2.

**Inference:** ICU4X covers every runtime formatting need of the catalogue, natively and with no system ICU, which
also keeps the shipped code portable to non-Unix hosts.

## Parsing MF1 in Rust

ICU4X has no MessageFormat parser. Crates found on crates.io on 2026-12-01:

| Crate                               | Version | Licence | Notes                                                                    |
| ----------------------------------- | ------- | ------- | ------------------------------------------------------------------------ |
| `formatjs_icu_messageformat_parser` | 2.0.2   | MIT     | Published from the FormatJS repository; typed `MessageFormatElement` AST |
| `swc_icu_messageformat_parser`      | 45.0.0  | —       | Part of the SWC toolchain; not checked further                           |
| `mf1-parser`, `mf1`                 | 0.1.x   | —       | Early versions; not checked further                                      |
| `icu-messageformat-parser`          | 0.0.2   | —       | Early version; not checked further                                       |

`formatjs_icu_messageformat_parser` exposes `Parser::new(message, ParserOptions).parse()` returning
`Vec<MessageFormatElement>`, with `Plural` elements carrying `offset` and `plural_type` (cardinal or ordinal) and an
option `requires_other_clause`. Its dependency `formatjs_icu_skeleton_parser` is also MIT. Source: the crate's
manifest and `types.rs`, version 2.0.2.

**Inference:** using it at build time only gives the FormatJS grammar without shipping a parser or writing one.

Checked by running it on 2026-12-01: the parser rejects `-` inside a `select` key (`fr-CA {...}` fails with
`ExpectSelectArgumentSelectorFragment`) and accepts `fr_CA`. **Inference:** a select over locales needs keys derived
from the tag, not the tag itself.

## Licences

| Component                                                           | Licence     | Use        |
| ------------------------------------------------------------------- | ----------- | ---------- |
| `formatjs_icu_messageformat_parser`, `formatjs_icu_skeleton_parser` | MIT         | Build only |
| ICU4X crates and compiled data                                      | Unicode-3.0 | Shipped    |

Both are in the workspace `cargo deny` allow-list (`packages/lints/cargo-deny.toml`).

## Platform verification

On 2026-12-01 the native Linux renderer switched all three locales by message. The catalogue also passed `cargo check --locked -p yaai-i18n --target x86_64-linux-android`. This cross-check covers Rust target compilation. Android Activity startup, platform resources and physical TV text rendering require separate tests.

## Open questions

- Right-to-left layout is out of scope while no declared locale is right-to-left (`BP-I18N-018`).
- Who reviews translations, and how a plugin ships its own catalogue, are process decisions for the owner.

## References

- [ICU MessageFormat user guide](https://unicode-org.github.io/icu/userguide/format_parse/messages/)
- [CLDR language plural rules](https://www.unicode.org/cldr/charts/47/supplemental/language_plural_rules.html)
- [ICU4X](https://github.com/unicode-org/icu4x)
- [formatjs_icu_messageformat_parser](https://crates.io/crates/formatjs_icu_messageformat_parser)
