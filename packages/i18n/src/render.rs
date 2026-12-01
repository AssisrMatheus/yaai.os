//! Walks a checked message tree against one locale's formatters.
//! spec: docs/specs/message-catalogue.spec.md#rendering

use icu_calendar::{Date, Iso};
use icu_datetime::DateTimeFormatterLoadError;
use icu_provider::DataError;

use crate::formatters::LocaleFormatters;
use crate::node::Node;

/// Why a message could not be rendered.
#[derive(Clone, Copy, Debug, thiserror::Error)]
pub enum RenderError {
    /// The plural rules or number formatter of a locale could not be loaded.
    #[error("cannot load the plural or number data of {locale}")]
    Data {
        /// The locale tag.
        locale: &'static str,
        /// The ICU4X cause.
        #[source]
        source: DataError,
    },
    /// The date formatter of a locale could not be loaded.
    #[error("cannot load the date data of {locale}")]
    DateData {
        /// The locale tag.
        locale: &'static str,
        /// The ICU4X cause.
        #[source]
        source: DateTimeFormatterLoadError,
    },
    /// Subtracting a plural `offset` from the count overflowed `i64`.
    #[error("the count {count} minus the plural offset overflows")]
    Overflow {
        /// The count that overflowed.
        count: i64,
    },
}

/// One argument value, in the index order the nodes of its message use.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Value<'a> {
    /// A text or `select` argument.
    Text(&'a str),
    /// A `number`, `plural` or `selectordinal` argument.
    Number(i64),
    /// A `date` argument.
    Date(Date<Iso>),
}

/// Renders `nodes` with `values` using one locale's formatters.
pub(crate) fn render(
    nodes: &[Node],
    values: &[Value<'_>],
    formatters: &mut LocaleFormatters,
) -> Result<String, RenderError> {
    let mut out = String::new();
    write_nodes(nodes, values, None, formatters, &mut out)?;
    Ok(out)
}

/// Appends `nodes`; `pound` is the offset count of the innermost enclosing plural.
fn write_nodes(
    nodes: &[Node],
    values: &[Value<'_>],
    pound: Option<i64>,
    formatters: &mut LocaleFormatters,
    out: &mut String,
) -> Result<(), RenderError> {
    for node in nodes {
        match node {
            Node::Literal(text) => out.push_str(text),
            Node::Text(index) => {
                if let Some(Value::Text(text)) = values.get(*index) {
                    out.push_str(text);
                }
            }
            Node::Number(index) => {
                if let Some(Value::Number(number)) = values.get(*index) {
                    formatters.write_number(*number, out);
                }
            }
            Node::Date(index, fields) => {
                if let Some(Value::Date(date)) = values.get(*index) {
                    formatters.write_date(*date, *fields, out)?;
                }
            }
            Node::Pound => {
                if let Some(count) = pound {
                    formatters.write_number(count, out);
                }
            }
            Node::Select { arg, cases, other } => {
                let chosen = match values.get(*arg) {
                    Some(Value::Text(key)) => cases
                        .iter()
                        .find(|(name, _)| name == key)
                        .map(|(_, branch)| *branch),
                    Some(Value::Number(_) | Value::Date(_)) | None => None,
                };
                write_nodes(chosen.unwrap_or(other), values, pound, formatters, out)?;
            }
            Node::Plural {
                arg,
                kind,
                offset,
                exact,
                cases,
                other,
            } => {
                let Some(Value::Number(count)) = values.get(*arg) else {
                    continue;
                };
                let adjusted = count
                    .checked_sub(*offset)
                    .ok_or(RenderError::Overflow { count: *count })?;
                let branch = exact.iter().find(|(value, _)| value == count).map_or_else(
                    || {
                        let category = formatters.category(*kind, adjusted);
                        cases
                            .iter()
                            .find(|(case, _)| *case == category)
                            .map_or(*other, |(_, branch)| *branch)
                    },
                    |(_, branch)| *branch,
                );
                write_nodes(branch, values, Some(adjusted), formatters, out)?;
            }
        }
    }
    Ok(())
}
