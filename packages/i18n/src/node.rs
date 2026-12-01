//! The checked message tree the generator writes as statics and the renderer walks.
//! spec: docs/specs/message-catalogue.spec.md#rendering

use icu_datetime::fieldsets::YMD;
use icu_plurals::PluralCategory;

/// One node of a message, already parsed and checked at build time.
#[derive(Debug)]
pub(crate) enum Node {
    /// Text copied as is.
    Literal(&'static str),
    /// The text argument at this index.
    Text(usize),
    /// The integer argument at this index, formatted for the locale.
    Number(usize),
    /// The date argument at this index, formatted with this year-month-day field set and length.
    Date(usize, YMD),
    /// A `select` over the text argument `arg`.
    Select {
        /// Index of the argument selected on.
        arg: usize,
        /// Each named case.
        cases: &'static [(&'static str, &'static [Node])],
        /// The case used when no name matches.
        other: &'static [Node],
    },
    /// A `plural` or `selectordinal` over the integer argument `arg`.
    Plural {
        /// Index of the argument counted.
        arg: usize,
        /// Cardinal for `plural`, ordinal for `selectordinal`.
        kind: PluralKind,
        /// Subtracted from the argument before choosing a category and printing `#`.
        offset: i64,
        /// Each `=n` case, matched against the argument before the offset.
        exact: &'static [(i64, &'static [Node])],
        /// Each CLDR category case.
        cases: &'static [(PluralCategory, &'static [Node])],
        /// The case used when no exact value or category matches.
        other: &'static [Node],
    },
    /// The `#` of the enclosing plural: its offset count, formatted for the locale.
    Pound,
}

/// Which CLDR plural rules choose a plural case.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PluralKind {
    /// `plural`: one apple, two apples.
    Cardinal,
    /// `selectordinal`: 1st, 2nd.
    Ordinal,
}
