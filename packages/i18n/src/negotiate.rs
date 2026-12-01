//! Chooses the interface locale for a requested BCP 47 tag, once, where the request enters.
//! spec: docs/specs/message-catalogue.spec.md#locales

use icu_locale_core::LanguageIdentifier;
use icu_locale_core::subtags::Region;

use crate::catalogue::Locale;

/// The tag is not a well-formed BCP 47 language identifier.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{tag:?} is not a BCP 47 language tag")]
pub struct InvalidLocaleTag {
    /// The rejected tag.
    pub tag: String,
}

/// The locale chosen for a request, and whether it was declared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Negotiation {
    /// The request's language is declared; every key renders in it.
    Declared(Locale),
    /// The request's language is not declared, so the default locale is used.
    Undeclared(Locale),
}

impl Negotiation {
    /// The locale to render in.
    #[must_use]
    pub const fn locale(self) -> Locale {
        match self {
            Self::Declared(locale) | Self::Undeclared(locale) => locale,
        }
    }
}

/// Maps a requested tag (`fr-CA`, `fr`, `pt-PT`) to a declared locale: by language and region, then by language.
///
/// Fallback to [`Locale::DEFAULT`] happens only here and only for an undeclared language: a declared locale
/// translates every key, which the build enforces.
///
/// # Errors
/// [`InvalidLocaleTag`] when `tag` is not a well-formed language identifier.
pub fn negotiate(tag: &str) -> Result<Negotiation, InvalidLocaleTag> {
    let requested = LanguageIdentifier::try_from_str(tag.trim()).map_err(|_| InvalidLocaleTag {
        tag: tag.to_owned(),
    })?;
    let language = requested.language.as_str();
    let region = requested.region.as_ref().map(Region::as_str);
    let language_of = |locale: &Locale| locale.tag().split('-').next() == Some(language);
    let exact = Locale::ALL
        .into_iter()
        .find(|locale| language_of(locale) && locale.tag().split('-').nth(1) == region);
    let same_language = || Locale::ALL.into_iter().find(language_of);
    Ok(exact.or_else(same_language).map_or(
        Negotiation::Undeclared(Locale::DEFAULT),
        Negotiation::Declared,
    ))
}
