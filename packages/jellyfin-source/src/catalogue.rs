//! Ordered library and search results.
//! spec: docs/specs/jellyfin-source.spec.md#library-pages

use super::{Error, Jellyfin, MAX_FIELD, Server, valid_id};
use serde::Deserialize;
use serde_json::Value;
use std::time::Duration;

/// Number of raw records requested at once.
const PAGE_SIZE: u32 = 50;

/// A source identifier validated before use in an endpoint.
/// spec: docs/specs/jellyfin-source.spec.md#library-pages
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ItemId(String);

impl AsRef<str> for ItemId {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl std::str::FromStr for ItemId {
    type Err = Error;
    fn from_str(value: &str) -> Result<Self, Error> {
        if !valid_id(value) {
            return Err(Error::InvalidInput);
        }
        Ok(Self(value.to_owned()))
    }
}

/// A continuation for the same collection and query.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cursor(u32);

/// A single ordered batch. A filtered page can be empty with a continuation.
/// spec: docs/specs/jellyfin-source.spec.md#library-pages
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// Renderable items in server order.
    pub items: Vec<Item>,
    /// Absent on the last page.
    pub next: Option<Cursor>,
}

/// Navigation and playback possibilities.
/// spec: docs/specs/jellyfin-source.spec.md#library-pages
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
pub enum Kind {
    /// Library or directory.
    #[serde(alias = "CollectionFolder", alias = "UserView")]
    Folder,
    /// Television show.
    Series,
    /// Season in a show.
    Season,
    /// Music album.
    MusicAlbum,
    /// Artist folder.
    MusicArtist,
    /// Film.
    Movie,
    /// Television episode.
    Episode,
    /// Other video.
    #[serde(alias = "MusicVideo")]
    Video,
    /// Musical track.
    Audio,
    /// Other non-playable metadata.
    #[serde(other)]
    Other,
}

/// Metadata shared by browsing, recent, resume and search.
/// spec: docs/specs/jellyfin-source.spec.md#library-pages
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// Provider identity.
    pub id: ItemId,
    /// Nonblank display name.
    pub title: String,
    /// How this item can be opened.
    pub kind: Kind,
    /// Summary when supplied.
    pub overview: Option<String>,
    /// Series name for episodes.
    pub series: Option<String>,
    /// Name of the containing album.
    pub album: Option<String>,
    /// Performers in credit order.
    pub artists: Vec<String>,
    /// Original release year.
    pub year: Option<u16>,
    /// Item `IMDb` ID as supplied; conflicting or non-string entries become an invalid empty string.
    pub imdb: Option<String>,
    /// Item `TMDb` ID with the same conflict and malformed-entry rule.
    pub tmdb: Option<String>,
    /// Item TVDB ID with the same conflict and malformed-entry rule.
    pub tvdb: Option<String>,
    /// Comparable edition label, unavailable from Jellyfin.
    pub edition: Option<String>,
    /// Comparable release version label, unavailable from Jellyfin.
    pub version: Option<String>,
    /// Season or disc number.
    pub parent_index: Option<u32>,
    /// Episode or track number.
    pub index: Option<u32>,
    /// Inclusive final episode number for multi-episode files when supplied.
    pub index_end: Option<u32>,
    /// Total running time.
    pub duration: Option<Duration>,
    /// Saved position for this user.
    pub position: Option<Duration>,
    /// Same-server image endpoint without credentials.
    pub artwork: Option<String>,
}

/// Shared envelope for catalogue endpoints.
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Records {
    /// Actual offset returned.
    #[serde(default)]
    start_index: u32,
    /// Total before paging.
    total_record_count: u32,
    /// Raw rows including unrenderable ones.
    items: Vec<Value>,
}

/// Convert 100 ns units, excluding unset and impossible values.
fn duration(value: &Value) -> Option<Duration> {
    const NANOS_PER_TICK: u64 = 100;
    Some(Duration::from_nanos(
        value.as_u64()?.checked_mul(NANOS_PER_TICK)?,
    ))
    .filter(|d| !d.is_zero())
}

/// Item-level external identifiers for validation by the catalogue identity service.
/// spec: docs/specs/jellyfin-source.spec.md#library-pages
#[derive(Debug, Default)]
struct ExternalIds {
    /// `IMDb` title ID.
    imdb: Option<String>,
    /// `TMDb` ID.
    tmdb: Option<String>,
    /// TVDB ID.
    tvdb: Option<String>,
}

impl ExternalIds {
    /// Extract supported namespaces without dropping malformed or conflicting entries.
    /// spec: docs/specs/jellyfin-source.spec.md#library-pages
    fn parse(value: Option<&Value>) -> Self {
        let Some(entries) = value.and_then(Value::as_object) else {
            return Self::default();
        };
        let mut ids = Self::default();
        for (key, raw) in entries {
            let slot = if key.eq_ignore_ascii_case("imdb") {
                &mut ids.imdb
            } else if key.eq_ignore_ascii_case("tmdb") {
                &mut ids.tmdb
            } else if key.eq_ignore_ascii_case("tvdb") {
                &mut ids.tvdb
            } else {
                continue;
            };
            match raw.as_str() {
                Some(text) => match slot {
                    Some(previous) if previous != text => previous.clear(),
                    Some(_) => {}
                    None => *slot = Some(text.to_owned()),
                },
                None => *slot = Some(String::new()),
            }
        }
        ids
    }
}

/// Parsed state of an optional field whose malformed value must block matching.
enum OptionalField<T> {
    /// Missing, null, or explicitly unset.
    Absent,
    /// Valid parsed value.
    Value(T),
    /// Non-null value that failed validation.
    Malformed,
}

impl<T> OptionalField<T> {
    /// Return the parsed value, or `None` when absent or malformed.
    fn value(self) -> Option<T> {
        match self {
            Self::Value(value) => Some(value),
            Self::Absent | Self::Malformed => None,
        }
    }

    /// True when the field held a non-null malformed value.
    const fn is_malformed(&self) -> bool {
        matches!(self, Self::Malformed)
    }
}

/// Parse an optional unsigned 32-bit integer, distinguishing absence from malformed input.
fn optional_u32(value: Option<&Value>) -> OptionalField<u32> {
    match value {
        None | Some(Value::Null) => OptionalField::Absent,
        Some(raw) => raw
            .as_u64()
            .and_then(|v| u32::try_from(v).ok())
            .map_or(OptionalField::Malformed, OptionalField::Value),
    }
}

/// Parse an optional release year, treating zero as absent and non-`u16` values as malformed.
fn optional_year(value: Option<&Value>) -> OptionalField<u16> {
    match value {
        None | Some(Value::Null) => OptionalField::Absent,
        Some(raw) => match raw.as_u64().and_then(|v| u16::try_from(v).ok()) {
            Some(0) => OptionalField::Absent,
            Some(year) => OptionalField::Value(year),
            None => OptionalField::Malformed,
        },
    }
}

/// Ignore missing or blank optional labels.
pub(super) fn label(value: &Value) -> Option<String> {
    let text = value.as_str()?.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// Convert a record without trusting any server-supplied URL.
/// spec: docs/specs/jellyfin-source.spec.md#library-pages
fn item(server: &Server, row: &Value) -> Option<Item> {
    if row["Type"] == "Folder" && row["ChildCount"].as_u64() == Some(0) {
        return None;
    }
    let id: ItemId = row["Id"].as_str()?.parse().ok()?;
    let title = label(&row["Name"])?;
    let cover = row
        .pointer("/ImageTags/Primary")
        .and_then(label)
        .map(|tag| (id.clone(), tag))
        .or_else(|| {
            if row["Type"] != "Audio" {
                return None;
            }
            let album: ItemId = row["AlbumId"].as_str()?.parse().ok()?;
            Some((album, label(&row["AlbumPrimaryImageTag"])?))
        });
    let artwork = cover.and_then(|(image_id, tag)| {
        let mut url = server
            .endpoint(&format!("Items/{}/Images/Primary", image_id.as_ref()))
            .ok()?;
        // * Only the URL mutation is needed.
        let _ = url.query_pairs_mut().append_pair("tag", &tag);
        Some(url.into())
    });
    let kind = Kind::deserialize(&row["Type"]).unwrap_or(Kind::Other);
    let kind = if kind == Kind::Other && row["IsFolder"] == true {
        Kind::Folder
    } else {
        kind
    };
    let year = optional_year(row.get("ProductionYear"));
    let index_end = if kind == Kind::Episode {
        optional_u32(row.get("IndexNumberEnd"))
    } else {
        OptionalField::Absent
    };
    let supports_matching = matches!(kind, Kind::Movie | Kind::Series | Kind::Episode);
    let ids = if supports_matching && !year.is_malformed() && !index_end.is_malformed() {
        ExternalIds::parse(row.get("ProviderIds"))
    } else {
        ExternalIds::default()
    };
    Some(Item {
        id,
        title,
        kind,
        artwork,
        overview: label(&row["Overview"]),
        series: label(&row["SeriesName"]),
        album: label(&row["Album"]),
        artists: row["Artists"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(label)
            .collect(),
        year: year.value(),
        imdb: ids.imdb,
        tmdb: ids.tmdb,
        tvdb: ids.tvdb,
        edition: None,
        version: None,
        parent_index: row["ParentIndexNumber"]
            .as_u64()
            .and_then(|v| u32::try_from(v).ok()),
        index: row["IndexNumber"]
            .as_u64()
            .and_then(|v| u32::try_from(v).ok()),
        index_end: index_end.value(),
        duration: duration(&row["RunTimeTicks"]),
        position: row
            .pointer("/UserData/PlaybackPositionTicks")
            .and_then(duration),
    })
}

impl Jellyfin {
    /// List all user-visible libraries.
    /// spec: docs/specs/jellyfin-source.spec.md#library-pages
    /// # Errors
    /// Returns request or response errors.
    pub fn libraries(&self) -> Result<Vec<Item>, Error> {
        let records: Records = self.read(self.server.endpoint("UserViews")?)?;
        Ok(records
            .items
            .iter()
            .filter_map(|row| item(&self.server, row))
            .collect())
    }

    /// Browse one level, including shows, seasons and albums.
    /// spec: docs/specs/jellyfin-source.spec.md#library-pages
    /// # Errors
    /// Returns request or response errors.
    pub fn children(&self, parent: &ItemId, cursor: Option<Cursor>) -> Result<Page, Error> {
        self.page(
            "Items",
            &[("ParentId", parent.as_ref()), ("Recursive", "false")],
            cursor,
        )
    }

    /// Search all libraries for a nonblank term.
    /// spec: docs/specs/jellyfin-source.spec.md#library-pages
    /// # Errors
    /// Returns invalid input, request or response errors.
    pub fn search(&self, term: &str, cursor: Option<Cursor>) -> Result<Page, Error> {
        if term.trim().is_empty() || term.len() > MAX_FIELD {
            return Err(Error::InvalidInput);
        }
        self.page(
            "Items",
            &[("SearchTerm", term.trim()), ("Recursive", "true")],
            cursor,
        )
    }

    /// Load the newest playable items.
    /// spec: docs/specs/jellyfin-source.spec.md#library-pages
    /// # Errors
    /// Returns request or response errors.
    pub fn recent(&self, cursor: Option<Cursor>) -> Result<Page, Error> {
        self.page(
            "Items",
            &[
                ("Recursive", "true"),
                ("SortBy", "DateCreated"),
                ("SortOrder", "Descending"),
                ("IncludeItemTypes", "Movie,Episode,Video,MusicVideo,Audio"),
            ],
            cursor,
        )
    }

    /// Load this user's unfinished items.
    /// spec: docs/specs/jellyfin-source.spec.md#library-pages
    /// # Errors
    /// Returns request or response errors.
    pub fn resume(&self, cursor: Option<Cursor>) -> Result<Page, Error> {
        self.page("UserItems/Resume", &[], cursor)
    }

    /// Advance over raw rows before filtering.
    /// spec: docs/specs/jellyfin-source.spec.md#library-pages
    fn page(
        &self,
        path: &str,
        params: &[(&str, &str)],
        cursor: Option<Cursor>,
    ) -> Result<Page, Error> {
        let start = cursor.map_or(0, |c| c.0);
        let mut url = self.server.endpoint(path)?;
        // * Only the URL mutation is needed.
        let _ = url
            .query_pairs_mut()
            .extend_pairs(params)
            .append_pair("Fields", "Overview,ChildCount,ProviderIds")
            .append_pair("EnableUserData", "true")
            .append_pair("StartIndex", &start.to_string())
            .append_pair("Limit", &PAGE_SIZE.to_string());
        let records: Records = self.read(url)?;
        let count = u32::try_from(records.items.len()).map_err(|_| Error::InvalidResponse)?;
        if records.start_index != start || count > PAGE_SIZE {
            return Err(Error::InvalidResponse);
        }
        let end = start.checked_add(count).ok_or(Error::InvalidResponse)?;
        let next = (count != 0 && end < records.total_record_count).then_some(Cursor(end));
        let items = records
            .items
            .iter()
            .filter_map(|row| item(&self.server, row))
            .collect();
        Ok(Page { items, next })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Album artwork uses only the trusted base and a validated album ID.
    #[test]
    fn cover_from_parent_album() {
        let server = Server::new("https://example.invalid/media", "tv").unwrap();
        let mut row = serde_json::json!({"Name":"Song","Id":"track","Type":"Audio","AlbumId":"album","AlbumPrimaryImageTag":"a&b"});
        assert_eq!(
            item(&server, &row).unwrap().artwork.as_deref(),
            Some("https://example.invalid/media/Items/album/Images/Primary?tag=a%26b")
        );
        row["AlbumId"] = Value::String("../private".into());
        assert!(item(&server, &row).unwrap().artwork.is_none());
    }
}
