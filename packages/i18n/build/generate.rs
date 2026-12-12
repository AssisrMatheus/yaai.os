//! Turns validated ICU `MessageFormat` sources into the typed Rust catalogue.
//!
//! Pure: text in, Rust source or a typed error out; `build.rs` does the file I/O. ICU syntax is parsed only by
//! `formatjs_icu_messageformat_parser`; this module checks the parsed tree and writes Rust.
//! spec: docs/specs/message-catalogue.spec.md#generation

use std::collections::BTreeMap;
use std::fmt::{self, Write as _};

use formatjs_icu_messageformat_parser::types::{
    DateTimeSkeletonOrStyle, PluralElement, PluralType, SelectElement, ValidPluralRule,
};
use formatjs_icu_messageformat_parser::{MessageFormatElement, Parser, ParserOptions};
use serde_json::Value as Json;

/// Rust keywords an argument name may not take, because it becomes a field name.
const RUST_KEYWORDS: &[&str] = &[
    "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
    "false", "fn", "for", "gen", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut",
    "pub", "ref", "return", "self", "static", "struct", "super", "trait", "true", "type", "unsafe",
    "use", "where", "while", "yield",
];

/// The owners a bundle may declare, with their `Owner` variants.
const OWNERS: &[(&str, &str)] = &[("host", "Host"), ("theme", "Theme"), ("plugin", "Plugin")];

/// Why the catalogue cannot be generated; each variant names what to fix.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum GenerateError {
    /// `catalogue.json` does not declare valid locales and bundle owners.
    Manifest(String),
    /// A declared bundle has no source for a declared locale.
    MissingSource {
        /// The bundle without the source.
        bundle: String,
        /// The declared locale without a source.
        locale: String,
    },
    /// A source names a bundle or locale the manifest does not declare.
    Undeclared {
        /// The bundle of the source.
        bundle: String,
        /// The locale of the source.
        locale: String,
    },
    /// A message source is not an object of strings.
    Shape {
        /// The `bundle/locale` source that is malformed.
        source: String,
        /// What is wrong and where.
        detail: String,
    },
    /// A declared locale lacks a key the default locale defines.
    MissingKey {
        /// The declared locale missing the key.
        locale: String,
        /// The `bundle.key` it lacks.
        key: String,
    },
    /// A locale defines a key the default locale lacks.
    ExtraKey {
        /// The locale with the extra key.
        locale: String,
        /// The `bundle.key` the default locale lacks.
        key: String,
    },
    /// A message is not valid ICU `MessageFormat`.
    Parse {
        /// The locale of the message.
        locale: String,
        /// The `bundle.key` of the message.
        key: String,
        /// The parser's diagnosis.
        detail: String,
    },
    /// A message uses ICU syntax the catalogue does not render.
    Unsupported {
        /// The locale of the message.
        locale: String,
        /// The `bundle.key` of the message.
        key: String,
        /// The construct and the supported alternative.
        detail: String,
    },
    /// An argument has two kinds, or locales disagree on a message's arguments.
    Arguments {
        /// The locale of the message.
        locale: String,
        /// The `bundle.key` of the message.
        key: String,
        /// The conflicting argument.
        detail: String,
    },
    /// A bundle, key or argument name cannot become a Rust identifier.
    Name(String),
    /// Formatting the generated source into its in-memory buffer failed.
    Emit,
}

impl fmt::Display for GenerateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Manifest(detail) => write!(f, "messages/catalogue.json: {detail}"),
            Self::MissingSource { bundle, locale } => write!(
                f,
                "messages/{bundle}/{locale}.json is missing; every bundle translates every declared locale"
            ),
            Self::Undeclared { bundle, locale } => write!(
                f,
                "messages/{bundle}/{locale}.json is not declared; add the bundle or locale to catalogue.json"
            ),
            Self::Shape { source, detail } => write!(f, "messages/{source}.json: {detail}"),
            Self::MissingKey { locale, key } => write!(
                f,
                "{locale} lacks {key}; a declared locale must translate every key"
            ),
            Self::ExtraKey { locale, key } => write!(
                f,
                "{locale} defines {key}, which the default locale lacks; add it there first"
            ),
            Self::Parse {
                locale,
                key,
                detail,
            } => write!(f, "{locale} {key}: not ICU MessageFormat: {detail}"),
            Self::Unsupported {
                locale,
                key,
                detail,
            }
            | Self::Arguments {
                locale,
                key,
                detail,
            } => write!(f, "{locale} {key}: {detail}"),
            Self::Name(detail) => write!(f, "{detail}"),
            Self::Emit => write!(f, "writing the generated Rust into memory failed"),
        }
    }
}

impl std::error::Error for GenerateError {}

impl From<fmt::Error> for GenerateError {
    fn from(_: fmt::Error) -> Self {
        Self::Emit
    }
}

/// One message file: the bundle and locale it translates, and its JSON text.
#[derive(Debug)]
pub(crate) struct Source {
    /// The bundle, as declared in `catalogue.json`.
    pub(crate) bundle: String,
    /// The locale tag.
    pub(crate) locale: String,
    /// The file's JSON text.
    pub(crate) text: String,
}

/// What `catalogue.json` declares: locales, default first, and each bundle's owner variant.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Manifest {
    /// Declared locale tags, default first.
    pub(crate) locales: Vec<String>,
    /// Bundle name to `Owner` variant, sorted.
    pub(crate) bundles: BTreeMap<String, &'static str>,
}

/// The kind of value an argument takes, which fixes its Rust type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ArgKind {
    /// Text, for a plain or `select` argument.
    Text,
    /// An integer, for `number`, `plural` and `selectordinal`.
    Number,
    /// A calendar date, for `date`.
    Date,
}

impl ArgKind {
    /// The Rust type of a message field of this kind.
    const fn rust_type(self) -> &'static str {
        match self {
            Self::Text => "&'a str",
            Self::Number => "i64",
            Self::Date => "icu_calendar::Date<icu_calendar::Iso>",
        }
    }

    /// The dereference a bound field needs: none for text, which coerces, and `*` for copied values.
    const fn deref(self) -> &'static str {
        match self {
            Self::Text => "",
            Self::Number | Self::Date => "*",
        }
    }

    /// The `Value` constructor that carries a field of this kind.
    const fn value(self) -> &'static str {
        match self {
            Self::Text => "Text",
            Self::Number => "Number",
            Self::Date => "Date",
        }
    }
}

/// One node of a checked message, before it is written as Rust.
#[derive(Debug)]
enum Ir {
    /// Text copied as is.
    Literal(String),
    /// A text argument.
    Text(String),
    /// An integer argument formatted for the locale.
    Number(String),
    /// A date argument and the `YMD` constructor (`short`, `medium` or `long`) to format it with.
    Date(String, &'static str),
    /// A `select` over a text argument.
    Select {
        /// The argument selected on.
        arg: String,
        /// Each named case.
        cases: Vec<(String, Vec<Ir>)>,
        /// The required `other` case.
        other: Vec<Ir>,
    },
    /// A `plural` or `selectordinal` over an integer argument.
    Plural {
        /// The argument counted.
        arg: String,
        /// Whether this is `selectordinal`.
        ordinal: bool,
        /// The `offset:` subtracted before choosing a category.
        offset: i64,
        /// Each `=n` case.
        exact: Vec<(i64, Vec<Ir>)>,
        /// Each CLDR category case, as its `PluralCategory` variant.
        cases: Vec<(&'static str, Vec<Ir>)>,
        /// The required `other` case.
        other: Vec<Ir>,
    },
    /// The `#` of the enclosing plural.
    Pound,
}

/// One checked message of one locale.
#[derive(Debug)]
struct Checked {
    /// The message nodes.
    nodes: Vec<Ir>,
    /// Every argument and its kind, by name.
    args: BTreeMap<String, ArgKind>,
}

/// Reads `catalogue.json`: `{"locales": ["en", "fr-CA"], "bundles": {"core": "host", ...}}`.
///
/// # Errors
/// [`GenerateError::Manifest`] when locales are not a non-empty, duplicate-free list of `ll` or `ll-RR` tags, or a
/// bundle is not owned by `host`, `theme` or `plugin`; [`GenerateError::Name`] when a bundle is not kebab-case.
pub(crate) fn manifest(manifest_json: &str) -> Result<Manifest, GenerateError> {
    let invalid = GenerateError::Manifest;
    let json: Json =
        serde_json::from_str(manifest_json).map_err(|error| invalid(error.to_string()))?;
    let Some(list) = json.get("locales").and_then(Json::as_array) else {
        return Err(invalid("expected \"locales\": [\"en\", ...]".to_owned()));
    };
    let mut locales = Vec::with_capacity(list.len());
    for entry in list {
        let Some(tag) = entry.as_str() else {
            return Err(invalid("every locale is a string".to_owned()));
        };
        if !is_locale_tag(tag) {
            return Err(invalid(format!(
                "{tag:?} is not a language subtag with an optional region, such as \"fr-CA\""
            )));
        }
        if locales.iter().any(|known| known == tag) {
            return Err(invalid(format!("{tag} is declared twice")));
        }
        locales.push(tag.to_owned());
    }
    if locales.is_empty() {
        return Err(invalid("declare at least one locale".to_owned()));
    }
    let Some(declared) = json.get("bundles").and_then(Json::as_object) else {
        return Err(invalid(
            "expected \"bundles\": {\"core\": \"host\", ...}".to_owned(),
        ));
    };
    let mut bundles = BTreeMap::new();
    for (bundle, owner) in declared {
        check_name(bundle)?;
        let owner = owner.as_str().and_then(|owner| {
            OWNERS
                .iter()
                .find(|(name, _)| *name == owner)
                .map(|(_, variant)| *variant)
        });
        let Some(owner) = owner else {
            return Err(invalid(format!(
                "bundle {bundle} is owned by host, theme or plugin"
            )));
        };
        let _ = bundles.insert(bundle.clone(), owner);
    }
    if bundles.is_empty() {
        return Err(invalid("declare at least one bundle".to_owned()));
    }
    Ok(Manifest { locales, bundles })
}

/// `en`, `fr-CA`: a two- or three-letter lowercase language, then optionally a two-letter uppercase region.
fn is_locale_tag(tag: &str) -> bool {
    let mut parts = tag.split('-');
    let language = parts.next().unwrap_or_default();
    let region = parts.next();
    let language_ok =
        (2..=3).contains(&language.len()) && language.bytes().all(|byte| byte.is_ascii_lowercase());
    let region_ok = region.is_none_or(|region| {
        region.len() == 2 && region.bytes().all(|byte| byte.is_ascii_uppercase())
    });
    language_ok && region_ok && parts.next().is_none()
}

/// Generates the catalogue module from the manifest and one source per bundle and locale.
///
/// # Errors
/// Any [`GenerateError`]: a malformed or undeclared file, a key missing from or extra in a declared locale, an ICU
/// parse failure, an unsupported construct, conflicting arguments or a name that cannot become a Rust identifier.
pub(crate) fn generate(manifest_json: &str, sources: &[Source]) -> Result<String, GenerateError> {
    let manifest = manifest(manifest_json)?;
    if let Some(source) = sources.iter().find(|source| {
        !manifest.bundles.contains_key(&source.bundle) || !manifest.locales.contains(&source.locale)
    }) {
        return Err(GenerateError::Undeclared {
            bundle: source.bundle.clone(),
            locale: source.locale.clone(),
        });
    }
    let mut catalogues = Vec::with_capacity(manifest.locales.len());
    for locale in &manifest.locales {
        let mut messages = BTreeMap::new();
        for bundle in manifest.bundles.keys() {
            let Some(source) = sources
                .iter()
                .find(|source| source.bundle == *bundle && source.locale == *locale)
            else {
                return Err(GenerateError::MissingSource {
                    bundle: bundle.clone(),
                    locale: locale.clone(),
                });
            };
            read_source(source, &mut messages)?;
        }
        catalogues.push((locale.as_str(), messages));
    }
    let Some(((default_locale, default_messages), others)) = catalogues.split_first() else {
        return Err(GenerateError::Manifest(
            "declare at least one locale".to_owned(),
        ));
    };
    for (locale, messages) in others {
        if let Some(key) = default_messages
            .keys()
            .find(|key| !messages.contains_key(*key))
        {
            return Err(GenerateError::MissingKey {
                locale: (*locale).to_owned(),
                key: key.clone(),
            });
        }
        if let Some(key) = messages
            .keys()
            .find(|key| !default_messages.contains_key(*key))
        {
            return Err(GenerateError::ExtraKey {
                locale: (*locale).to_owned(),
                key: key.clone(),
            });
        }
    }
    let mut checked: BTreeMap<String, Vec<Checked>> = BTreeMap::new();
    for (locale, messages) in &catalogues {
        for (key, text) in messages {
            let message = check(locale, key, text)?;
            let per_locale = checked.entry(key.clone()).or_default();
            if let Some(first) = per_locale.first()
                && first.args != message.args
            {
                return Err(GenerateError::Arguments {
                    locale: (*locale).to_owned(),
                    key: key.clone(),
                    detail: format!(
                        "arguments differ from {default_locale}: every locale takes the same arguments"
                    ),
                });
            }
            per_locale.push(message);
        }
    }
    emit(&manifest, &checked)
}

/// Adds one source's messages to `messages` as `bundle.key` to message text.
fn read_source(
    source: &Source,
    messages: &mut BTreeMap<String, String>,
) -> Result<(), GenerateError> {
    let shape = |detail: String| GenerateError::Shape {
        source: format!("{}/{}", source.bundle, source.locale),
        detail,
    };
    let json: Json =
        serde_json::from_str(&source.text).map_err(|error| shape(error.to_string()))?;
    let Some(keys) = json.as_object() else {
        return Err(shape("expected an object of messages".to_owned()));
    };
    for (key, text) in keys {
        check_name(key)?;
        let Some(text) = text.as_str() else {
            return Err(shape(format!("{key} is not a string")));
        };
        let _ = messages.insert(format!("{}.{key}", source.bundle), text.to_owned());
    }
    Ok(())
}

/// Accepts a kebab-case bundle or key, which becomes part of a Rust variant name.
fn check_name(name: &str) -> Result<(), GenerateError> {
    let mut chars = name.chars();
    let starts = chars.next().is_some_and(|first| first.is_ascii_lowercase());
    let rest = chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if starts && rest && !name.ends_with('-') && !name.contains("--") {
        Ok(())
    } else {
        Err(GenerateError::Name(format!(
            "{name:?} is not a kebab-case name such as \"interface-language\""
        )))
    }
}

/// Parses one message with the ICU parser and checks it renders.
fn check(locale: &str, key: &str, text: &str) -> Result<Checked, GenerateError> {
    let options = ParserOptions {
        requires_other_clause: true,
        ..ParserOptions::default()
    };
    let elements = Parser::new(text, options)
        .parse()
        .map_err(|error| GenerateError::Parse {
            locale: locale.to_owned(),
            key: key.to_owned(),
            detail: format!("{error:?}"),
        })?;
    let mut args = BTreeMap::new();
    let nodes = convert(&elements, &mut args).map_err(|failure| match failure {
        Failure::Unsupported(detail) => GenerateError::Unsupported {
            locale: locale.to_owned(),
            key: key.to_owned(),
            detail,
        },
        Failure::Arguments(detail) => GenerateError::Arguments {
            locale: locale.to_owned(),
            key: key.to_owned(),
            detail,
        },
        Failure::Name(detail) => GenerateError::Name(format!("{locale} {key}: {detail}")),
    })?;
    Ok(Checked { nodes, args })
}

/// Why one message's tree cannot be converted.
#[derive(Debug)]
enum Failure {
    /// A construct the renderer does not support.
    Unsupported(String),
    /// An argument used with two kinds.
    Arguments(String),
    /// An argument name that cannot be a Rust field.
    Name(String),
}

/// Converts parsed elements into checked nodes, recording each argument's kind.
fn convert(
    elements: &[MessageFormatElement],
    args: &mut BTreeMap<String, ArgKind>,
) -> Result<Vec<Ir>, Failure> {
    let mut nodes = Vec::with_capacity(elements.len());
    for element in elements {
        nodes.push(match element {
            MessageFormatElement::Literal(literal) => Ir::Literal(literal.value.clone()),
            MessageFormatElement::Argument(argument) => {
                Ir::Text(record(args, &argument.value, ArgKind::Text)?)
            }
            MessageFormatElement::Number(number) => {
                if number.style.is_some() {
                    return Err(Failure::Unsupported(format!(
                        "number styles and skeletons are not rendered; write {{{}, number}}",
                        number.value
                    )));
                }
                Ir::Number(record(args, &number.value, ArgKind::Number)?)
            }
            MessageFormatElement::Date(date) => Ir::Date(
                record(args, &date.value, ArgKind::Date)?,
                date_length(date.style.as_ref())?,
            ),
            MessageFormatElement::Time(time) => {
                return Err(Failure::Unsupported(format!(
                    "{{{}, time}} is not rendered; only number and date are supported",
                    time.value
                )));
            }
            MessageFormatElement::Tag(tag) => {
                return Err(Failure::Unsupported(format!(
                    "<{}> tags are not rendered; keep markup out of messages until tag callbacks exist",
                    tag.value
                )));
            }
            MessageFormatElement::Pound(_) => Ir::Pound,
            MessageFormatElement::Select(select) => convert_select(select, args)?,
            MessageFormatElement::Plural(plural) => convert_plural(plural, args)?,
        });
    }
    Ok(nodes)
}

/// The `YMD` constructor for a `date` style: none and `medium` are `medium`.
fn date_length(style: Option<&DateTimeSkeletonOrStyle>) -> Result<&'static str, Failure> {
    let unsupported = || {
        Failure::Unsupported(
            "date styles other than short, medium and long, and date skeletons, are not rendered"
                .to_owned(),
        )
    };
    match style {
        None => Ok("medium"),
        Some(DateTimeSkeletonOrStyle::String(style)) => match style.as_str() {
            "short" => Ok("short"),
            "medium" => Ok("medium"),
            "long" => Ok("long"),
            _ => Err(unsupported()),
        },
        Some(DateTimeSkeletonOrStyle::Skeleton(_)) => Err(unsupported()),
    }
}

/// Converts a `select`, splitting off its required `other` case.
fn convert_select(
    select: &SelectElement,
    args: &mut BTreeMap<String, ArgKind>,
) -> Result<Ir, Failure> {
    let arg = record(args, &select.value, ArgKind::Text)?;
    let mut cases = Vec::with_capacity(select.options.len());
    let mut other = None;
    for (name, option) in &select.options {
        let branch = convert(&option.value, args)?;
        if name == "other" {
            other = Some(branch);
        } else {
            cases.push((name.clone(), branch));
        }
    }
    let other = other
        .ok_or_else(|| Failure::Unsupported(format!("{{{arg}, select}} needs an other case")))?;
    Ok(Ir::Select { arg, cases, other })
}

/// Converts a `plural` or `selectordinal`, splitting exact, category and `other` cases.
fn convert_plural(
    plural: &PluralElement,
    args: &mut BTreeMap<String, ArgKind>,
) -> Result<Ir, Failure> {
    let arg = record(args, &plural.value, ArgKind::Number)?;
    let mut exact = Vec::new();
    let mut cases = Vec::new();
    let mut other = None;
    for (rule, option) in &plural.options {
        let branch = convert(&option.value, args)?;
        match rule {
            ValidPluralRule::Zero => cases.push(("Zero", branch)),
            ValidPluralRule::One => cases.push(("One", branch)),
            ValidPluralRule::Two => cases.push(("Two", branch)),
            ValidPluralRule::Few => cases.push(("Few", branch)),
            ValidPluralRule::Many => cases.push(("Many", branch)),
            ValidPluralRule::Other => other = Some(branch),
            ValidPluralRule::Exact(value) => {
                let digits = value.trim_start_matches('=');
                let number = digits.parse::<i64>().map_err(|_| {
                    Failure::Unsupported(format!("plural case ={digits} is not an integer"))
                })?;
                exact.push((number, branch));
            }
        }
    }
    let other = other
        .ok_or_else(|| Failure::Unsupported(format!("{{{arg}, plural}} needs an other case")))?;
    Ok(Ir::Plural {
        arg,
        ordinal: matches!(plural.plural_type, PluralType::Ordinal),
        offset: i64::from(plural.offset),
        exact,
        cases,
        other,
    })
}

/// Records an argument's kind, refusing a second kind and names that cannot be Rust fields.
fn record(
    args: &mut BTreeMap<String, ArgKind>,
    name: &str,
    kind: ArgKind,
) -> Result<String, Failure> {
    let mut chars = name.chars();
    let starts = chars.next().is_some_and(|first| first.is_ascii_lowercase());
    let rest = chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    if !starts || !rest || RUST_KEYWORDS.contains(&name) {
        return Err(Failure::Name(format!(
            "argument {name:?} is not a snake_case name that is not a Rust keyword"
        )));
    }
    match args.get(name) {
        Some(known) if *known != kind => Err(Failure::Arguments(format!(
            "argument {name} is used as {known:?} and as {kind:?}"
        ))),
        Some(_) => Ok(name.to_owned()),
        None => {
            let _ = args.insert(name.to_owned(), kind);
            Ok(name.to_owned())
        }
    }
}

/// `interface-language` to `InterfaceLanguage`, `fr-CA` to `FrCa`.
fn pascal(name: &str) -> String {
    name.split(['-', '.'])
        .flat_map(|word| {
            let mut chars = word.chars();
            chars
                .next()
                .map(|first| first.to_ascii_uppercase())
                .into_iter()
                .chain(chars.map(|rest| rest.to_ascii_lowercase()))
        })
        .collect()
}

/// `sample.interface-language` in `fr-CA` to `FR_CA_SAMPLE_INTERFACE_LANGUAGE`.
fn static_name(tag: &str, key: &str) -> String {
    format!("{tag}_{key}")
        .replace(['-', '.'], "_")
        .to_ascii_uppercase()
}

/// The pattern matching every value of a message's variant.
fn any_pattern(variant: &str, message: &Checked) -> String {
    if message.args.is_empty() {
        format!("Self::{variant}")
    } else {
        format!("Self::{variant} {{ .. }}")
    }
}

/// One message as written: its variant, its `bundle.key` and its default-locale form.
type Variant<'c> = (String, &'c str, &'c Checked);

/// Writes the generated module.
fn emit(
    manifest: &Manifest,
    checked: &BTreeMap<String, Vec<Checked>>,
) -> Result<String, GenerateError> {
    let borrows = checked
        .values()
        .flatten()
        .any(|message| message.args.values().any(|kind| *kind == ArgKind::Text));
    let mut out = String::from(
        "// @generated by packages/i18n/build.rs from packages/i18n/messages/; edit the messages, not this file.\n\n",
    );
    emit_locale(&mut out, &manifest.locales)?;
    emit_bundle(&mut out, &manifest.bundles)?;
    let mut variants: Vec<Variant<'_>> = Vec::with_capacity(checked.len());
    for (key, per_locale) in checked {
        let first = per_locale
            .first()
            .ok_or_else(|| GenerateError::Manifest(format!("{key} has no locale")))?;
        let variant = pascal(key);
        if variants.iter().any(|(known, _, _)| *known == variant) {
            return Err(GenerateError::Name(format!(
                "{key} collides with another key as the variant {variant}"
            )));
        }
        variants.push((variant, key, first));
    }
    emit_message(&mut out, &variants, if borrows { "<'a>" } else { "" })?;
    emit_impl(
        &mut out,
        &variants,
        manifest,
        if borrows { "<'_>" } else { "" },
    )?;
    for (key, per_locale) in checked {
        let Some(first) = per_locale.first() else {
            continue;
        };
        let indices: BTreeMap<&str, usize> = first
            .args
            .keys()
            .enumerate()
            .map(|(index, name)| (name.as_str(), index))
            .collect();
        for (tag, message) in manifest.locales.iter().zip(per_locale) {
            writeln!(
                out,
                "/// `{key}` in `{tag}`.\nstatic {}: &[Node] = {};",
                static_name(tag, key),
                emit_nodes(&message.nodes, &indices)?
            )?;
        }
    }
    Ok(out)
}

/// Writes the `Locale` enum from the declared tags.
fn emit_locale(out: &mut String, tags: &[String]) -> fmt::Result {
    let variants: Vec<String> = tags.iter().map(|tag| pascal(tag)).collect();
    writeln!(
        out,
        "/// A declared interface locale; `messages/catalogue.json` is its one list and the first entry is the default."
    )?;
    writeln!(
        out,
        "#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]\npub enum Locale {{"
    )?;
    for (tag, variant) in tags.iter().zip(&variants) {
        writeln!(out, "    /// `{tag}`.\n    {variant},")?;
    }
    let all: Vec<String> = variants
        .iter()
        .map(|variant| format!("Self::{variant}"))
        .collect();
    writeln!(
        out,
        "}}\n\nimpl Locale {{\n    /// Every declared locale, default first."
    )?;
    writeln!(
        out,
        "    pub const ALL: [Self; {}] = [{}];\n",
        tags.len(),
        all.join(", ")
    )?;
    if let Some(first) = all.first() {
        writeln!(
            out,
            "    /// The default locale, used when a requested language is not declared.\n    pub const DEFAULT: Self = {first};\n"
        )?;
    }
    writeln!(
        out,
        "    /// The BCP 47 tag.\n    #[must_use]\n    pub const fn tag(self) -> &'static str {{\n        match self {{"
    )?;
    for (tag, variant) in tags.iter().zip(&variants) {
        writeln!(out, "            Self::{variant} => {tag:?},")?;
    }
    writeln!(
        out,
        "        }}\n    }}\n\n    /// The tag as an ICU `select` key: `-` becomes `_` (`fr_CA`), since selectors cannot hold `-`.\n    #[must_use]\n    pub const fn selector(self) -> &'static str {{\n        match self {{"
    )?;
    for (tag, variant) in tags.iter().zip(&variants) {
        writeln!(
            out,
            "            Self::{variant} => {:?},",
            tag.replace('-', "_")
        )?;
    }
    writeln!(
        out,
        "        }}\n    }}\n\n    /// The next declared locale, wrapping from the last to the first.\n    #[must_use]\n    pub const fn next(self) -> Self {{\n        match self {{"
    )?;
    for (variant, next) in variants.iter().zip(all.iter().cycle().skip(1)) {
        writeln!(out, "            Self::{variant} => {next},")?;
    }
    writeln!(
        out,
        "        }}\n    }}\n\n    /// The ICU4X locale whose data formats this locale.\n    pub(crate) const fn icu(self) -> icu_locale_core::Locale {{\n        match self {{"
    )?;
    for (tag, variant) in tags.iter().zip(&variants) {
        writeln!(
            out,
            "            Self::{variant} => icu_locale_core::locale!({tag:?}),"
        )?;
    }
    writeln!(out, "        }}\n    }}\n}}\n")
}

/// Writes the `Bundle` enum: one variant per declared bundle, with its owner.
fn emit_bundle(out: &mut String, bundles: &BTreeMap<String, &'static str>) -> fmt::Result {
    let all: Vec<String> = bundles
        .keys()
        .map(|bundle| format!("Self::{}", pascal(bundle)))
        .collect();
    writeln!(
        out,
        "/// A message bundle: the keys one owner contributes, declared in `messages/catalogue.json`."
    )?;
    writeln!(
        out,
        "#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]\npub enum Bundle {{"
    )?;
    for bundle in bundles.keys() {
        writeln!(out, "    /// `{bundle}`.\n    {},", pascal(bundle))?;
    }
    writeln!(
        out,
        "}}\n\nimpl Bundle {{\n    /// Every declared bundle, sorted by name.\n    pub const ALL: [Self; {}] = [{}];\n",
        bundles.len(),
        all.join(", ")
    )?;
    writeln!(
        out,
        "    /// The bundle name, the prefix of its keys.\n    #[must_use]\n    pub const fn name(self) -> &'static str {{\n        match self {{"
    )?;
    for bundle in bundles.keys() {
        writeln!(out, "            Self::{} => {bundle:?},", pascal(bundle))?;
    }
    writeln!(
        out,
        "        }}\n    }}\n\n    /// Who owns this bundle's keys.\n    #[must_use]\n    pub const fn owner(self) -> Owner {{\n        match self {{"
    )?;
    for (_, owner) in OWNERS {
        let patterns: Vec<String> = bundles
            .iter()
            .filter(|(_, declared)| *declared == owner)
            .map(|(bundle, _)| format!("Self::{}", pascal(bundle)))
            .collect();
        if !patterns.is_empty() {
            writeln!(
                out,
                "            {} => Owner::{owner},",
                patterns.join(" | ")
            )?;
        }
    }
    writeln!(out, "        }}\n    }}\n}}\n")
}

/// Writes the `Message` enum: one variant per key, one typed field per argument.
fn emit_message(out: &mut String, variants: &[Variant<'_>], lifetime: &str) -> fmt::Result {
    writeln!(
        out,
        "/// A catalogue key with its typed arguments; render it with [`Message::render`]."
    )?;
    writeln!(
        out,
        "#[derive(Clone, Copy, Debug, PartialEq, Eq)]\npub enum Message{lifetime} {{"
    )?;
    for (variant, key, message) in variants {
        writeln!(out, "    /// `{key}`.")?;
        if message.args.is_empty() {
            writeln!(out, "    {variant},")?;
        } else {
            writeln!(out, "    {variant} {{")?;
            for (name, kind) in &message.args {
                writeln!(
                    out,
                    "        /// The `{name}` argument.\n        {name}: {},",
                    kind.rust_type()
                )?;
            }
            writeln!(out, "    }},")?;
        }
    }
    writeln!(out, "}}\n")
}

/// Writes `KEYS`, `key`, `bundle`, `render`, `values` and `nodes` for every message.
fn emit_impl(
    out: &mut String,
    variants: &[Variant<'_>],
    manifest: &Manifest,
    lifetime: &str,
) -> fmt::Result {
    let keys: Vec<String> = variants
        .iter()
        .map(|(_, key, _)| format!("{key:?}"))
        .collect();
    writeln!(out, "impl Message{lifetime} {{")?;
    writeln!(
        out,
        "    /// Every `bundle.key` of the catalogue, sorted.\n    pub const KEYS: [&'static str; {}] = [{}];\n",
        variants.len(),
        keys.join(", ")
    )?;
    writeln!(
        out,
        "    /// The `bundle.key` of this message, for logs and tests.\n    #[must_use]\n    #[expect(clippy::too_many_lines, reason = \"generated exhaustive dispatch has one arm per catalogue key\")]\n    pub const fn key(&self) -> &'static str {{\n        match self {{"
    )?;
    for (variant, key, message) in variants {
        writeln!(
            out,
            "            {} => {key:?},",
            any_pattern(variant, message)
        )?;
    }
    writeln!(
        out,
        "        }}\n    }}\n\n    /// The bundle that owns this message.\n    #[must_use]\n    pub const fn bundle(&self) -> Bundle {{\n        match self {{"
    )?;
    for bundle in manifest.bundles.keys() {
        let prefix = format!("{bundle}.");
        let patterns: Vec<String> = variants
            .iter()
            .filter(|(_, key, _)| key.starts_with(&prefix))
            .map(|(variant, _, message)| any_pattern(variant, message))
            .collect();
        if !patterns.is_empty() {
            writeln!(
                out,
                "            {} => Bundle::{},",
                patterns.join(" | "),
                pascal(bundle)
            )?;
        }
    }
    out.push_str(concat!(
        "        }\n    }\n\n",
        "    /// Renders this message in `locale`, building that locale's formatters on first use.\n",
        "    ///\n",
        "    /// # Errors\n",
        "    /// [`RenderError`] when locale data cannot be loaded or a plural offset overflows.\n",
        "    pub fn render(&self, locale: Locale, formatters: &mut Formatters) -> Result<String, RenderError> {\n",
        "        render(self.nodes(locale), &self.values(), formatters.for_locale(locale)?)\n",
        "    }\n\n",
        "    /// The argument values, in the index order the nodes use.\n",
        "    fn values(&self) -> Vec<Value<'_>> {\n",
        "        match self {\n",
    ));
    let mut arms: Vec<(String, Vec<String>)> = Vec::new();
    for (variant, _, message) in variants {
        let (pattern, body) = if message.args.is_empty() {
            (format!("Self::{variant}"), "Vec::new()".to_owned())
        } else {
            let names: Vec<&str> = message.args.keys().map(String::as_str).collect();
            let values: Vec<String> = message
                .args
                .iter()
                .map(|(name, kind)| format!("Value::{}({}{name})", kind.value(), kind.deref()))
                .collect();
            (
                format!("Self::{variant} {{ {} }}", names.join(", ")),
                format!("vec![{}]", values.join(", ")),
            )
        };
        match arms.iter_mut().find(|(known, _)| *known == body) {
            Some((_, patterns)) => patterns.push(pattern),
            None => arms.push((body, vec![pattern])),
        }
    }
    for (body, patterns) in &arms {
        writeln!(out, "            {} => {body},", patterns.join(" | "))?;
    }
    writeln!(out, "        }}\n    }}")?;
    emit_locale_nodes(out, &manifest.locales, variants)
}

/// Give each locale its own exhaustive dispatch table as catalogues grow.
fn emit_locale_nodes(out: &mut String, tags: &[String], variants: &[Variant<'_>]) -> fmt::Result {
    writeln!(
        out,
        "\n    /// The nodes of this message in `locale`.\n    fn nodes(&self, locale: Locale) -> &'static [Node] {{\n        match locale {{"
    )?;
    for (index, tag) in tags.iter().enumerate() {
        writeln!(
            out,
            "            Locale::{} => self.nodes_{index}(),",
            pascal(tag)
        )?;
    }
    writeln!(out, "        }}\n    }}")?;
    for (index, tag) in tags.iter().enumerate() {
        writeln!(
            out,
            "\n    /// Message nodes for {tag}.\n    #[expect(clippy::too_many_lines, reason = \"generated exhaustive dispatch has one arm per catalogue key\")]\n    fn nodes_{index}(&self) -> &'static [Node] {{\n        match self {{"
        )?;
        for (variant, key, message) in variants {
            writeln!(
                out,
                "            {} => {},",
                any_pattern(variant, message),
                static_name(tag, key)
            )?;
        }
        writeln!(out, "        }}\n    }}")?;
    }
    writeln!(out, "}}\n")
}

/// Writes a node slice as a Rust expression.
fn emit_nodes(nodes: &[Ir], indices: &BTreeMap<&str, usize>) -> Result<String, GenerateError> {
    let index = |name: &str| {
        indices
            .get(name)
            .copied()
            .ok_or_else(|| GenerateError::Name(format!("argument {name} has no index")))
    };
    let mut parts = Vec::with_capacity(nodes.len());
    for node in nodes {
        parts.push(match node {
            Ir::Literal(text) => format!("Node::Literal({text:?})"),
            Ir::Text(arg) => format!("Node::Text({})", index(arg)?),
            Ir::Number(arg) => format!("Node::Number({})", index(arg)?),
            Ir::Date(arg, length) => format!("Node::Date({}, YMD::{length}())", index(arg)?),
            Ir::Pound => "Node::Pound".to_owned(),
            Ir::Select { arg, cases, other } => {
                let mut written = Vec::with_capacity(cases.len());
                for (name, branch) in cases {
                    written.push(format!("({name:?}, {})", emit_nodes(branch, indices)?));
                }
                format!(
                    "Node::Select {{ arg: {}, cases: &[{}], other: {} }}",
                    index(arg)?,
                    written.join(", "),
                    emit_nodes(other, indices)?
                )
            }
            Ir::Plural {
                arg,
                ordinal,
                offset,
                exact,
                cases,
                other,
            } => {
                let mut exact_written = Vec::with_capacity(exact.len());
                for (number, branch) in exact {
                    exact_written.push(format!("({number}, {})", emit_nodes(branch, indices)?));
                }
                let mut cases_written = Vec::with_capacity(cases.len());
                for (category, branch) in cases {
                    cases_written.push(format!(
                        "(PluralCategory::{category}, {})",
                        emit_nodes(branch, indices)?
                    ));
                }
                format!(
                    "Node::Plural {{ arg: {}, kind: PluralKind::{}, offset: {offset}, exact: &[{}], cases: &[{}], other: {} }}",
                    index(arg)?,
                    if *ordinal { "Ordinal" } else { "Cardinal" },
                    exact_written.join(", "),
                    cases_written.join(", "),
                    emit_nodes(other, indices)?
                )
            }
        });
    }
    Ok(format!("&[{}]", parts.join(", ")))
}
