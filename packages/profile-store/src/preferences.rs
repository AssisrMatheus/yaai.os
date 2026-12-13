//! Per-profile TV presentation and playback preferences.
//! spec: docs/specs/profile-store.spec.md#preferences

use super::{StoreError, storage_error, valid_text};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Supported interface scales in percent.
pub const SCALES: [u16; 3] = [90, 100, 110];
/// Supported grid column counts.
pub const COLUMNS: [u8; 3] = [4, 5, 6];
/// Supported playback speeds in percent.
pub const SPEEDS: [u16; 5] = [75, 100, 125, 150, 175];
/// Home categories in their default order. Each appears exactly once in a saved list.
pub const CATEGORY_KEYS: [&str; 7] = [
    "resume",
    "youtube",
    "subscriptions",
    "later",
    "recent",
    "music",
    "watched",
];
/// Maximum number of named root library shortcuts in one profile.
pub const LIBRARY_LIMIT: usize = 8;
/// Number of categories in the original preference format.
const LEGACY_CATEGORY_COUNT: usize = 6;
/// Maximum custom label length in Unicode scalar values.
pub const LABEL_LIMIT: usize = 32;
/// Maximum stored JSON length in bytes, checked before parsing and by SQLite.
const STORED_LIMIT: usize = 4096;
/// Per-scope cap for ordered rows.
const SHELF_LIMIT: usize = 64;
/// Maximum length of a shelf identifier.
const SHELF_KEY_LIMIT: usize = 128;

/// Stable index in the TV emoji palette.
/// spec: docs/specs/profile-store.spec.md#preferences
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(try_from = "u8")]
pub struct Avatar(u8);

impl TryFrom<u8> for Avatar {
    type Error = StoreError;

    fn try_from(index: u8) -> Result<Self, Self::Error> {
        /// Number of emoji choices understood by this version.
        const AVATAR_COUNT: u8 = 24;
        (index < AVATAR_COUNT)
            .then_some(Self(index))
            .ok_or(StoreError::InvalidPreferences)
    }
}

/// A profile's preferred primary color. Each theme supplies its own palette.
/// spec: docs/specs/profile-store.spec.md#preferences
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PrimaryColor {
    /// Default for new and existing profiles.
    #[default]
    Sea,
    /// Sky blue.
    Sky,
    /// Soft purple.
    Lilac,
    /// Rose pink.
    Rose,
    /// Warm amber.
    Amber,
    /// Coral red.
    Coral,
    /// Bright orange.
    Orange,
    /// Lime green.
    Lime,
    /// Mint green.
    Mint,
    /// Deep teal.
    Teal,
    /// Strong blue.
    Blue,
    /// Violet purple.
    Violet,
    /// Bright pink.
    Pink,
    /// Cool slate.
    Slate,
}

/// How subtitle text separates from the picture. The player supplies the actual colors.
/// spec: docs/specs/profile-store.spec.md#preferences
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SubtitleStyle {
    /// Soft shadow without a box, the default.
    #[default]
    Clear,
    /// Solid dark edge around each glyph.
    Outline,
    /// Translucent dark box behind each line.
    Shaded,
}

/// Subtitle text color.
/// spec: docs/specs/profile-store.spec.md#preferences
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SubtitleColor {
    /// Default.
    #[default]
    White,
    /// High-visibility yellow.
    Yellow,
}

/// Resting height of the subtitle block.
/// spec: docs/specs/profile-store.spec.md#preferences
#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum SubtitlePosition {
    /// Near the bottom of the picture, the default.
    #[default]
    Low,
    /// Clear of text and detail near the bottom edge.
    Raised,
}

/// Require a lowercase string for a subtitle keyword, like [`primary_color`].
/// spec: docs/specs/profile-store.spec.md#preferences
fn keyword<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(input: D) -> Result<T, D::Error> {
    T::deserialize(serde::de::value::StringDeserializer::new(
        String::deserialize(input)?,
    ))
}

/// Require a string even though Serde also accepts externally tagged objects for unit variants.
/// spec: docs/specs/profile-store.spec.md#preferences
fn primary_color<'de, D: serde::Deserializer<'de>>(input: D) -> Result<PrimaryColor, D::Error> {
    PrimaryColor::deserialize(serde::de::value::StringDeserializer::new(
        String::deserialize(input)?,
    ))
}

/// TV settings for one profile. A profile without saved settings reads the defaults.
/// spec: docs/specs/profile-store.spec.md#preferences
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent user toggles, not exclusive states (BP-RUST-003)"
)]
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Preferences {
    /// Interface scale in percent, one of [`SCALES`].
    pub scale: u16,
    /// Grid columns, one of [`COLUMNS`].
    pub columns: u8,
    /// Skip sponsor segments.
    pub sponsorblock: bool,
    /// Replace titles and thumbnails with community versions.
    pub dearrow: bool,
    /// Reduce interface motion.
    pub reduced_motion: bool,
    /// Allow translucent controls. Before this setting existed, viewers used the default.
    #[serde(default = "glass_default")]
    pub liquid_glass: bool,
    /// Primary color identifier, defaulting to sea for older profiles.
    #[serde(default, deserialize_with = "primary_color")]
    pub primary_color: PrimaryColor,
    /// Emoji shown against the viewer's primary color.
    #[serde(default)]
    pub avatar: Avatar,
    /// Show captions when available.
    pub captions: bool,
    /// Preferred subtitle language, or empty to follow the device.
    #[serde(default)]
    pub subtitle_language: String,
    /// Subtitle text size as a percentage of the default size.
    #[serde(default = "subtitle_default")]
    pub subtitle_scale: u16,
    /// Subtitle style, defaulting to clear for older profiles.
    #[serde(default, deserialize_with = "keyword")]
    pub subtitle_style: SubtitleStyle,
    /// Subtitle text color, defaulting to white for older profiles.
    #[serde(default, deserialize_with = "keyword")]
    pub subtitle_color: SubtitleColor,
    /// Subtitle resting position, defaulting to low for older profiles.
    #[serde(default, deserialize_with = "keyword")]
    pub subtitle_position: SubtitlePosition,
    /// Playback speed in percent, one of [`SPEEDS`].
    pub speed: u16,
    /// Home categories in display order, each key from [`CATEGORY_KEYS`] once.
    pub categories: Vec<Category>,
    /// Viewer-defined shelf order by Home surface.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub shelf_orders: BTreeMap<String, Vec<String>>,
}

/// Preserve the default appearance of profiles saved before the glass switch.
const fn glass_default() -> bool {
    true
}

/// Preserve normal text size for older viewers.
const fn subtitle_default() -> u16 {
    100
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            scale: 100,
            columns: 5,
            sponsorblock: false,
            dearrow: false,
            reduced_motion: false,
            liquid_glass: glass_default(),
            primary_color: PrimaryColor::default(),
            avatar: Avatar::default(),
            captions: false,
            subtitle_language: String::new(),
            subtitle_scale: subtitle_default(),
            subtitle_style: SubtitleStyle::default(),
            subtitle_color: SubtitleColor::default(),
            subtitle_position: SubtitlePosition::default(),
            speed: 100,
            shelf_orders: BTreeMap::new(),
            categories: CATEGORY_KEYS
                .iter()
                .map(|key| Category {
                    key: (*key).to_owned(),
                    label: None,
                    visible: true,
                })
                .collect(),
        }
    }
}

/// One home category's placement and presentation.
/// spec: docs/specs/profile-store.spec.md#preferences
#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug)]
#[serde(deny_unknown_fields)]
pub struct Category {
    /// Built-in category or provider-prefixed library digest.
    pub key: String,
    /// Custom name, or `None` for the app's default name.
    pub label: Option<String>,
    /// Whether home shows the category.
    pub visible: bool,
}

/// Only named library fingerprints can extend the fixed set of feeds.
/// spec: docs/specs/profile-store.spec.md#preferences
fn shortcut(category: &Category) -> bool {
    let Some(("plex" | "jellyfin", digest)) = category.key.split_once(':') else {
        return false;
    };
    category.label.is_some()
        && digest.len() == 64
        && digest
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

/// Check every rule against already trimmed labels.
fn valid(preferences: &Preferences) -> bool {
    let mut seen = BTreeSet::new();
    SCALES.contains(&preferences.scale)
        && COLUMNS.contains(&preferences.columns)
        && SPEEDS.contains(&preferences.speed)
        && matches!(preferences.subtitle_scale, 80 | 100 | 120)
        && (preferences.subtitle_language.is_empty()
            || (preferences.subtitle_language.len() == 2
                && preferences
                    .subtitle_language
                    .bytes()
                    .all(|b| b.is_ascii_lowercase())))
        && preferences.shelf_orders.iter().all(|(scope, keys)| {
            matches!(scope.as_str(), "home" | "library" | "videos" | "live")
                && keys.len() <= SHELF_LIMIT
                && keys.iter().all(|key| valid_text(key, SHELF_KEY_LIMIT))
                && keys.iter().collect::<BTreeSet<_>>().len() == keys.len()
        })
        && preferences.categories.len() <= CATEGORY_KEYS.len().saturating_add(LIBRARY_LIMIT)
        && preferences.categories.iter().all(|category| {
            (CATEGORY_KEYS.contains(&category.key.as_str()) || shortcut(category))
                && seen.insert(category.key.as_str())
                && category
                    .label
                    .as_deref()
                    .is_none_or(|label| valid_text(label, LABEL_LIMIT))
        })
        && CATEGORY_KEYS.iter().all(|key| seen.contains(key))
        && preferences
            .categories
            .iter()
            .any(|category| category.visible && CATEGORY_KEYS.contains(&category.key.as_str()))
}

/// Trim custom labels, validate the whole value and encode it for one update.
/// spec: docs/specs/profile-store.spec.md#preferences
pub(super) fn encode(preferences: &Preferences) -> Result<String, StoreError> {
    let mut trimmed = preferences.clone();
    for category in &mut trimmed.categories {
        if let Some(label) = category.label.as_mut() {
            *label = label.trim().to_owned();
        }
    }
    if !valid(&trimmed) {
        return Err(StoreError::InvalidPreferences);
    }
    let json = serde_json::to_string(&trimmed).map_err(storage_error)?;
    // Valid values stay far below the bound; keep the write side symmetric with reads.
    if json.len() > STORED_LIMIT {
        return Err(StoreError::InvalidPreferences);
    }
    Ok(json)
}

/// Parse bounded stored text and return it only when every rule still holds.
/// spec: docs/specs/profile-store.spec.md#preferences
pub(super) fn decode(json: &str) -> Result<Preferences, StoreError> {
    if json.len() > STORED_LIMIT {
        return Err(StoreError::InvalidData);
    }
    let mut preferences: Preferences =
        serde_json::from_str(json).map_err(|_| StoreError::InvalidData)?;
    // The legacy list must be independently usable before adding a visible row.
    if preferences.categories.len() == LEGACY_CATEGORY_COUNT
        && preferences
            .categories
            .iter()
            .any(|category| category.visible)
    {
        preferences.categories.push(Category {
            key: "watched".to_owned(),
            visible: true,
            label: None,
        });
    }
    if valid(&preferences) {
        Ok(preferences)
    } else {
        Err(StoreError::InvalidData)
    }
}

#[cfg(test)]
mod tests {
    //! Disposable SQLite stores verify defaults, isolation, restarts and corruption handling.
    use super::{
        CATEGORY_KEYS, Preferences, PrimaryColor, STORED_LIMIT, SubtitleColor, SubtitlePosition,
        SubtitleStyle,
    };
    use crate::{MIGRATIONS, ProfileStore, StoreError, profile};
    use diesel::{connection::SimpleConnection, prelude::*};
    use diesel_migrations::MigrationHarness;
    use std::path::Path;
    use yaai_services::queue::ProfileId;

    /// Independently open the fixture file to read or corrupt stored rows.
    fn fixture(directory: &Path) -> SqliteConnection {
        let path = directory.join("device.sqlite3");
        SqliteConnection::establish(path.to_str().expect("unicode fixture path"))
            .expect("open fixture")
    }

    /// Write raw column text, returning whether SQLite accepted it.
    fn write_raw(directory: &Path, owner: ProfileId, json: &str) -> bool {
        diesel::update(profile::table.find(i64::try_from(owner.0).expect("fixture id")))
            .set(profile::preferences_json.eq(json))
            .execute(&mut fixture(directory))
            .is_ok()
    }

    /// Non-default values in every field, reordered with a custom label and a hidden category.
    fn custom() -> Preferences {
        let mut preferences = Preferences {
            scale: 110,
            columns: 4,
            sponsorblock: true,
            dearrow: true,
            reduced_motion: true,
            liquid_glass: false,
            primary_color: PrimaryColor::Lilac,
            avatar: super::Avatar(23),
            captions: true,
            subtitle_scale: 120,
            subtitle_language: "pt".to_owned(),
            subtitle_style: SubtitleStyle::Shaded,
            subtitle_color: SubtitleColor::Yellow,
            subtitle_position: SubtitlePosition::Raised,
            speed: 175,
            ..Preferences::default()
        };
        preferences.categories.reverse();
        let _ = preferences
            .shelf_orders
            .insert("home".into(), vec!["later".into(), "library:recent".into()]);
        if let Some(first) = preferences.categories.first_mut() {
            first.label = Some("  Songs ".to_owned());
            first.visible = false;
        }
        preferences
    }

    /// `custom` as it reads back, with the label trimmed.
    fn stored() -> Preferences {
        let mut preferences = custom();
        if let Some(first) = preferences.categories.first_mut() {
            first.label = Some("Songs".to_owned());
        }
        preferences
    }

    /// spec: docs/specs/profile-store.spec.md#preferences
    #[test]
    fn shelf_orders_reject_unknown_scopes_duplicates_and_overflow() {
        for (scope, keys) in [
            ("bad", vec!["recent".to_owned()]),
            ("home", vec!["later".to_owned(); 2]),
            ("library", vec!["x".repeat(super::SHELF_KEY_LIMIT + 1)]),
            (
                "videos",
                (0..=super::SHELF_LIMIT).map(|i| i.to_string()).collect(),
            ),
        ] {
            let mut prefs = Preferences::default();
            let _ = prefs.shelf_orders.insert(scope.to_owned(), keys);
            assert!(super::encode(&prefs).is_err());
        }
    }

    /// spec: docs/specs/profile-store.spec.md#preferences
    #[test]
    fn named_library_shortcuts_cannot_replace_or_hide_every_feed() {
        let mut prefs = Preferences::default();
        let pin = super::Category {
            key: format!("plex:{}", "a".repeat(64)),
            label: Some("TV".to_owned()),
            visible: true,
        };
        prefs.categories.insert(0, pin.clone());
        assert_eq!(
            super::decode(&super::encode(&prefs).expect("shortcut")).expect("read"),
            prefs
        );
        let reject = |key: &str, label: Option<String>| {
            let mut next = prefs.clone();
            next.categories.push(super::Category {
                key: key.to_owned(),
                label,
                visible: true,
            });
            assert!(super::encode(&next).is_err());
        };
        for key in [
            &pin.key,
            "plex:abc",
            &format!("jellyfin:{}", "A".repeat(64)),
            "https://invalid",
        ] {
            reject(key, pin.label.clone());
        }
        reject(&format!("jellyfin:{}", "1".repeat(64)), None);
        for feed in prefs.categories.iter_mut().skip(1) {
            feed.visible = false;
        }
        assert!(super::encode(&prefs).is_err());
        for feed in &mut prefs.categories {
            feed.visible = true;
        }
        for index in 1..super::LIBRARY_LIMIT {
            prefs.categories.push(super::Category {
                key: format!("jellyfin:{index:064x}"),
                ..pin.clone()
            });
        }
        assert!(super::encode(&prefs).is_ok());
        prefs.categories.push(super::Category {
            key: format!("plex:{}", "b".repeat(64)),
            ..pin
        });
        assert!(super::encode(&prefs).is_err());
    }

    /// spec: docs/specs/profile-store.spec.md#preferences
    #[test]
    fn upgrade_only_complete_legacy_categories_in_memory() {
        let mut old = Preferences::default();
        let watched = old.categories.pop().expect("new last category");
        assert_eq!(watched.key, "watched");
        old.categories.reverse();
        let first = old.categories.first_mut().expect("old first category");
        first.label = Some("Albums".to_owned());
        first.visible = false;
        assert!(matches!(
            super::encode(&old),
            Err(StoreError::InvalidPreferences)
        ));
        let read = |value: &Preferences| {
            super::decode(&serde_json::to_string(value).expect("valid fixture"))
        };
        let restored = read(&old).expect("legacy categories");
        let mut expected = old.clone();
        expected.categories.push(watched.clone());
        assert_eq!(restored, expected);
        assert_eq!(read(&restored).expect("already current"), restored);
        let mut missing = old.clone();
        missing.categories[0] = watched;
        assert!(read(&missing).is_err());
        for category in &mut old.categories {
            category.visible = false;
        }
        assert!(read(&old).is_err());
    }

    /// spec: docs/specs/profile-store.spec.md#preferences
    #[test]
    fn defaults_follow_the_spec_and_saves_survive_restart_per_profile() {
        let defaults = Preferences::default();
        assert_eq!(
            (
                defaults.scale,
                defaults.columns,
                defaults.speed,
                defaults.sponsorblock,
                defaults.dearrow,
                defaults.reduced_motion,
                defaults.captions,
            ),
            (100, 5, 100, false, false, false, false)
        );
        assert_eq!(
            defaults
                .categories
                .iter()
                .map(|category| (
                    category.key.as_str(),
                    category.label.as_deref(),
                    category.visible
                ))
                .collect::<Vec<_>>(),
            CATEGORY_KEYS
                .iter()
                .map(|key| (*key, None, true))
                .collect::<Vec<_>>()
        );
        let dir = tempfile::tempdir().expect("temporary data directory");
        let mut store = ProfileStore::open(dir.path()).expect("open");
        let a = store.create("A").expect("first profile").id;
        let b = store.create("B").expect("second profile").id;
        assert_eq!(store.preferences(a).expect("unsaved A"), defaults);
        assert!(defaults.liquid_glass);
        let mut legacy = serde_json::to_value(stored()).expect("encode");
        for key in [
            "liquid_glass",
            "primary_color",
            "avatar",
            "subtitle_scale",
            "subtitle_language",
            "subtitle_style",
            "subtitle_color",
            "subtitle_position",
        ] {
            let _ = legacy.as_object_mut().expect("object").remove(key);
        }
        assert!(write_raw(dir.path(), a, &legacy.to_string()));
        assert_eq!(
            store.preferences(a).expect("legacy"),
            Preferences {
                liquid_glass: true,
                primary_color: PrimaryColor::Sea,
                avatar: super::Avatar::default(),
                subtitle_scale: 100,
                subtitle_language: String::new(),
                subtitle_style: SubtitleStyle::Clear,
                subtitle_color: SubtitleColor::White,
                subtitle_position: SubtitlePosition::Low,
                ..stored()
            }
        );
        legacy["subtitle_style"] = serde_json::json!({ "Outline": null });
        assert!(write_raw(dir.path(), a, &legacy.to_string()));
        assert!(matches!(store.preferences(a), Err(StoreError::InvalidData)));
        legacy["subtitle_style"] = serde_json::json!("neon");
        assert!(write_raw(dir.path(), a, &legacy.to_string()));
        assert!(matches!(store.preferences(a), Err(StoreError::InvalidData)));
        let _ = legacy
            .as_object_mut()
            .expect("object")
            .remove("subtitle_style");
        legacy["liquid_glass"] = serde_json::json!("false");
        assert!(write_raw(dir.path(), a, &legacy.to_string()));
        assert!(matches!(store.preferences(a), Err(StoreError::InvalidData)));
        store.save_preferences(a, &custom()).expect("save A");
        drop(store);
        let mut store = ProfileStore::open(dir.path()).expect("reopen");
        assert_eq!(store.preferences(a).expect("restored A"), stored());
        assert_eq!(store.preferences(b).expect("isolated B"), defaults);
        store.save_preferences(a, &defaults).expect("replace A");
        assert_eq!(store.preferences(a).expect("replaced A"), defaults);
    }

    /// spec: docs/specs/profile-store.spec.md#device-storage
    /// spec: docs/specs/profile-store.spec.md#preferences
    #[test]
    fn picker_keeps_appearance_with_its_owner_and_isolates_invalid_avatars() {
        let dir = tempfile::tempdir().expect("temporary data directory");
        let mut store = ProfileStore::open(dir.path()).expect("open");
        let a = store.create("Same").expect("first profile");
        let b = store.create("Same").expect("second profile");
        store.save_preferences(b.id, &custom()).expect("save B");
        store.rename(b.id, "  B  ").expect("rename B");
        drop(store);
        let mut store = ProfileStore::open(dir.path()).expect("reopen");
        let rows = store.picker().expect("picker");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].profile, a);
        assert_eq!(
            rows[0].appearance.as_ref().expect("new"),
            &crate::Appearance::default()
        );
        assert_eq!(rows[1].profile.id, b.id);
        assert_eq!(rows[1].profile.display_name, "B");
        let saved = rows[1].appearance.as_ref().expect("saved");
        assert_eq!(saved.avatar, super::Avatar(23));
        assert_eq!(saved.primary_color, PrimaryColor::Lilac);

        let mut settings = serde_json::to_value(stored()).expect("stored preferences");
        for index in 0..24 {
            settings["avatar"] = serde_json::json!(index);
            let parsed: Preferences =
                serde_json::from_value(settings.clone()).expect("valid index");
            assert_eq!(
                serde_json::to_value(parsed).expect("saved")["avatar"],
                index
            );
        }
        for invalid in [
            serde_json::json!(-1),
            serde_json::json!(24),
            serde_json::json!(null),
            serde_json::json!("0"),
            serde_json::json!(1.5),
        ] {
            settings["avatar"] = invalid;
            assert!(write_raw(dir.path(), a.id, &settings.to_string()));
            let picker = store.picker().expect("picker with corrupt A");
            assert!(matches!(picker[0].appearance, Err(StoreError::InvalidData)));
            assert!(matches!(
                store.preferences(a.id),
                Err(StoreError::InvalidData)
            ));
            assert_eq!(picker[1].appearance.as_ref().expect("unaffected B"), saved);
        }
    }

    /// spec: docs/specs/profile-store.spec.md#preferences
    #[test]
    fn primary_colors_round_trip_as_lowercase_strings_only() {
        let mut settings = serde_json::to_value(Preferences::default()).expect("defaults");
        assert_eq!(settings["primary_color"], "sea");
        for key in [
            "sea", "sky", "lilac", "rose", "amber", "coral", "orange", "lime", "mint", "teal",
            "blue", "violet", "pink", "slate",
        ] {
            settings["primary_color"] = serde_json::json!(key);
            let parsed: Preferences =
                serde_json::from_value(settings.clone()).expect("TV settings");
            assert_eq!(
                serde_json::to_value(parsed).expect("saved")["primary_color"],
                key
            );
        }
        for invalid in [
            serde_json::json!("Sky"),
            serde_json::json!("navy"),
            serde_json::json!(null),
            serde_json::json!(0),
            serde_json::json!({"sky": null}),
        ] {
            settings["primary_color"] = invalid;
            assert!(serde_json::from_value::<Preferences>(settings.clone()).is_err());
        }
    }

    /// spec: docs/specs/profile-store.spec.md#preferences
    #[test]
    fn migration_reads_old_rows_as_defaults() {
        let mut conn = SqliteConnection::establish(":memory:").expect("disposable store");
        for version in ["20261212000000", "20261212000001", "20261212000002"] {
            let applied = conn.run_next_migration(MIGRATIONS).expect("older schema");
            assert_eq!(applied.to_string(), version);
        }
        let id: i64 = diesel::insert_into(profile::table)
            .values(profile::display_name.eq("Existing"))
            .returning(profile::id)
            .get_result(&mut conn)
            .expect("original profile");
        let mut store = ProfileStore::from_connection(conn).expect("upgrade");
        let owner = ProfileId(id.unsigned_abs());
        assert_eq!(
            store.preferences(owner).expect("old row"),
            Preferences::default()
        );
    }

    /// spec: docs/specs/profile-store.spec.md#preferences
    #[test]
    fn invalid_values_missing_profiles_and_failed_writes_keep_the_saved_value() {
        let dir = tempfile::tempdir().expect("temporary data directory");
        let mut store = ProfileStore::open(dir.path()).expect("open");
        let a = store.create("A").expect("profile").id;
        store.save_preferences(a, &custom()).expect("baseline");
        let change = |edit: &dyn Fn(&mut Preferences)| {
            let mut preferences = Preferences::default();
            edit(&mut preferences);
            preferences
        };
        let label = |text: &str| {
            let text = text.to_owned();
            change(&move |p: &mut Preferences| {
                if let Some(first) = p.categories.first_mut() {
                    first.label = Some(text.clone());
                }
            })
        };
        let rejected = [
            change(&|p| p.scale = 95),
            change(&|p| p.columns = 7),
            change(&|p| p.speed = 200),
            change(&|p| p.subtitle_scale = 200),
            change(&|p| p.subtitle_language = "en-US".to_owned()),
            change(&|p| p.subtitle_language = "é".to_owned()),
            change(&|p| p.categories.iter_mut().for_each(|c| c.visible = false)),
            change(&|p| drop(p.categories.pop())),
            change(&|p| p.categories.push(p.categories[0].clone())),
            change(&|p| {
                if let Some(last) = p.categories.last_mut() {
                    last.key = "resume".to_owned();
                }
            }),
            change(&|p| {
                if let Some(last) = p.categories.last_mut() {
                    last.key = "trending".to_owned();
                }
            }),
            label("   "),
            label("a\tb"),
            label(&"é".repeat(33)),
        ];
        for preferences in rejected {
            assert!(matches!(
                store.save_preferences(a, &preferences),
                Err(StoreError::InvalidPreferences)
            ));
        }
        for id in [ProfileId(999), ProfileId(u64::MAX)] {
            assert!(matches!(
                store.preferences(id),
                Err(StoreError::MissingProfile)
            ));
            assert!(matches!(
                store.save_preferences(id, &Preferences::default()),
                Err(StoreError::MissingProfile)
            ));
        }
        // Fixture trigger forces SQLite to abort the update.
        fixture(dir.path())
            .batch_execute(
                "CREATE TRIGGER fail_preferences BEFORE UPDATE OF preferences_json ON profile \
                 BEGIN SELECT RAISE(ABORT, 'fixture'); END;",
            )
            .expect("failure trigger");
        assert!(matches!(
            store.save_preferences(a, &Preferences::default()),
            Err(StoreError::Storage(_))
        ));
        assert_eq!(store.preferences(a).expect("kept after failures"), stored());
        fixture(dir.path())
            .batch_execute("DROP TRIGGER fail_preferences;")
            .expect("drop trigger");
        let longest = label(&"é".repeat(32));
        store.save_preferences(a, &longest).expect("32 characters");
        assert_eq!(store.preferences(a).expect("longest"), longest);
    }

    /// spec: docs/specs/profile-store.spec.md#preferences
    #[test]
    fn corrupt_rows_fail_closed_without_reset_or_crossing_profiles() {
        let dir = tempfile::tempdir().expect("temporary data directory");
        let mut store = ProfileStore::open(dir.path()).expect("open");
        let a = store.create("A").expect("first profile").id;
        let b = store.create("B").expect("second profile").id;
        store.save_preferences(b, &custom()).expect("save B");
        let valid = serde_json::to_string(&stored()).expect("fixture json");
        let corrupt = [
            "{}".to_owned(),
            valid.replacen('{', r#"{"extra":1,"#, 1),
            valid.replacen(r#""scale":110"#, r#""scale":120"#, 1),
            valid.replacen(r#""lilac""#, r#""unknown""#, 1),
            valid.replacen(r#""columns":4"#, r#""columns":300"#, 1),
            valid.replacen(r#""music""#, r#""resume""#, 1),
            valid.replacen(r#""Songs""#, r#"" Songs""#, 1),
            valid.replace(r#""visible":true"#, r#""visible":false"#),
        ];
        for json in &corrupt {
            assert!(write_raw(dir.path(), a, json), "fixture accepted");
            assert!(matches!(store.preferences(a), Err(StoreError::InvalidData)));
            let raw: Option<String> = profile::table
                .find(i64::try_from(a.0).expect("A id"))
                .select(profile::preferences_json)
                .first(&mut fixture(dir.path()))
                .expect("raw column");
            assert_eq!(raw.as_deref(), Some(json.as_str()), "read never resets");
        }
        let oversized = format!(r#"{{"pad":"{}"}}"#, "x".repeat(STORED_LIMIT));
        for json in ["[]", "not json", oversized.as_str()] {
            assert!(!write_raw(dir.path(), a, json), "SQLite rejects {json:.8}");
        }
        assert!(matches!(
            super::decode(&oversized),
            Err(StoreError::InvalidData)
        ));
        assert_eq!(store.preferences(b).expect("unaffected B"), stored());
        store
            .save_preferences(a, &Preferences::default())
            .expect("explicit save replaces corrupt value");
        assert_eq!(
            store.preferences(a).expect("repaired"),
            Preferences::default()
        );
    }
}
