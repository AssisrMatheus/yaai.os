//! Running time shelves of Videos → Home.
//! spec: docs/specs/youtube-source.spec.md#collections

use std::time::Duration;

/// Limit additional reads on the shared account worker.
const LENGTH_PAGES: usize = 3;

/// A borrowed continuation leaves the viewer's browsing position intact.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Recommendation<'a> {
    /// Next page of the signed-in Home feed.
    Home(&'a str),
    /// Next page of one of its shelves.
    Row(&'a str),
}

/// Start beyond the already visible recommendations. Never restart an exhausted feed.
pub(crate) fn recommendations<'a>(
    home: Option<&'a str>,
    rows: impl Iterator<Item = &'a str>,
) -> impl Iterator<Item = Recommendation<'a>> {
    home.into_iter()
        .map(Recommendation::Home)
        .chain(rows.map(Recommendation::Row))
        .take(LENGTH_PAGES)
}

/// Longest running time on the short shelf.
const SHORT_LIMIT: Duration = Duration::from_mins(15);
/// Shortest running time on the long shelf.
const LONG_START: Duration = Duration::from_mins(48);

/// Running time shelf of a recording, in display order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Length {
    /// At most 15 minutes.
    Short,
    /// Between the two other shelves.
    Medium,
    /// 48 minutes and above.
    Long,
}

impl Length {
    /// Shelf of a tile's display clock. An unreadable clock belongs to no shelf.
    pub(crate) fn of(clock: &str) -> Option<Self> {
        let running = running_time(clock)?;
        Some(if running <= SHORT_LIMIT {
            Self::Short
        } else if running < LONG_START {
            Self::Medium
        } else {
            Self::Long
        })
    }

    /// Name the presentation layer maps to a shelf heading.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Self::Short => "short",
            Self::Medium => "medium",
            Self::Long => "long",
        }
    }
}

/// Running time shown by a display clock such as `12:05` or `1:28:45`.
fn running_time(clock: &str) -> Option<Duration> {
    let parts = clock
        .trim()
        .split(':')
        .map(|part| part.parse::<u64>().ok())
        .collect::<Option<Vec<_>>>()?;
    let seconds = match *parts.as_slice() {
        [minutes, seconds] if seconds < 60 => minutes.checked_mul(60)?.checked_add(seconds)?,
        [hours, minutes, seconds] if minutes < 60 && seconds < 60 => hours
            .checked_mul(60)?
            .checked_add(minutes)?
            .checked_mul(60)?
            .checked_add(seconds)?,
        _ => return None,
    };
    Some(Duration::from_secs(seconds))
}

/// Pair each item that has a readable clock with its shelf: short first, then medium,
/// then long, each in the given order.
pub(crate) fn shelve<T>(
    items: impl IntoIterator<Item = T>,
    clock: impl Fn(&T) -> Option<&str>,
) -> Vec<(Length, T)> {
    let mut kept: Vec<_> = items
        .into_iter()
        .filter_map(|item| Some((Length::of(clock(&item)?)?, item)))
        .collect();
    // Stable, so each shelf keeps the feed order.
    kept.sort_by_key(|&(length, _)| length);
    kept
}

#[cfg(test)]
mod tests {
    use super::{Length, Recommendation, recommendations, shelve};

    #[test]
    fn recommendations_follow_home_then_its_shelves_within_the_read_budget() {
        use Recommendation::{Home, Row};

        let rows = ["a", "b", "c", "d"];
        assert!(recommendations(Some("next"), rows.into_iter()).eq([
            Home("next"),
            Row("a"),
            Row("b")
        ]));
        assert!(recommendations(None, rows.into_iter()).eq([Row("a"), Row("b"), Row("c")]));
        assert!(recommendations(None, std::iter::empty()).next().is_none());
    }

    #[test]
    fn running_time_boundaries_choose_the_shelf() {
        for (clock, expected) in [
            ("0:01", Some(Length::Short)),
            ("15:00", Some(Length::Short)),
            ("15:01", Some(Length::Medium)),
            ("47:59", Some(Length::Medium)),
            ("48:00", Some(Length::Long)),
            ("1:28:45", Some(Length::Long)),
            (" 3:07 ", Some(Length::Short)),
            ("", None),
            ("LIVE", None),
            ("90", None),
            ("1:75", None),
            ("1:60:00", None),
            ("1:2:3:4", None),
            ("-1:00", None),
        ] {
            assert_eq!(Length::of(clock), expected, "clock {clock:?}");
        }
    }

    #[test]
    fn shelves_keep_feed_order_and_drop_unreadable_clocks() {
        let feed = [
            ("a", Some("1:00:00")),
            ("b", Some("20:00")),
            ("c", Some("2:00")),
            ("d", None),
            ("e", Some("50:00")),
            ("f", Some("9:59")),
            ("g", Some("soon")),
        ];
        let shelves: Vec<_> = shelve(feed, |&(_, clock)| clock)
            .into_iter()
            .map(|(length, (name, _))| (length.label(), name))
            .collect();
        assert_eq!(
            shelves,
            [
                ("short", "c"),
                ("short", "f"),
                ("medium", "b"),
                ("long", "a"),
                ("long", "e")
            ]
        );
    }
}
