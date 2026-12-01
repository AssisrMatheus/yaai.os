//! The locale cache: ICU4X formatters built once per declared locale and kept by their owner.
//! spec: docs/specs/message-catalogue.spec.md#locale-cache

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::fmt;

use fixed_decimal::Decimal;
use icu_calendar::{Date, Iso};
use icu_datetime::DateTimeFormatter;
use icu_datetime::fieldsets::YMD;
use icu_decimal::DecimalFormatter;
use icu_decimal::options::DecimalFormatterOptions;
use icu_plurals::{PluralCategory, PluralRules};
use writeable::Writeable as _;

use crate::catalogue::Locale;
use crate::node::PluralKind;
use crate::render::RenderError;

/// Formatters for every locale rendered so far, built on first use.
///
/// Holds at most one entry per declared [`Locale`], so its size is bounded by the catalogue. Create one at the
/// composition root and pass it to [`crate::Message::render`]; building ICU4X formatters is the costly part of
/// rendering, and nothing is built until a message needs it.
#[derive(Debug, Default)]
pub struct Formatters {
    /// One entry per locale rendered so far.
    locales: BTreeMap<Locale, LocaleFormatters>,
}

impl Formatters {
    /// An empty cache.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            locales: BTreeMap::new(),
        }
    }

    /// The formatters of `locale`, building its plural rules and number formatter on first use.
    pub(crate) fn for_locale(
        &mut self,
        locale: Locale,
    ) -> Result<&mut LocaleFormatters, RenderError> {
        match self.locales.entry(locale) {
            Entry::Occupied(entry) => Ok(entry.into_mut()),
            Entry::Vacant(entry) => Ok(entry.insert(LocaleFormatters::new(locale)?)),
        }
    }
}

/// The formatters of one locale; date formatters are built per length on first use.
pub(crate) struct LocaleFormatters {
    /// The locale these format for.
    locale: Locale,
    /// Rules for `plural`.
    cardinal: PluralRules,
    /// Rules for `selectordinal`.
    ordinal: PluralRules,
    /// Formats `number` arguments and `#`.
    decimal: DecimalFormatter,
    /// Formats `date` arguments: one formatter per field set used, at most one per ICU date style.
    dates: Vec<(YMD, DateTimeFormatter<YMD>)>,
}

impl fmt::Debug for LocaleFormatters {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("LocaleFormatters")
            .field("locale", &self.locale)
            .field(
                "dates",
                &self
                    .dates
                    .iter()
                    .map(|(fields, _)| fields)
                    .collect::<Vec<_>>(),
            )
            .finish_non_exhaustive()
    }
}

impl LocaleFormatters {
    /// Builds the plural rules and number formatter of `locale` from compiled data.
    fn new(locale: Locale) -> Result<Self, RenderError> {
        let data = |source| RenderError::Data {
            locale: locale.tag(),
            source,
        };
        let icu = locale.icu();
        Ok(Self {
            locale,
            cardinal: PluralRules::try_new_cardinal(icu.clone().into()).map_err(data)?,
            ordinal: PluralRules::try_new_ordinal(icu.clone().into()).map_err(data)?,
            decimal: DecimalFormatter::try_new(icu.into(), DecimalFormatterOptions::default())
                .map_err(data)?,
            dates: Vec::new(),
        })
    }

    /// The CLDR category of `count` under `kind` rules.
    pub(crate) fn category(&self, kind: PluralKind, count: i64) -> PluralCategory {
        match kind {
            PluralKind::Cardinal => self.cardinal.category_for(count),
            PluralKind::Ordinal => self.ordinal.category_for(count),
        }
    }

    /// Appends `number` with the locale's digits and grouping.
    pub(crate) fn write_number(&self, number: i64, out: &mut String) {
        out.push_str(
            &self
                .decimal
                .format(&Decimal::from(number))
                .write_to_string(),
        );
    }

    /// Appends `date` formatted with `fields`, building that field set's formatter on first use.
    pub(crate) fn write_date(
        &mut self,
        date: Date<Iso>,
        fields: YMD,
        out: &mut String,
    ) -> Result<(), RenderError> {
        if !self.dates.iter().any(|(known, _)| *known == fields) {
            let built =
                DateTimeFormatter::try_new(self.locale.icu().into(), fields).map_err(|source| {
                    RenderError::DateData {
                        locale: self.locale.tag(),
                        source,
                    }
                })?;
            self.dates.push((fields, built));
        }
        if let Some((_, formatter)) = self.dates.iter().find(|(known, _)| *known == fields) {
            out.push_str(&formatter.format(&date).write_to_string());
        }
        Ok(())
    }
}
