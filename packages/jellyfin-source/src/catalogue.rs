//! Ordered library and search results.
//! spec: docs/specs/jellyfin-source.spec.md#library-pages

use super::{Error, Jellyfin, MAX_FIELD, Server, valid_id};
use serde::{
    Deserialize, Deserializer,
    de::{IgnoredAny, MapAccess, SeqAccess, Visitor, value},
};
use serde_json::Value;
use std::{fmt, time::Duration};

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
    #[serde(alias = "CollectionFolder", alias = "UserView", alias = "BoxSet")]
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
    /// Identifies a `BoxSet` independently of its localized display name.
    pub collection: bool,
    /// Picture height from this listing, when supplied.
    pub height: Option<u32>,
    /// Season or album that owns this episode or track.
    pub playback_parent: Option<ItemId>,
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
    /// Stable series identity across season boundaries.
    pub series_id: Option<ItemId>,
    /// Movie franchise identified by the metadata provider.
    pub tmdb_collection: Option<u64>,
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
    /// Confirmed played by this viewer.
    pub watched: bool,
    /// Same-server image endpoint without credentials.
    pub artwork: Option<String>,
    /// First local landscape image for a movie or series.
    pub backdrop: Option<String>,
    /// Tagged title artwork from the item itself.
    pub logo: Option<String>,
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
    /// Raw rows decoded before `Value` map collapse, including unrenderable ones.
    items: Vec<RawRow>,
}

/// Convert 100 ns units, excluding unset and impossible values.
fn duration(value: &Value) -> Option<Duration> {
    const NANOS_PER_TICK: u64 = 100;
    Some(Duration::from_nanos(
        value.as_u64()?.checked_mul(NANOS_PER_TICK)?,
    ))
    .filter(|d| !d.is_zero())
}

/// Ignore missing or blank optional labels.
pub(super) fn label(value: &Value) -> Option<String> {
    let text = value.as_str()?.trim();
    (!text.is_empty()).then(|| text.to_owned())
}

/// Drain every element of an ignored JSON array so streaming stays aligned.
fn drain_seq<'de, A: SeqAccess<'de>>(mut seq: A) -> Result<(), A::Error> {
    while seq.next_element::<IgnoredAny>()?.is_some() {}
    Ok(())
}

/// Parsed state of a single JSON field value, distinguishing absence from malformed input.
#[derive(Debug, PartialEq, Eq)]
enum OptionalField<T> {
    /// Explicit `null` or unset sentinel.
    Absent,
    /// Valid parsed value.
    Value(T),
    /// Non-null value that failed validation.
    Malformed,
}

/// Parse one optional string value, distinguishing `null` from non-string types.
fn optional_string(value: &Value) -> OptionalField<String> {
    match value {
        Value::Null => OptionalField::Absent,
        Value::String(text) => OptionalField::Value(text.clone()),
        Value::Bool(_) | Value::Number(_) | Value::Array(_) | Value::Object(_) => {
            OptionalField::Malformed
        }
    }
}

/// Parse one optional boolean value, distinguishing `null` from non-boolean types.
fn optional_bool(value: &Value) -> OptionalField<bool> {
    match value {
        Value::Null => OptionalField::Absent,
        Value::Bool(flag) => OptionalField::Value(*flag),
        Value::Number(_) | Value::String(_) | Value::Array(_) | Value::Object(_) => {
            OptionalField::Malformed
        }
    }
}

/// Playability classification derived from Jellyfin's `LocationType`.
/// spec: docs/specs/jellyfin-source.spec.md#discovery-collections
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Location {
    /// Local or remote media location (`FileSystem` or `Remote`).
    Playable,
    /// Virtual or offline location without a playable stream.
    Unplayable,
}

/// Parse one optional Jellyfin `LocationType`, distinguishing `null` from unknown values.
fn optional_location(value: &Value) -> OptionalField<Location> {
    match value {
        Value::Null => OptionalField::Absent,
        Value::String(text) => match text.as_str() {
            "FileSystem" | "Remote" => OptionalField::Value(Location::Playable),
            "Virtual" | "Offline" => OptionalField::Value(Location::Unplayable),
            _ => OptionalField::Malformed,
        },
        Value::Bool(_) | Value::Number(_) | Value::Array(_) | Value::Object(_) => {
            OptionalField::Malformed
        }
    }
}

/// Parse one optional unsigned 64-bit integer, distinguishing `null` from malformed input.
fn optional_u64(value: &Value) -> OptionalField<u64> {
    match value {
        Value::Null => OptionalField::Absent,
        Value::Number(number) => number
            .as_u64()
            .map_or(OptionalField::Malformed, OptionalField::Value),
        Value::Bool(_) | Value::String(_) | Value::Array(_) | Value::Object(_) => {
            OptionalField::Malformed
        }
    }
}

/// Parse one optional unsigned 32-bit integer, distinguishing `null` from malformed input.
fn optional_u32(value: &Value) -> OptionalField<u32> {
    match optional_u64(value) {
        OptionalField::Absent => OptionalField::Absent,
        OptionalField::Value(number) => {
            u32::try_from(number).map_or(OptionalField::Malformed, OptionalField::Value)
        }
        OptionalField::Malformed => OptionalField::Malformed,
    }
}

/// Parse one optional release year, treating zero as absent and non-`u16` values as malformed.
fn optional_year(value: &Value) -> OptionalField<u16> {
    match optional_u64(value) {
        OptionalField::Absent | OptionalField::Value(0) => OptionalField::Absent,
        OptionalField::Value(number) => {
            u16::try_from(number).map_or(OptionalField::Malformed, OptionalField::Value)
        }
        OptionalField::Malformed => OptionalField::Malformed,
    }
}

/// Accumulated state across zero or more wire occurrences of one JSON object key.
#[derive(Debug, Default, PartialEq, Eq)]
enum FieldState<T> {
    /// Key has not appeared on this object.
    #[default]
    Unseen,
    /// Key appeared only as `null` or an unset sentinel.
    Absent,
    /// Key appeared with one value (or identical repeats).
    Value(T),
    /// Key carried a malformed value or conflicting repeated occurrences.
    Malformed,
}

impl<T: PartialEq> FieldState<T> {
    /// Merge the next occurrence of this key before any map collapses duplicates.
    fn record(&mut self, next: OptionalField<T>) {
        match (&*self, next) {
            (Self::Unseen | Self::Absent, OptionalField::Absent) => *self = Self::Absent,
            (Self::Unseen, OptionalField::Value(value)) => *self = Self::Value(value),
            (Self::Value(previous), OptionalField::Value(value)) if *previous == value => {}
            (
                Self::Unseen | Self::Absent | Self::Value(_) | Self::Malformed,
                OptionalField::Absent | OptionalField::Value(_) | OptionalField::Malformed,
            ) => *self = Self::Malformed,
        }
    }

    /// Return the unambiguous parsed value, or `None` when unseen, absent or malformed.
    fn value(self) -> Option<T> {
        match self {
            Self::Value(value) => Some(value),
            Self::Unseen | Self::Absent | Self::Malformed => None,
        }
    }

    /// Borrow the unambiguous parsed value when present.
    const fn as_value(&self) -> Option<&T> {
        match self {
            Self::Value(value) => Some(value),
            Self::Unseen | Self::Absent | Self::Malformed => None,
        }
    }

    /// True when the field held a malformed value or conflicting duplicate keys.
    const fn is_malformed(&self) -> bool {
        matches!(self, Self::Malformed)
    }
}

/// Tri-state for one supported external identifier namespace in `ProviderIds`.
/// spec: docs/specs/jellyfin-source.spec.md#library-pages
#[derive(Debug, Default, PartialEq, Eq)]
enum IdSlot {
    /// No entry seen for this namespace.
    #[default]
    Absent,
    /// One raw string (or identical repeats) seen verbatim.
    Value(String),
    /// Conflicting string values or a non-string entry seen.
    Invalid,
}

impl IdSlot {
    /// Record one raw string entry for this namespace before map collapse.
    fn record_str(&mut self, text: &str) {
        match self {
            Self::Absent => *self = Self::Value(text.to_owned()),
            Self::Value(previous) if previous == text => {}
            Self::Value(_) | Self::Invalid => *self = Self::Invalid,
        }
    }

    /// Mark this namespace invalid after seeing a non-string entry.
    fn record_invalid(&mut self) {
        *self = Self::Invalid;
    }

    /// Convert to [`Item`]'s optional ID, mapping invalid entries to `Some("")`.
    fn into_option(self) -> Option<String> {
        match self {
            Self::Absent => None,
            Self::Value(text) => Some(text),
            Self::Invalid => Some(String::new()),
        }
    }
}

/// Item-level external identifiers for validation by the catalogue identity service.
/// spec: docs/specs/jellyfin-source.spec.md#library-pages
#[derive(Debug, Default, PartialEq, Eq)]
struct ExternalIds {
    /// `IMDb` title ID.
    imdb: IdSlot,
    /// `TMDb` ID.
    tmdb: IdSlot,
    /// A movie group identifier, never evidence that two titles match.
    collection: IdSlot,
    /// TVDB ID.
    tvdb: IdSlot,
}

/// Single raw `ProviderIds` value decoded directly from the JSON token stream.
/// spec: docs/specs/jellyfin-source.spec.md#library-pages
#[derive(Debug, PartialEq, Eq)]
enum RawProviderIds {
    /// JSON object inspected in raw wire order without collapsing duplicate keys.
    Object(ExternalIds),
    /// Non-object JSON value (`null`, primitive or array).
    NotObject,
}

impl<'de> Deserialize<'de> for RawProviderIds {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        /// Visitor reading supported `ProviderIds` namespaces in wire order.
        struct ProviderIdsVisitor;

        impl<'de> Visitor<'de> for ProviderIdsVisitor {
            type Value = RawProviderIds;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("any JSON value")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut ids = ExternalIds::default();
                while let Some(key) = map.next_key::<String>()? {
                    let slot = if key.eq_ignore_ascii_case("imdb") {
                        &mut ids.imdb
                    } else if key.eq_ignore_ascii_case("tmdb") {
                        &mut ids.tmdb
                    } else if key.eq_ignore_ascii_case("tmdbcollection") {
                        &mut ids.collection
                    } else if key.eq_ignore_ascii_case("tvdb") {
                        &mut ids.tvdb
                    } else {
                        let _: IgnoredAny = map.next_value()?;
                        continue;
                    };
                    let raw = map.next_value::<Value>()?;
                    if let Some(text) = raw.as_str() {
                        slot.record_str(text);
                    } else {
                        slot.record_invalid();
                    }
                }
                Ok(RawProviderIds::Object(ids))
            }

            fn visit_unit<E>(self) -> Result<Self::Value, E> {
                Ok(RawProviderIds::NotObject)
            }

            fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E> {
                Ok(RawProviderIds::NotObject)
            }

            fn visit_i64<E>(self, _: i64) -> Result<Self::Value, E> {
                Ok(RawProviderIds::NotObject)
            }

            fn visit_u64<E>(self, _: u64) -> Result<Self::Value, E> {
                Ok(RawProviderIds::NotObject)
            }

            fn visit_i128<E>(self, _: i128) -> Result<Self::Value, E> {
                Ok(RawProviderIds::NotObject)
            }

            fn visit_u128<E>(self, _: u128) -> Result<Self::Value, E> {
                Ok(RawProviderIds::NotObject)
            }

            fn visit_f64<E>(self, _: f64) -> Result<Self::Value, E> {
                Ok(RawProviderIds::NotObject)
            }

            fn visit_str<E>(self, _: &str) -> Result<Self::Value, E> {
                Ok(RawProviderIds::NotObject)
            }

            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
                drain_seq(seq)?;
                Ok(RawProviderIds::NotObject)
            }
        }

        deserializer.deserialize_any(ProviderIdsVisitor)
    }
}

/// Accumulated state across zero or more `ProviderIds` keys on one item row.
/// spec: docs/specs/jellyfin-source.spec.md#library-pages
#[derive(Debug, Default)]
enum ProviderIdsField {
    /// No `ProviderIds` key seen yet.
    #[default]
    Unseen,
    /// One object (or identical repeated objects) seen.
    Object(ExternalIds),
    /// Non-object or inconsistent repeated `ProviderIds` seen; withhold all IDs.
    Withheld,
}

impl ProviderIdsField {
    /// Merge one wire occurrence of the item-level `ProviderIds` key.
    fn record(&mut self, next: RawProviderIds) {
        match (&*self, next) {
            (Self::Unseen, RawProviderIds::Object(ids)) => *self = Self::Object(ids),
            (Self::Object(previous), RawProviderIds::Object(next)) if *previous == next => {}
            (
                Self::Unseen | Self::Object(_) | Self::Withheld,
                RawProviderIds::Object(_) | RawProviderIds::NotObject,
            ) => *self = Self::Withheld,
        }
    }

    /// Return the parsed external identifiers, or all absent when withheld.
    fn into_ids(self) -> ExternalIds {
        match self {
            Self::Object(ids) => ids,
            Self::Unseen | Self::Withheld => ExternalIds::default(),
        }
    }
}

/// Single raw `UserData` value decoded directly from the JSON token stream.
/// spec: docs/specs/jellyfin-source.spec.md#discovery-collections
enum RawUserData {
    /// JSON object inspected in raw wire order without collapsing duplicate keys.
    Object {
        /// Positive resume position from `PlaybackPositionTicks`.
        position: Option<Duration>,
        /// Watched flag from `Played`.
        played: FieldState<bool>,
    },
    /// Explicit JSON `null`.
    Null,
    /// Non-object JSON value (primitive or array).
    NotObject,
}

impl<'de> Deserialize<'de> for RawUserData {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        /// Visitor reading `PlaybackPositionTicks` and `Played` in wire order.
        struct UserDataVisitor;

        impl<'de> Visitor<'de> for UserDataVisitor {
            type Value = RawUserData;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("any JSON value")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut position = None;
                let mut played = FieldState::default();
                while let Some(key) = map.next_key::<String>()? {
                    match key.as_str() {
                        "PlaybackPositionTicks" => {
                            position = duration(&map.next_value::<Value>()?);
                        }
                        "Played" => played.record(optional_bool(&map.next_value::<Value>()?)),
                        _ => {
                            let _: IgnoredAny = map.next_value()?;
                        }
                    }
                }
                Ok(RawUserData::Object { position, played })
            }

            fn visit_unit<E>(self) -> Result<Self::Value, E> {
                Ok(RawUserData::Null)
            }

            fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E> {
                Ok(RawUserData::NotObject)
            }

            fn visit_i64<E>(self, _: i64) -> Result<Self::Value, E> {
                Ok(RawUserData::NotObject)
            }

            fn visit_u64<E>(self, _: u64) -> Result<Self::Value, E> {
                Ok(RawUserData::NotObject)
            }

            fn visit_i128<E>(self, _: i128) -> Result<Self::Value, E> {
                Ok(RawUserData::NotObject)
            }

            fn visit_u128<E>(self, _: u128) -> Result<Self::Value, E> {
                Ok(RawUserData::NotObject)
            }

            fn visit_f64<E>(self, _: f64) -> Result<Self::Value, E> {
                Ok(RawUserData::NotObject)
            }

            fn visit_str<E>(self, _: &str) -> Result<Self::Value, E> {
                Ok(RawUserData::NotObject)
            }

            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
                drain_seq(seq)?;
                Ok(RawUserData::NotObject)
            }
        }

        deserializer.deserialize_any(UserDataVisitor)
    }
}

/// Wire fields of one Jellyfin `BaseItemDto` row decoded without `Value` map collapse.
/// spec: docs/specs/jellyfin-source.spec.md#library-pages
#[derive(Default)]
struct RawItem {
    /// A malformed or repeated conflicting dimension is unknown.
    height: FieldState<u32>,
    /// Item identifier; conflicting repeats drop the row.
    id: FieldState<String>,
    /// Trimmed display name.
    name: Option<String>,
    /// Raw Jellyfin `Type` string; conflicting repeats prevent matching.
    raw_type: FieldState<String>,
    /// Fallback folder flag when `Type` maps to `Other`.
    is_folder: bool,
    /// Playability classification from `LocationType`.
    location: FieldState<Location>,
    /// Placeholder flag from `IsPlaceHolder`.
    is_placeholder: FieldState<bool>,
    /// Folder child count; conflicting repeats become unknown rather than zero.
    child_count: FieldState<u64>,
    /// Optional summary text.
    overview: Option<String>,
    /// Optional series title.
    series: Option<String>,
    /// Provider series identity, separate from the season.
    series_id: FieldState<String>,
    /// Optional album title.
    album: Option<String>,
    /// Optional parent album identifier for audio artwork fallback.
    album_id: FieldState<String>,
    /// Season identity for related episodes.
    season_id: FieldState<String>,
    /// Optional parent album artwork tag for audio artwork fallback.
    album_tag: Option<String>,
    /// Credit-order performer labels.
    artists: Vec<String>,
    /// Primary image tag from `ImageTags.Primary`.
    primary_tag: Option<String>,
    /// Title logo, independent of the primary image.
    logo_tag: Option<String>,
    /// Tag for backdrop index zero. Never substitute a tag from a later index.
    backdrop_tag: Option<String>,
    /// Optional release year.
    year: FieldState<u16>,
    /// External provider identifiers.
    provider_ids: ProviderIdsField,
    /// Optional season or disc number.
    parent_index: FieldState<u32>,
    /// Optional episode or track number.
    index: FieldState<u32>,
    /// Optional inclusive multi-episode end bound.
    index_end: FieldState<u32>,
    /// Optional total duration from `RunTimeTicks`.
    duration: Option<Duration>,
    /// Optional resume position from `UserData.PlaybackPositionTicks`.
    position: Option<Duration>,
    /// Watched flag from `UserData.Played`.
    played: FieldState<bool>,
}

impl RawItem {
    /// Decode one raw wire key-value pair into this row.
    fn read_field<'de, A: MapAccess<'de>>(
        &mut self,
        key: &str,
        map: &mut A,
    ) -> Result<(), A::Error> {
        match key {
            "Height" => self
                .height
                .record(optional_u32(&map.next_value::<Value>()?)),
            "Id" => self.id.record(optional_string(&map.next_value::<Value>()?)),
            "Name" => self.name = label(&map.next_value::<Value>()?),
            "Type" => self
                .raw_type
                .record(optional_string(&map.next_value::<Value>()?)),
            "IsFolder" => self.is_folder = map.next_value::<Value>()? == true,
            "LocationType" => self
                .location
                .record(optional_location(&map.next_value::<Value>()?)),
            "IsPlaceHolder" => self
                .is_placeholder
                .record(optional_bool(&map.next_value::<Value>()?)),
            "ChildCount" => self
                .child_count
                .record(optional_u64(&map.next_value::<Value>()?)),
            "Overview" => self.overview = label(&map.next_value::<Value>()?),
            "SeriesName" => self.series = label(&map.next_value::<Value>()?),
            "SeriesId" => self
                .series_id
                .record(optional_string(&map.next_value::<Value>()?)),
            "Album" => self.album = label(&map.next_value::<Value>()?),
            "AlbumId" => {
                self.album_id
                    .record(optional_string(&map.next_value::<Value>()?));
            }
            "SeasonId" => self
                .season_id
                .record(optional_string(&map.next_value::<Value>()?)),
            "AlbumPrimaryImageTag" => self.album_tag = label(&map.next_value::<Value>()?),
            "Artists" => {
                self.artists = map
                    .next_value::<Value>()?
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(label)
                    .collect();
            }
            "BackdropImageTags" => {
                self.backdrop_tag = map
                    .next_value::<Value>()?
                    .as_array()
                    .and_then(|tags| tags.first())
                    .and_then(label);
            }
            "ImageTags" => {
                let tags = map.next_value::<Value>()?;
                self.primary_tag = tags.pointer("/Primary").and_then(label);
                self.logo_tag = tags.pointer("/Logo").and_then(label);
            }
            "ProductionYear" => self.year.record(optional_year(&map.next_value::<Value>()?)),
            "ProviderIds" => self
                .provider_ids
                .record(map.next_value::<RawProviderIds>()?),
            "ParentIndexNumber" => self
                .parent_index
                .record(optional_u32(&map.next_value::<Value>()?)),
            "IndexNumber" => self.index.record(optional_u32(&map.next_value::<Value>()?)),
            "IndexNumberEnd" => self
                .index_end
                .record(optional_u32(&map.next_value::<Value>()?)),
            "RunTimeTicks" => self.duration = duration(&map.next_value::<Value>()?),
            "UserData" => match map.next_value::<RawUserData>()? {
                RawUserData::Object { position, played } => {
                    self.position = position;
                    let next_played = match played {
                        FieldState::Unseen | FieldState::Absent => OptionalField::Absent,
                        FieldState::Value(flag) => OptionalField::Value(flag),
                        FieldState::Malformed => OptionalField::Malformed,
                    };
                    self.played.record(next_played);
                }
                RawUserData::Null => {
                    self.position = None;
                    self.played.record(OptionalField::Absent);
                }
                RawUserData::NotObject => {
                    self.position = None;
                    self.played.record(OptionalField::Malformed);
                }
            },
            _ => {
                let _: IgnoredAny = map.next_value()?;
            }
        }
        Ok(())
    }
}

/// One raw element in a Jellyfin `Items` array, retaining non-objects for cursor counting.
enum RawRow {
    /// Decoded JSON object row.
    Object(Box<RawItem>),
    /// Non-object JSON value dropped during item mapping.
    Unrenderable,
}

impl<'de> Deserialize<'de> for RawRow {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        /// Visitor decoding object rows in wire order and ignoring non-object elements.
        struct RowVisitor;

        impl<'de> Visitor<'de> for RowVisitor {
            type Value = RawRow;

            fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str("any JSON value")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut row = RawItem::default();
                while let Some(key) = map.next_key::<String>()? {
                    row.read_field(&key, &mut map)?;
                }
                Ok(RawRow::Object(Box::new(row)))
            }

            fn visit_unit<E>(self) -> Result<Self::Value, E> {
                Ok(RawRow::Unrenderable)
            }

            fn visit_bool<E>(self, _: bool) -> Result<Self::Value, E> {
                Ok(RawRow::Unrenderable)
            }

            fn visit_i64<E>(self, _: i64) -> Result<Self::Value, E> {
                Ok(RawRow::Unrenderable)
            }

            fn visit_u64<E>(self, _: u64) -> Result<Self::Value, E> {
                Ok(RawRow::Unrenderable)
            }

            fn visit_i128<E>(self, _: i128) -> Result<Self::Value, E> {
                Ok(RawRow::Unrenderable)
            }

            fn visit_u128<E>(self, _: u128) -> Result<Self::Value, E> {
                Ok(RawRow::Unrenderable)
            }

            fn visit_f64<E>(self, _: f64) -> Result<Self::Value, E> {
                Ok(RawRow::Unrenderable)
            }

            fn visit_str<E>(self, _: &str) -> Result<Self::Value, E> {
                Ok(RawRow::Unrenderable)
            }

            fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
                drain_seq(seq)?;
                Ok(RawRow::Unrenderable)
            }
        }

        deserializer.deserialize_any(RowVisitor)
    }
}

/// Post-decode row filter applied after raw cursor advancement.
/// spec: docs/specs/jellyfin-source.spec.md#discovery-collections
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RowFilter {
    /// Keep every renderable row produced by [`item`].
    All,
    /// Keep only playable movies and episodes.
    PlayableVideo,
    /// Keep only watched playable movies and episodes.
    WatchedVideo,
    /// Keep only playable audio tracks.
    PlayableAudio,
}

impl RowFilter {
    /// Return whether a decoded row belongs in the requested collection.
    const fn keeps(
        self,
        kind: Kind,
        location: &FieldState<Location>,
        is_placeholder: &FieldState<bool>,
        played: &FieldState<bool>,
    ) -> bool {
        let location_playable = match location {
            FieldState::Unseen | FieldState::Absent | FieldState::Value(Location::Playable) => true,
            FieldState::Value(Location::Unplayable) | FieldState::Malformed => false,
        };
        let not_placeholder = match is_placeholder {
            FieldState::Unseen | FieldState::Absent | FieldState::Value(false) => true,
            FieldState::Value(true) | FieldState::Malformed => false,
        };
        let playable = location_playable && not_placeholder;
        let is_played = match played {
            FieldState::Value(true) => true,
            FieldState::Unseen
            | FieldState::Absent
            | FieldState::Value(false)
            | FieldState::Malformed => false,
        };
        match self {
            Self::All => true,
            Self::PlayableVideo => playable && matches!(kind, Kind::Movie | Kind::Episode),
            Self::WatchedVideo => {
                playable && is_played && matches!(kind, Kind::Movie | Kind::Episode)
            }
            Self::PlayableAudio => playable && matches!(kind, Kind::Audio),
        }
    }
}

/// Convert a record without trusting any server-supplied URL.
/// spec: docs/specs/jellyfin-source.spec.md#library-pages
fn item(server: &Server, row: RawRow) -> Option<Item> {
    item_with_filter(server, row, RowFilter::All)
}

/// Keep movie grouping metadata separate from the exact title's `TMDb` identifier.
/// spec: docs/specs/jellyfin-source.spec.md#library-pages
fn movie_franchise(kind: Kind, collection: IdSlot) -> Option<u64> {
    let value = collection.into_option()?;
    if kind != Kind::Movie || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    value.parse().ok().filter(|number| *number > 0)
}

/// Preserve the server's folder flag for a previously unseen item type.
fn item_kind(raw: &FieldState<String>, folder: bool) -> Kind {
    let kind = raw.as_value().map_or(Kind::Other, |value| {
        Kind::deserialize(value::StrDeserializer::<value::Error>::new(value)).unwrap_or(Kind::Other)
    });
    if kind == Kind::Other && folder {
        Kind::Folder
    } else {
        kind
    }
}

/// Convert a record and apply a collection filter without changing cursor counts.
/// spec: docs/specs/jellyfin-source.spec.md#library-pages
/// spec: docs/specs/jellyfin-source.spec.md#discovery-collections
fn item_with_filter(server: &Server, row: RawRow, filter: RowFilter) -> Option<Item> {
    let RawRow::Object(boxed) = row else {
        return None;
    };
    let row = *boxed;
    let raw_type = row.raw_type;
    if raw_type.as_value().map(String::as_str) == Some("Folder")
        && row.child_count.as_value() == Some(&0)
    {
        return None;
    }
    let id: ItemId = row.id.value()?.parse().ok()?;
    let title = row.name?;
    let kind = item_kind(&raw_type, row.is_folder);
    if !filter.keeps(kind, &row.location, &row.is_placeholder, &row.played) {
        return None;
    }
    let is_audio = raw_type.as_value().map(String::as_str) == Some("Audio");
    let playback_parent =
        parent_id(kind, row.season_id, row.album_id).filter(|parent| *parent != id);
    let cover = row.primary_tag.map(|tag| (id.clone(), tag)).or_else(|| {
        if !is_audio {
            return None;
        }
        let album = playback_parent.clone()?;
        Some((album, row.album_tag?))
    });
    let artwork = cover.and_then(|(image_id, tag)| {
        let mut url = server
            .endpoint(&format!("Items/{}/Images/Primary", image_id.as_ref()))
            .ok()?;
        // * Only the URL mutation is needed.
        let _ = url.query_pairs_mut().append_pair("tag", &tag);
        Some(url.into())
    });
    let title_image = |name: &str, tag: Option<String>| {
        let tag = tag.filter(|_| matches!(kind, Kind::Movie | Kind::Series))?;
        let mut url = server
            .endpoint(&format!("Items/{}/Images/{name}", id.as_ref()))
            .ok()?;
        // Only mutate the trusted server URL.
        let _ = url.query_pairs_mut().append_pair("tag", &tag);
        Some(String::from(url))
    };
    let backdrop = title_image("Backdrop/0", row.backdrop_tag);
    let logo = title_image("Logo", row.logo_tag);
    let is_episode = kind == Kind::Episode;
    let index_end = if is_episode {
        row.index_end
    } else {
        FieldState::Unseen
    };
    let episode_coords_malformed = is_episode
        && (row.parent_index.is_malformed()
            || row.index.is_malformed()
            || index_end.is_malformed());
    let supports_matching = matches!(kind, Kind::Movie | Kind::Series | Kind::Episode);
    let ids = if supports_matching
        && !raw_type.is_malformed()
        && !row.year.is_malformed()
        && !episode_coords_malformed
    {
        row.provider_ids.into_ids()
    } else {
        ExternalIds::default()
    };
    Some(Item {
        collection: raw_type.as_value().map(String::as_str) == Some("BoxSet"),
        height: row.height.value().filter(|n| *n > 0),
        series_id: row
            .series_id
            .value()
            .and_then(|value| value.parse().ok())
            .filter(|parent| kind == Kind::Episode && *parent != id),
        tmdb_collection: movie_franchise(kind, ids.collection),
        playback_parent,
        id,
        title,
        kind,
        artwork,
        backdrop,
        logo,
        overview: row.overview,
        series: row.series,
        album: row.album,
        artists: row.artists,
        year: row.year.value(),
        imdb: ids.imdb.into_option(),
        tmdb: ids.tmdb.into_option(),
        tvdb: ids.tvdb.into_option(),
        edition: None,
        version: None,
        parent_index: row.parent_index.value(),
        index: row.index.value(),
        index_end: index_end.value(),
        duration: row.duration,
        position: row.position,
        watched: row.played.as_value() == Some(&true),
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
            .into_iter()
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

    /// Read the user's collections across visible libraries.
    /// spec: docs/specs/jellyfin-source.spec.md#library-pages
    /// # Errors
    /// Returns request or response errors.
    pub fn collections(&self, cursor: Option<Cursor>) -> Result<Page, Error> {
        let mut page = self.page(
            "Items",
            &[("IncludeItemTypes", "BoxSet"), ("Recursive", "true")],
            cursor,
        )?;
        page.items.retain(|item| item.collection);
        Ok(page)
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

    /// Revalidate the exact item before resolving a saved playback reference.
    /// spec: docs/specs/jellyfin-source.spec.md#library-pages
    /// # Errors
    /// Rejects failed requests and missing or mismatched entries.
    pub fn queued(&self, id: &ItemId) -> Result<Item, Error> {
        let mut page = self.page(
            "Items",
            &[("Ids", id.as_ref()), ("Recursive", "true")],
            None,
        )?;
        if page.next.is_some() || page.items.len() != 1 {
            return Err(Error::InvalidResponse);
        }
        page.items
            .pop()
            .filter(|item| item.id == *id)
            .ok_or(Error::InvalidResponse)
    }

    /// List the active show's episodes or a verified movie box set without wrapping.
    /// spec: docs/specs/jellyfin-source.spec.md#playback-order
    /// # Errors
    /// Returns request, decoding or pagination errors.
    pub fn playback_order(&self, current: &Item) -> Result<Vec<Item>, Error> {
        let mut items = match current.kind {
            Kind::Episode => {
                let Some(series) = current.series_id.as_ref() else {
                    return Ok(Vec::new());
                };
                self.series_episodes(series)?
            }
            Kind::Movie => {
                let Some(group) = self.movie_collection(&current.id)? else {
                    return Ok(Vec::new());
                };
                Self::ordered_items(
                    |cursor| self.children(&group, cursor),
                    |row| row.kind == Kind::Movie,
                )?
            }
            Kind::Folder
            | Kind::Series
            | Kind::Season
            | Kind::MusicAlbum
            | Kind::MusicArtist
            | Kind::Video
            | Kind::Audio
            | Kind::Other => return Ok(Vec::new()),
        };
        if !items.iter().any(|row| row.id == current.id) {
            items.clear();
        }
        Ok(items)
    }

    /// Read all numbered episodes belonging to a verified series.
    /// spec: docs/specs/jellyfin-source.spec.md#playback-order
    /// # Errors
    /// Returns request, decoding or pagination errors.
    pub fn series_episodes(&self, series: &ItemId) -> Result<Vec<Item>, Error> {
        let path = format!("Shows/{}/Episodes", series.as_ref());
        let mut items = Self::ordered_items(
            |cursor| self.page(&path, &[], cursor),
            |row| {
                row.kind == Kind::Episode
                    && row.series_id.as_ref() == Some(series)
                    && row.parent_index.is_some()
                    && row.index.is_some()
            },
        )?;
        items.sort_by_key(|row| (row.parent_index, row.index));
        Ok(items)
    }

    /// Collect a complete series or movie box set before exposing its order.
    fn ordered_items(
        fetch: impl Fn(Option<Cursor>) -> Result<Page, Error>,
        keep: impl Fn(&Item) -> bool,
    ) -> Result<Vec<Item>, Error> {
        let mut cursor = None;
        let mut items = Vec::new();
        for _ in 0..64 {
            let page = fetch(cursor)?;
            items.extend(page.items.into_iter().filter(&keep));
            cursor = page.next;
            if cursor.is_none() {
                return Ok(items);
            }
        }
        Err(Error::InvalidResponse)
    }

    /// Resolve only a single visible movie box set.
    /// spec: docs/specs/jellyfin-source.spec.md#library-pages
    /// # Errors
    /// Returns request or response errors, including unsupported server versions.
    pub fn movie_collection(&self, id: &ItemId) -> Result<Option<ItemId>, Error> {
        let mut url = self
            .server
            .endpoint(&format!("Items/{}/Collections", id.as_ref()))?;
        let _ = url.query_pairs_mut().append_pair("Limit", "2");
        let records: Records = self.read(url)?;
        let [RawRow::Object(row)] = records.items.as_slice() else {
            return Ok(None);
        };
        if records.total_record_count != 1
            || records.start_index != 0
            || row.raw_type.as_value().map(String::as_str) != Some("BoxSet")
        {
            return Ok(None);
        }
        Ok(row
            .id
            .as_value()
            .and_then(|value| value.parse().ok())
            .filter(|group| group != id))
    }

    /// Load the newest playable items.
    /// spec: docs/specs/jellyfin-source.spec.md#library-pages
    /// spec: docs/specs/jellyfin-source.spec.md#discovery-collections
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

    /// Load recently added playable movies and episodes.
    /// spec: docs/specs/jellyfin-source.spec.md#discovery-collections
    /// # Errors
    /// Returns request or response errors.
    pub fn recent_video(&self, cursor: Option<Cursor>) -> Result<Page, Error> {
        self.page_filtered(
            "Items",
            &[
                ("Recursive", "true"),
                ("SortBy", "DateCreated"),
                ("SortOrder", "Descending"),
                ("IncludeItemTypes", "Movie,Episode"),
                ("ExcludeLocationTypes", "Virtual"),
            ],
            cursor,
            RowFilter::PlayableVideo,
        )
    }

    /// Load watched movies and episodes sorted by recent playback.
    /// spec: docs/specs/jellyfin-source.spec.md#discovery-collections
    /// # Errors
    /// Returns request or response errors.
    pub fn watched(&self, cursor: Option<Cursor>) -> Result<Page, Error> {
        self.page_filtered(
            "Items",
            &[
                ("Recursive", "true"),
                ("Filters", "IsPlayed"),
                ("SortBy", "DatePlayed"),
                ("SortOrder", "Descending"),
                ("IncludeItemTypes", "Movie,Episode"),
                ("ExcludeLocationTypes", "Virtual"),
            ],
            cursor,
            RowFilter::WatchedVideo,
        )
    }

    /// Load recently added playable audio tracks.
    /// spec: docs/specs/jellyfin-source.spec.md#discovery-collections
    /// # Errors
    /// Returns request or response errors.
    pub fn music(&self, cursor: Option<Cursor>) -> Result<Page, Error> {
        self.page_filtered(
            "Items",
            &[
                ("Recursive", "true"),
                ("SortBy", "DateCreated"),
                ("SortOrder", "Descending"),
                ("IncludeItemTypes", "Audio"),
                ("ExcludeLocationTypes", "Virtual"),
            ],
            cursor,
            RowFilter::PlayableAudio,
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
        self.page_filtered(path, params, cursor, RowFilter::All)
    }

    /// Advance over raw rows and apply a collection-specific row filter.
    /// spec: docs/specs/jellyfin-source.spec.md#library-pages
    /// spec: docs/specs/jellyfin-source.spec.md#discovery-collections
    fn page_filtered(
        &self,
        path: &str,
        params: &[(&str, &str)],
        cursor: Option<Cursor>,
        filter: RowFilter,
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
            .into_iter()
            .filter_map(|row| item_with_filter(&self.server, row, filter))
            .collect();
        Ok(Page { items, next })
    }
}

/// Only episodes and tracks can supply a playback parent.
fn parent_id(kind: Kind, season: FieldState<String>, album: FieldState<String>) -> Option<ItemId> {
    match kind {
        Kind::Episode => season.value(),
        Kind::Audio => album.value(),
        Kind::Folder
        | Kind::Series
        | Kind::Season
        | Kind::MusicAlbum
        | Kind::MusicArtist
        | Kind::Movie
        | Kind::Video
        | Kind::Other => None,
    }
    .and_then(|value| value.parse::<ItemId>().ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A backdrop is distinct from its poster and cannot choose a server or path.
    // spec: docs/specs/jellyfin-source.spec.md#library-pages
    #[test]
    fn first_landscape_tag_is_scoped_to_the_title() {
        let server = Server::new("https://example.invalid/media", "tv").unwrap();
        let parse = |kind: &str, tags: Value| {
            let row: RawRow = serde_json::from_value(serde_json::json!({
                "Name":"One","Id":"film","Type":kind,"ImageTags":{"Primary":"poster","Logo":"title&1"},"BackdropImageTags":tags
            })).unwrap();
            item(&server, row).unwrap()
        };
        assert_eq!(parse("Episode", Value::Null).logo, None);
        assert_eq!(
            parse("Series", Value::Null).logo.as_deref(),
            Some("https://example.invalid/media/Items/film/Images/Logo?tag=title%261")
        );
        let film = parse("Movie", serde_json::json!(["a&b", "next"]));
        assert_eq!(
            film.backdrop.as_deref(),
            Some("https://example.invalid/media/Items/film/Images/Backdrop/0?tag=a%26b")
        );
        assert_eq!(
            film.artwork.as_deref(),
            Some("https://example.invalid/media/Items/film/Images/Primary?tag=poster")
        );
        assert_eq!(
            parse("Series", serde_json::json!([null, "b"])).backdrop,
            None
        );
        assert_eq!(parse("Episode", serde_json::json!(["b"])).backdrop, None);
    }

    /// Album artwork uses only the trusted base and a validated album ID.
    #[test]
    fn cover_from_parent_album() {
        let server = Server::new("https://example.invalid/media", "tv").unwrap();
        let valid: RawRow = serde_json::from_slice(
            br#"{"Name":"Song","Id":"track","Type":"Audio","AlbumId":"album","AlbumPrimaryImageTag":"a&b"}"#,
        )
        .unwrap();
        assert_eq!(
            item(&server, valid).unwrap().artwork.as_deref(),
            Some("https://example.invalid/media/Items/album/Images/Primary?tag=a%26b")
        );
        let traversal: RawRow = serde_json::from_slice(
            br#"{"Name":"Song","Id":"track","Type":"Audio","AlbumId":"../private","AlbumPrimaryImageTag":"a&b"}"#,
        )
        .unwrap();
        assert!(item(&server, traversal).unwrap().artwork.is_none());
    }
}
