//! Group authorised choices from one profile's bounded result pages.
//! The caller supplies one record per source choice in priority order. Invalid or
//! ambiguous evidence leaves records separate. No I/O or configuration is needed.
//! At most quadratic pair comparisons and linear scratch space per batch.
//!
//! spec: docs/specs/identity.spec.md

use crate::queue::SourceId;
use yaai_repositories::TitleId;

/// An episode or special in one season, including multi-episode files.
/// spec: docs/specs/identity.spec.md#evidence
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Episode {
    /// Zero denotes the specials season.
    pub season: u32,
    /// First episode in this file.
    pub first: u32,
    /// Inclusive, equal to first for a single episode.
    pub last: u32,
}

/// Scope of an external title identifier.
/// spec: docs/specs/identity.spec.md#evidence
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Feature film.
    Movie,
    /// Whole series.
    Series,
    /// Episode with coordinates when available.
    Episode(Option<Episode>),
    /// Unsupported scope, always kept separate.
    Other,
}

/// `IMDb` title identifier including its prefix.
/// spec: docs/specs/identity.spec.md#evidence
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImdbId(pub String);

/// `TMDb` identifier in the item's scope.
/// spec: docs/specs/identity.spec.md#evidence
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TmdbId(pub String);

/// TVDB identifier in the item's scope.
/// spec: docs/specs/identity.spec.md#evidence
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TvdbId(pub String);

/// Item-level identifiers, never inherited from a parent.
/// spec: docs/specs/identity.spec.md#evidence
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ExternalIds {
    /// `IMDb` title.
    pub imdb: Option<ImdbId>,
    /// Movie, series or episode in `TMDb`.
    pub tmdb: Option<TmdbId>,
    /// Movie, series or episode in TVDB.
    pub tvdb: Option<TvdbId>,
}

/// A choice from one configured source.
/// spec: docs/specs/identity.spec.md#evidence
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// Profile-specific server connection.
    pub source: SourceId,
    /// Local playback or catalogue key.
    pub title: TitleId,
    /// Item scope.
    pub kind: Kind,
    /// Cross-source evidence.
    pub ids: ExternalIds,
    /// Release year if known.
    pub year: Option<u16>,
    /// Edition label, such as director's cut.
    pub edition: Option<String>,
    /// Comparable version label, excluding server-local keys.
    pub version: Option<String>,
}

/// Keep the original digits, including any leading zeros.
/// spec: docs/specs/identity.spec.md#evidence
fn positive_digits(value: &str) -> bool {
    value.bytes().all(|byte| byte.is_ascii_digit()) && value.bytes().any(|byte| byte != b'0')
}

/// Reject ambiguous evidence before building links.
/// spec: docs/specs/identity.spec.md#evidence
fn eligible(item: &Candidate) -> bool {
    /// Minimum width of the numeric part of an `IMDb` title ID.
    const IMDB_DIGITS: usize = 7;
    let supported = match item.kind {
        Kind::Movie | Kind::Series => true,
        Kind::Episode(Some(episode)) => episode.first != 0 && episode.first <= episode.last,
        Kind::Episode(None) | Kind::Other => false,
    };
    let label = |value: &String| !value.trim().is_empty();
    supported
        && item.edition.as_ref().is_none_or(label)
        && item.version.as_ref().is_none_or(label)
        && item.ids.imdb.as_ref().is_none_or(|id| {
            id.0.strip_prefix("tt")
                .is_some_and(|digits| digits.len() >= IMDB_DIGITS && positive_digits(digits))
        })
        && item
            .ids
            .tmdb
            .as_ref()
            .is_none_or(|id| positive_digits(&id.0))
        && item
            .ids
            .tvdb
            .as_ref()
            .is_none_or(|id| positive_digits(&id.0))
}

/// Link even conflicting evidence so that one ambiguous row cannot be claimed twice.
/// spec: docs/specs/identity.spec.md#grouping
fn linked(left: &Candidate, right: &Candidate) -> bool {
    left.kind == right.kind
        && left.edition == right.edition
        && left.version == right.version
        && ((left.ids.imdb.is_some() && left.ids.imdb == right.ids.imdb)
            || (left.ids.tmdb.is_some() && left.ids.tmdb == right.ids.tmdb)
            || (left.ids.tvdb.is_some() && left.ids.tvdb == right.ids.tvdb))
}

/// Missing evidence neither agrees nor conflicts.
/// spec: docs/specs/identity.spec.md#grouping
fn compatible<T: Eq + Copy>(left: Option<T>, right: Option<T>) -> bool {
    left.is_none() || right.is_none() || left == right
}

/// Require direct evidence between every pair, independent of discovery order.
/// spec: docs/specs/identity.spec.md#grouping
fn matches(left: &Candidate, right: &Candidate) -> bool {
    left.source != right.source
        && linked(left, right)
        && compatible(left.ids.imdb.as_ref(), right.ids.imdb.as_ref())
        && compatible(left.ids.tmdb.as_ref(), right.ids.tmdb.as_ref())
        && compatible(left.ids.tvdb.as_ref(), right.ids.tvdb.as_ref())
        && compatible(left.year, right.year)
}

/// Return groups in first appearance order, preserving source priority inside each.
/// spec: docs/specs/identity.spec.md#grouping
#[must_use]
pub fn reconcile(items: &[Candidate]) -> Vec<Vec<&Candidate>> {
    let mut pending = Vec::new();
    let mut groups = Vec::new();
    for (index, item) in items.iter().enumerate() {
        if eligible(item) {
            pending.push((index, item));
        } else {
            groups.push((index, vec![item]));
        }
    }

    let mut frontier = Vec::new();
    let mut component = Vec::new();
    while let Some(seed) = pending.pop() {
        frontier.push(seed);
        let mut unambiguous = true;
        while let Some((index, item)) = frontier.pop() {
            frontier.extend(pending.extract_if(.., |(_, other)| linked(item, other)));
            unambiguous &= component.iter().all(|&(_, other)| matches(item, other));
            component.push((index, item));
        }
        if unambiguous {
            component.sort_unstable_by_key(|&(index, _)| index);
            if let Some(&(first, _)) = component.first() {
                groups.push((first, component.drain(..).map(|(_, item)| item).collect()));
            }
        } else {
            groups.extend(component.drain(..).map(|(index, item)| (index, vec![item])));
        }
    }
    groups.sort_unstable_by_key(|&(index, _)| index);
    groups.into_iter().map(|(_, choices)| choices).collect()
}

#[cfg(test)]
mod tests {
    //! Pin complete choice groups using only the public interface.
    use super::{Candidate, Episode, ExternalIds, ImdbId, Kind, TmdbId, TvdbId, reconcile};
    use crate::queue::SourceId;
    use yaai_repositories::TitleId;

    /// Default record with a deliberately shared local key.
    fn movie(source: u64) -> Candidate {
        Candidate {
            source: SourceId(source),
            title: TitleId::new("42").expect("fixture"),
            kind: Kind::Movie,
            ids: ExternalIds {
                imdb: Some(ImdbId("tt0123456".into())),
                ..ExternalIds::default()
            },
            year: Some(2001),
            edition: None,
            version: None,
        }
    }

    /// Every row must remain available independently and in input order.
    fn separate(items: &[Candidate]) {
        let expected: Vec<_> = items.iter().map(|item| vec![item]).collect();
        assert_eq!(reconcile(items), expected);
    }

    /// spec: docs/specs/identity.spec.md#grouping
    #[test]
    fn preserves_priority_across_interleaved_groups_and_partial_metadata() {
        separate(&[]);
        let mut plex = movie(3);
        plex.ids.tmdb = Some(TmdbId("222".into()));
        let mut jellyfin = movie(1);
        jellyfin.title = TitleId::new("abc").expect("fixture");
        jellyfin.year = None;
        let mut series = movie(2);
        series.kind = Kind::Series;
        let mut second = series.clone();
        second.source = SourceId(5);
        let third = movie(4);
        let items = [plex, series, jellyfin, third, second];
        let [plex, series, jellyfin, third, second] = &items;
        assert_eq!(
            reconcile(&items),
            [vec![plex, jellyfin, third], vec![series, second]]
        );
    }

    /// spec: docs/specs/identity.spec.md#evidence
    #[test]
    fn local_keys_and_numbers_in_different_namespaces_are_insufficient() {
        let mut first = movie(1);
        let mut second = movie(2);
        first.ids = ExternalIds::default();
        second.ids = ExternalIds::default();
        separate(&[first.clone(), second.clone()]);
        first.ids.tmdb = Some(TmdbId("42".into()));
        second.ids.tvdb = Some(TvdbId("42".into()));
        separate(&[first, second]);
    }

    /// spec: docs/specs/identity.spec.md#evidence
    #[test]
    fn malformed_evidence_blocks_even_an_otherwise_valid_match() {
        let mut first = movie(1);
        first.ids.tmdb = Some(TmdbId("123".into()));
        for value in [
            "tt123456",
            "tt0000000",
            "TT1234567",
            "tt1234567 ",
            "tt123456７",
            "",
        ] {
            let mut other = first.clone();
            other.source = SourceId(2);
            other.ids.imdb = Some(ImdbId(value.into()));
            separate(&[first.clone(), other]);
        }
        for value in ["", "0", "-7", "１２", "1a"] {
            let mut other = movie(2);
            other.ids.tvdb = Some(TvdbId(value.into()));
            separate(&[first.clone(), other]);
            let mut invalid = movie(2);
            invalid.ids.tmdb = Some(TmdbId(value.into()));
            separate(&[movie(1), invalid]);
        }
    }

    /// spec: docs/specs/identity.spec.md#evidence
    #[test]
    fn exact_numeric_ids_match_without_collapsing_leading_zeros() {
        let mut first = movie(1);
        first.ids = ExternalIds {
            tmdb: Some(TmdbId("007".into())),
            ..ExternalIds::default()
        };
        let mut other = first.clone();
        other.source = SourceId(2);
        let items = [first.clone(), other.clone()];
        assert_eq!(reconcile(&items), [items.iter().collect::<Vec<_>>()]);
        other.ids.tmdb = Some(TmdbId("7".into()));
        separate(&[first, other]);
    }

    /// spec: docs/specs/identity.spec.md#evidence
    #[test]
    fn coordinates_disambiguate_specials_and_multi_episode_releases() {
        let mut original = movie(1);
        let special = Episode {
            season: 0,
            first: 1,
            last: 2,
        };
        original.kind = Kind::Episode(Some(special));
        original.ids = ExternalIds {
            tvdb: Some(TvdbId("14".into())),
            ..ExternalIds::default()
        };
        let mut copy = original.clone();
        copy.source = SourceId(2);
        let items = [original.clone(), copy.clone()];
        assert_eq!(reconcile(&items), [items.iter().collect::<Vec<_>>()]);
        for episode in [
            Episode {
                season: 1,
                ..special
            },
            Episode {
                first: 2,
                ..special
            },
            Episode { last: 1, ..special },
        ] {
            copy.kind = Kind::Episode(Some(episode));
            separate(&[original.clone(), copy.clone()]);
        }
        for kind in [
            Kind::Episode(None),
            Kind::Episode(Some(Episode {
                first: 0,
                ..special
            })),
            Kind::Episode(Some(Episode {
                first: 3,
                ..special
            })),
            Kind::Other,
        ] {
            original.kind = kind;
            copy.kind = kind;
            separate(&[original.clone(), copy.clone()]);
        }
    }

    /// spec: docs/specs/identity.spec.md#evidence
    #[test]
    fn edition_version_and_year_differences_prevent_grouping() {
        let mut first = movie(1);
        first.edition = Some("Extended".into());
        first.version = Some("Restoration".into());
        let mut second = first.clone();
        second.source = SourceId(2);
        let items = [first.clone(), second.clone()];
        assert_eq!(reconcile(&items), [items.iter().collect::<Vec<_>>()]);
        for other in [
            Candidate {
                year: Some(2024),
                ..second.clone()
            },
            Candidate {
                edition: None,
                ..second.clone()
            },
            Candidate {
                edition: Some("Theatrical".into()),
                ..second.clone()
            },
            Candidate {
                version: None,
                ..second.clone()
            },
            Candidate {
                version: Some("Original".into()),
                ..second.clone()
            },
        ] {
            separate(&[first.clone(), other]);
        }
        first.version = Some(" ".into());
        second.version = Some(" ".into());
        separate(&[first, second]);
    }

    /// spec: docs/specs/identity.spec.md#grouping
    #[test]
    fn refuses_indirect_links_and_conflicting_identifiers_in_every_order() {
        let a = movie(1);
        let mut b = movie(2);
        b.ids.tmdb = Some(TmdbId("12".into()));
        let mut c = movie(3);
        c.ids.tmdb = Some(TmdbId("12".into()));
        for imdb in [None, Some(ImdbId("tt1234567".into()))] {
            c.ids.imdb = imdb;
            let mut items = [a.clone(), b.clone(), c.clone()];
            for _ in 0..items.len() {
                separate(&items);
                items.reverse();
                separate(&items);
                items.reverse();
                items.rotate_left(1);
            }
        }
    }

    /// spec: docs/specs/identity.spec.md#grouping
    #[test]
    fn two_choices_on_one_source_make_the_whole_match_ambiguous() {
        let mut other = movie(1);
        other.title = TitleId::new("43").expect("fixture");
        separate(&[movie(1), movie(2), other]);
    }
}
