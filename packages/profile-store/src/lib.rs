//! Device profiles, provider grants, playback queues, queue labels, recent searches and TV
//! preferences for the database worker.
//! spec: docs/specs/profile-store.spec.md
//!
//! One worker serializes calls. The app supplies its private data directory.
//! Opening runs migrations, listing visits each profile once, and a queue
//! read or write processes one full snapshot. Errors never trigger fallback.

pub mod grants;
mod labels;
pub mod preferences;
mod queue;
pub mod youtube_client;

use diesel::{connection::SimpleConnection, prelude::*};
use diesel_migrations::{EmbeddedMigrations, MigrationHarness, embed_migrations};
use libsqlite3_sys as _;
use std::{fmt, fs, path::Path};
use yaai_services::queue::{EntryId, ProfileId, Queue, QueueError};

use preferences::{Avatar, Preferences, PrimaryColor};

/// Profile migrations share the device store's version history.
const MIGRATIONS: EmbeddedMigrations = embed_migrations!();
/// Maximum name length in Unicode scalar values.
const NAME_LIMIT: usize = 64;
/// Maximum query length in Unicode scalar values.
const SEARCH_LIMIT: usize = 256;
/// Maximum retained searches for one profile.
const HISTORY_LIMIT: usize = 20;

// spec: docs/specs/profile-store.spec.md#device-storage
diesel::table! {
    /// Permanent device profiles.
    profile (id) {
        /// Stable identity assigned on creation.
        id -> BigInt,
        /// Name displayed by the picker.
        display_name -> Text,
        /// Complete queue snapshot, when previously saved.
        queue_json -> Nullable<Text>,
        /// Recent searches, newest first.
        searches_json -> Text,
        /// Display labels matching `queue_json`, when saved with it.
        queue_labels_json -> Nullable<Text>,
        /// TV preferences, when saved.
        preferences_json -> Nullable<Text>,
    }
}

/// Profile picker data excludes playback and search history.
/// spec: docs/specs/profile-store.spec.md#device-storage
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Profile {
    /// Stable device identity.
    pub id: ProfileId,
    /// Trimmed name chosen by the user.
    pub display_name: String,
}

/// The only preferences visible before a viewer selects a profile.
/// spec: docs/specs/profile-store.spec.md#preferences
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Appearance {
    /// Stable emoji choice.
    pub avatar: Avatar,
    /// Shared avatar and interface color.
    pub primary_color: PrimaryColor,
}

/// Keep other profiles reachable if one viewer's preferences cannot be decoded.
/// spec: docs/specs/profile-store.spec.md#device-storage
#[derive(Debug)]
pub struct PickerProfile {
    /// Stable identity and display name.
    pub profile: Profile,
    /// Invalid data is distinct from an unsaved profile's default appearance.
    pub appearance: Result<Appearance, StoreError>,
}

/// Recoverable failures. Diagnostics omit paths, profile data and queries.
/// spec: docs/specs/profile-store.spec.md#device-storage
#[derive(thiserror::Error)]
pub enum StoreError {
    /// Name outside the supported range.
    #[error("enter a profile name of 1 to 64 characters without control characters")]
    InvalidName,
    /// Labels missing, duplicated, invalid or not matching the queue entries.
    #[error("label each queue entry once with 1 to 512 characters without control characters")]
    InvalidLabel,
    /// Preferences outside the supported values.
    #[error(
        "choose supported preferences with each category once, one visible, and labels of 1 to 32 characters without control characters"
    )]
    InvalidPreferences,
    /// Invalid history entry.
    #[error("enter a search of 1 to 256 characters without control characters")]
    InvalidSearch,
    /// A grant contains invalid or missing session details.
    #[error("invalid provider grant, sign in again")]
    InvalidGrant,
    /// Profile absent or ID outside the device range.
    #[error("profile missing, reload the profile list")]
    MissingProfile,
    /// A stored value failed validation.
    #[error("invalid stored data, check the profile backup")]
    InvalidData,
    /// A snapshot is invalid or belongs to another profile.
    #[error("queue validation failed, reload the active profile")]
    Queue(#[from] QueueError),
    /// The composition root did not supply an absolute Unicode path.
    #[error("supply an absolute application data directory")]
    InvalidDirectory,
    /// File, connection, migration or query failure.
    #[error("device store unavailable, check storage and retry")]
    Storage(#[source] Box<dyn std::error::Error + Send + Sync>),
}

impl fmt::Debug for StoreError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl From<diesel::result::Error> for StoreError {
    fn from(error: diesel::result::Error) -> Self {
        if matches!(error, diesel::result::Error::NotFound) {
            Self::MissingProfile
        } else {
            storage_error(error)
        }
    }
}

/// Preserve the underlying cause without printing it.
fn storage_error(error: impl std::error::Error + Send + Sync + 'static) -> StoreError {
    StoreError::Storage(Box::new(error))
}

/// Repository owned by the device database worker.
/// spec: docs/specs/profile-store.spec.md#device-storage
pub struct ProfileStore {
    /// Fully migrated connection used only on the worker.
    connection: SqliteConnection,
}

impl fmt::Debug for ProfileStore {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProfileStore").finish_non_exhaustive()
    }
}

/// Validate the shared rules after trimming without allocating a copy.
fn valid_text(value: &str, limit: usize) -> bool {
    !value.is_empty()
        && value.trim() == value
        && !value.contains(char::is_control)
        && value.chars().count() <= limit
}

/// Translate an active profile ID without narrowing silently.
fn key(owner: ProfileId) -> Result<i64, StoreError> {
    i64::try_from(owner.0).map_err(|_| StoreError::MissingProfile)
}

/// Reject invalid profile picker data, even if it came from a prior installation.
fn read_profile((id, display_name): (i64, String)) -> Result<Profile, StoreError> {
    if !id.is_positive() || !valid_text(&display_name, NAME_LIMIT) {
        return Err(StoreError::InvalidData);
    }
    Ok(Profile {
        id: ProfileId(id.unsigned_abs()),
        display_name,
    })
}

/// Require a matching row for a profile update.
fn updated(count: usize) -> Result<(), StoreError> {
    match count {
        1 => Ok(()),
        _ => Err(StoreError::MissingProfile),
    }
}

/// Restrict access before SQLite opens the file, including on upgrade.
#[cfg(unix)]
fn restrict_file(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .mode(0o600)
        .open(path)?;
    file.set_permissions(fs::Permissions::from_mode(0o600))
}

impl ProfileStore {
    /// Open the device store under the platform's private application data directory.
    /// spec: docs/specs/profile-store.spec.md#device-storage
    ///
    /// # Errors
    ///
    /// Rejects relative or non-Unicode paths and reports setup or migration failures.
    pub fn open(directory: &Path) -> Result<Self, StoreError> {
        if !directory.is_absolute() {
            return Err(StoreError::InvalidDirectory);
        }
        let path = directory.join("device.sqlite3");
        let filename = path.to_str().ok_or(StoreError::InvalidDirectory)?;
        fs::create_dir_all(directory).map_err(storage_error)?;
        #[cfg(unix)]
        restrict_file(&path).map_err(storage_error)?;
        Self::from_connection(SqliteConnection::establish(filename).map_err(storage_error)?)
    }

    /// Configure a worker-supplied connection to the private device store.
    /// spec: docs/specs/profile-store.spec.md#device-storage
    ///
    /// # Errors
    ///
    /// Reports setup or migration failures.
    pub fn from_connection(mut connection: SqliteConnection) -> Result<Self, StoreError> {
        // SQLite connection pragmas have no typed query equivalent.
        connection.batch_execute(
            "PRAGMA foreign_keys = ON; PRAGMA secure_delete = ON; PRAGMA busy_timeout = 5000;",
        )?;
        let _ = connection
            .run_pending_migrations(MIGRATIONS)
            .map_err(StoreError::Storage)?; // Only completion matters.
        Ok(Self { connection })
    }

    /// Create an independent profile, even if another profile shares the name.
    /// spec: docs/specs/profile-store.spec.md#device-storage
    ///
    /// # Errors
    ///
    /// Rejects invalid names and reports storage failures.
    pub fn create(&mut self, name: &str) -> Result<Profile, StoreError> {
        let name = name.trim();
        if !valid_text(name, NAME_LIMIT) {
            return Err(StoreError::InvalidName);
        }
        let row = diesel::insert_into(profile::table)
            .values(profile::display_name.eq(name))
            .returning((profile::id, profile::display_name))
            .get_result(&mut self.connection)?;
        read_profile(row)
    }

    /// List profiles in creation order.
    /// spec: docs/specs/profile-store.spec.md#device-storage
    ///
    /// # Errors
    ///
    /// Reports invalid stored data or storage failures.
    pub fn list(&mut self) -> Result<Vec<Profile>, StoreError> {
        profile::table
            .order(profile::id.asc())
            .select((profile::id, profile::display_name))
            .load(&mut self.connection)?
            .into_iter()
            .map(read_profile)
            .collect()
    }

    /// Read the profile picker in creation order in one query.
    /// spec: docs/specs/profile-store.spec.md#device-storage
    ///
    /// # Errors
    ///
    /// Reports invalid profile identities and storage errors. Preference errors stay on the row.
    pub fn picker(&mut self) -> Result<Vec<PickerProfile>, StoreError> {
        profile::table
            .order(profile::id.asc())
            .select((
                profile::id,
                profile::display_name,
                profile::preferences_json,
            ))
            .load::<(i64, String, Option<String>)>(&mut self.connection)?
            .into_iter()
            .map(|(id, name, data)| {
                let appearance = data.as_deref().map_or_else(
                    || Ok(Appearance::default()),
                    |json| {
                        preferences::decode(json).map(|prefs| Appearance {
                            avatar: prefs.avatar,
                            primary_color: prefs.primary_color,
                        })
                    },
                );
                Ok(PickerProfile {
                    profile: read_profile((id, name))?,
                    appearance,
                })
            })
            .collect()
    }

    /// Change only the profile's display name.
    /// spec: docs/specs/profile-store.spec.md#device-storage
    ///
    /// # Errors
    ///
    /// Reports an invalid name, missing profile or storage failure.
    pub fn rename(&mut self, owner: ProfileId, name: &str) -> Result<(), StoreError> {
        let name = name.trim();
        if !valid_text(name, NAME_LIMIT) {
            return Err(StoreError::InvalidName);
        }
        updated(
            diesel::update(profile::table.find(key(owner)?))
                .set(profile::display_name.eq(name))
                .execute(&mut self.connection)?,
        )
    }

    /// Save order, selection and failure flags together, retiring any saved labels.
    /// spec: docs/specs/profile-store.spec.md#queue
    /// spec: docs/specs/profile-store.spec.md#queue-labels
    ///
    /// # Errors
    ///
    /// Rejects a different owner and reports a missing profile or storage failure.
    pub fn save_queue(&mut self, owner: ProfileId, queue: &Queue) -> Result<(), StoreError> {
        let data = queue::encode(queue.snapshot(owner)?)?;
        updated(
            diesel::update(profile::table.find(key(owner)?))
                .set((
                    profile::queue_json.eq(data),
                    profile::queue_labels_json.eq(None::<String>),
                ))
                .execute(&mut self.connection)?,
        )
    }

    /// Save a queue and exactly one display label per entry in one statement.
    /// spec: docs/specs/profile-store.spec.md#queue-labels
    ///
    /// # Errors
    ///
    /// Rejects a different owner or invalid labels and reports a missing profile or storage
    /// failure. Nothing is written on error.
    pub fn save_labeled_queue(
        &mut self,
        owner: ProfileId,
        queue: &Queue,
        labels: &[(EntryId, String)],
    ) -> Result<(), StoreError> {
        let snapshot = queue.snapshot(owner)?;
        let data = queue::encode(snapshot)?;
        let names = labels::encode(snapshot, labels)?;
        updated(
            diesel::update(profile::table.find(key(owner)?))
                .set((
                    profile::queue_json.eq(data),
                    profile::queue_labels_json.eq(names),
                ))
                .execute(&mut self.connection)?,
        )
    }

    /// Read labels for the saved queue in queue order, empty when none were saved with it.
    /// spec: docs/specs/profile-store.spec.md#queue-labels
    ///
    /// # Errors
    ///
    /// Reports a missing profile, storage failure, or labels that do not match the snapshot.
    pub fn queue_labels(&mut self, owner: ProfileId) -> Result<Vec<(EntryId, String)>, StoreError> {
        let (data, names): (Option<String>, Option<String>) = profile::table
            .find(key(owner)?)
            .select((profile::queue_json, profile::queue_labels_json))
            .first(&mut self.connection)?;
        match (data, names) {
            (_, None) => Ok(Vec::new()),
            (Some(json), Some(names)) => {
                let queue = queue::decode(owner, &json)?;
                labels::decode(queue.snapshot(owner)?, &names)
            }
            (None, Some(_)) => Err(StoreError::InvalidData),
        }
    }

    /// Restore the active profile's queue, initially empty.
    /// spec: docs/specs/profile-store.spec.md#queue
    ///
    /// # Errors
    ///
    /// Reports a missing profile, storage failure, invalid or mismatched snapshot.
    pub fn load_queue(&mut self, owner: ProfileId) -> Result<Queue, StoreError> {
        let data: Option<String> = profile::table
            .find(key(owner)?)
            .select(profile::queue_json)
            .first(&mut self.connection)?;
        match data {
            Some(json) => queue::decode(owner, &json),
            None => Ok(Queue::new(owner)),
        }
    }

    /// Read one profile's TV preferences, or the defaults when none were saved.
    /// spec: docs/specs/profile-store.spec.md#preferences
    ///
    /// # Errors
    ///
    /// Reports a missing profile, storage failure or invalid stored preferences.
    pub fn preferences(&mut self, id: ProfileId) -> Result<Preferences, StoreError> {
        let data: Option<String> = profile::table
            .find(key(id)?)
            .select(profile::preferences_json)
            .first(&mut self.connection)?;
        data.map_or_else(
            || Ok(Preferences::default()),
            |json| preferences::decode(&json),
        )
    }

    /// Replace one profile's TV preferences in a single update, trimming custom labels.
    /// spec: docs/specs/profile-store.spec.md#preferences
    ///
    /// # Errors
    ///
    /// Rejects unsupported values and reports a missing profile or storage failure. Nothing is
    /// written on error.
    pub fn save_preferences(
        &mut self,
        id: ProfileId,
        preferences: &Preferences,
    ) -> Result<(), StoreError> {
        let data = preferences::encode(preferences)?;
        updated(
            diesel::update(profile::table.find(key(id)?))
                .set(profile::preferences_json.eq(data))
                .execute(&mut self.connection)?,
        )
    }

    /// Read recent searches, newest first.
    /// spec: docs/specs/profile-store.spec.md#searches
    ///
    /// # Errors
    ///
    /// Reports a missing profile, invalid history or storage failure.
    pub fn searches(&mut self, owner: ProfileId) -> Result<Vec<String>, StoreError> {
        read_searches(&mut self.connection, key(owner)?)
    }

    /// Move one trimmed search to the front and evict the oldest overflow.
    /// spec: docs/specs/profile-store.spec.md#searches
    ///
    /// # Errors
    ///
    /// Reports a missing profile, invalid search or history, or storage failure.
    pub fn remember_search(&mut self, owner: ProfileId, search: &str) -> Result<(), StoreError> {
        let search = search.trim();
        if !valid_text(search, SEARCH_LIMIT) {
            return Err(StoreError::InvalidSearch);
        }
        let id = key(owner)?;
        self.connection.immediate_transaction(|connection| {
            let mut searches = read_searches(connection, id)?;
            searches.retain(|item| item != search);
            searches.insert(0, search.to_owned());
            searches.truncate(HISTORY_LIMIT);
            let data = serde_json::to_string(&searches).map_err(storage_error)?;
            updated(
                diesel::update(profile::table.find(id))
                    .set(profile::searches_json.eq(data))
                    .execute(connection)?,
            )
        })
    }

    /// Forget all searches for one profile.
    /// spec: docs/specs/profile-store.spec.md#searches
    ///
    /// # Errors
    ///
    /// Reports a missing profile or storage failure.
    pub fn clear_searches(&mut self, owner: ProfileId) -> Result<(), StoreError> {
        updated(
            diesel::update(profile::table.find(key(owner)?))
                .set(profile::searches_json.eq("[]"))
                .execute(&mut self.connection)?,
        )
    }
}

/// Read and validate the bounded list on the caller's transaction handle.
/// spec: docs/specs/profile-store.spec.md#searches
fn read_searches(connection: &mut SqliteConnection, id: i64) -> Result<Vec<String>, StoreError> {
    let data: String = profile::table
        .find(id)
        .select(profile::searches_json)
        .first(connection)?;
    let searches: Vec<String> = serde_json::from_str(&data).map_err(|_| StoreError::InvalidData)?;
    let mut unique = std::collections::BTreeSet::new();
    if searches.len() > HISTORY_LIMIT
        || searches
            .iter()
            .any(|item| !valid_text(item, SEARCH_LIMIT) || !unique.insert(item))
    {
        return Err(StoreError::InvalidData);
    }
    Ok(searches)
}

#[cfg(test)]
mod tests {
    //! Disposable SQLite stores verify real migrations and restarts.
    use super::{Profile, ProfileStore, StoreError, profile};
    use diesel::{connection::SimpleConnection, prelude::*};
    use std::path::Path;
    use yaai_repositories::TitleId;
    use yaai_services::queue::{
        Action, EntryId, Media, MediaKind, ProfileId, Queue, QueueError, SourceId,
    };

    diesel::table! {
        /// Unrelated permanent table.
        existing (id) {
            /// Fixture identity.
            id -> Integer,
        }
    }

    /// Independently open the fixture file to test migration and corruption handling.
    fn fixture(directory: &Path) -> SqliteConnection {
        let path = directory.join("device.sqlite3");
        SqliteConnection::establish(path.to_str().expect("unicode fixture path"))
            .expect("open fixture")
    }

    /// spec: docs/specs/profile-store.spec.md#device-storage
    #[test]
    fn migration_keeps_existing_data_and_reopening_keeps_renamed_profiles() {
        let dir = tempfile::tempdir().expect("temporary data directory");
        let mut conn = fixture(dir.path());
        // Fixture DDL is outside the repository schema and unavailable as typed queries.
        conn.batch_execute("CREATE TABLE existing (id INTEGER PRIMARY KEY);")
            .expect("existing table");
        assert_eq!(
            diesel::insert_into(existing::table)
                .values(existing::id.eq(3))
                .execute(&mut conn)
                .expect("fixture row"),
            1
        );
        let mut store = ProfileStore::from_connection(conn).expect("apply migration");
        assert_eq!(
            store.list().expect("new profile table"),
            Vec::<Profile>::new()
        );
        let first = store.create("  Home  ").expect("first");
        assert_eq!(first.display_name, "Home");
        let second = store.create("Home").expect("matching names allowed");
        assert_ne!(first.id, second.id);
        store
            .rename(first.id, "  Renamed ")
            .expect("rename one profile");
        drop(store);
        let mut reopened = ProfileStore::open(dir.path()).expect("reopen");
        assert_eq!(
            reopened.list().expect("picker"),
            [
                Profile {
                    id: first.id,
                    display_name: "Renamed".to_owned()
                },
                second
            ]
        );
        assert_eq!(
            existing::table
                .select(existing::id)
                .load::<i32>(&mut fixture(dir.path()))
                .expect("existing rows"),
            [3]
        );
    }

    /// spec: docs/specs/profile-store.spec.md#device-storage
    #[test]
    fn storage_failure_does_not_fall_back_or_print_paths() {
        let dir = tempfile::tempdir().expect("temporary data directory");
        let path = dir.path().join("private-path");
        std::fs::write(&path, "occupied").expect("fixture file");
        let error = ProfileStore::open(&path).unwrap_err();
        assert!(matches!(error, StoreError::Storage(_)));
        assert!(!format!("{error:?}").contains("private-path"));
    }

    /// spec: docs/specs/profile-store.spec.md#device-storage
    #[cfg(unix)]
    #[test]
    fn restricts_existing_database_to_owner_on_open() {
        use std::os::unix::fs::PermissionsExt;
        let dir = tempfile::tempdir().expect("temporary data directory");
        let file = dir.path().join("device.sqlite3");
        drop(fixture(dir.path()));
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o644))
            .expect("fixture permissions");
        drop(ProfileStore::open(dir.path()).expect("reopen"));
        let mode = std::fs::metadata(file)
            .expect("database")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }

    /// Mixed media sharing a title ID across sources, with one failure.
    fn mixed(owner: ProfileId) -> Queue {
        let mut queue = Queue::new(owner);
        for (id, kind) in [(1, MediaKind::Video), (u64::MAX, MediaKind::Music)] {
            let media = Media {
                source: SourceId(id),
                title: TitleId::new("item").expect("fixture title"),
                kind,
            };
            assert!(queue.apply(owner, Action::Add(EntryId(id), media)).is_ok());
        }
        assert!(queue.apply(owner, Action::Failed(EntryId(1))).is_ok());
        queue
    }

    /// spec: docs/specs/profile-store.spec.md#queue
    #[test]
    fn queue_round_trips_without_crossing_profiles_and_empty_replaces_saved_state() {
        let dir = tempfile::tempdir().expect("temporary data directory");
        let path = dir.path().join("nested");
        let mut store = ProfileStore::open(&path).expect("create directory and store");
        let a = store.create("A").expect("first profile").id;
        let b = store.create("B").expect("second profile").id;
        let queue = mixed(a);
        store.save_queue(a, &queue).expect("save queue");
        assert!(matches!(
            store.save_queue(b, &queue),
            Err(StoreError::Queue(QueueError::WrongProfile))
        ));
        drop(store);
        let mut store = ProfileStore::open(&path).expect("reopen");
        assert_eq!(
            store.load_queue(a).expect("restore A").snapshot(a),
            queue.snapshot(a)
        );
        assert_eq!(
            store.load_queue(b).expect("restore B").snapshot(b),
            Queue::new(b).snapshot(b)
        );
        store.save_queue(a, &Queue::new(a)).expect("empty queue");
        drop(store);
        let mut store = ProfileStore::open(&path).expect("reopen again");
        assert_eq!(
            store.load_queue(a).expect("restore empty").snapshot(a),
            Queue::new(a).snapshot(a)
        );
    }

    /// spec: docs/specs/profile-store.spec.md#searches
    #[test]
    fn searches_are_bounded_deduplicated_and_cleared_per_profile() {
        let dir = tempfile::tempdir().expect("temporary data directory");
        let mut store = ProfileStore::open(dir.path()).expect("open");
        let a = store.create("A").expect("first profile").id;
        let b = store.create("B").expect("second profile").id;
        // Exercise 21 separate searches, each committed independently.
        for i in 0..=20 {
            store.remember_search(a, &i.to_string()).expect("remember");
        }
        store.remember_search(a, "  7 ").expect("move repeat");
        store.remember_search(b, "other").expect("second history");
        store.save_queue(a, &mixed(a)).expect("save separately");
        drop(store);
        let mut store = ProfileStore::open(dir.path()).expect("reopen");
        let recent = store.searches(a).expect("read A");
        assert_eq!(recent.len(), 20);
        assert_eq!(recent.first().map(String::as_str), Some("7"));
        assert_eq!(recent.last().map(String::as_str), Some("1"));
        assert_eq!(recent.iter().filter(|item| *item == "7").count(), 1);
        store.clear_searches(a).expect("clear A");
        assert_eq!(store.searches(a).expect("empty A"), Vec::<String>::new());
        assert_eq!(store.searches(b).expect("unchanged B"), ["other"]);
        assert_eq!(
            store.load_queue(a).expect("queue retained").snapshot(a),
            mixed(a).snapshot(a)
        );
    }

    /// spec: docs/specs/profile-store.spec.md#device-storage
    /// spec: docs/specs/profile-store.spec.md#searches
    #[test]
    fn invalid_input_and_missing_profiles_do_not_create_or_overwrite_rows() {
        assert!(matches!(
            ProfileStore::open(Path::new(".")),
            Err(StoreError::InvalidDirectory)
        ));
        let dir = tempfile::tempdir().expect("temporary data directory");
        let mut store = ProfileStore::open(dir.path()).expect("open");
        let first = store.create(&"é".repeat(64)).expect("64 characters");
        for name in ["   ", "a\nb", &"é".repeat(65)] {
            assert!(matches!(store.create(name), Err(StoreError::InvalidName)));
            assert!(matches!(
                store.rename(first.id, name),
                Err(StoreError::InvalidName)
            ));
        }
        let query = "é".repeat(256);
        store
            .remember_search(first.id, &query)
            .expect("256 characters");
        for search in ["", "a\0b", &"é".repeat(257)] {
            assert!(matches!(
                store.remember_search(first.id, search),
                Err(StoreError::InvalidSearch)
            ));
        }
        for id in [ProfileId(999), ProfileId(u64::MAX)] {
            assert!(matches!(
                store.load_queue(id),
                Err(StoreError::MissingProfile)
            ));
            assert!(matches!(
                store.save_queue(id, &Queue::new(id)),
                Err(StoreError::MissingProfile)
            ));
            assert!(matches!(
                store.rename(id, "Name"),
                Err(StoreError::MissingProfile)
            ));
            assert!(matches!(
                store.remember_search(id, "test"),
                Err(StoreError::MissingProfile)
            ));
            assert!(matches!(
                store.clear_searches(id),
                Err(StoreError::MissingProfile)
            ));
        }
        assert_eq!(store.searches(first.id).expect("retained query"), [query]);
        assert_eq!(store.list().expect("unchanged picker"), [first]);
    }

    /// spec: docs/specs/profile-store.spec.md#queue
    /// spec: docs/specs/profile-store.spec.md#searches
    #[test]
    fn misfiled_queue_and_malformed_history_fail_closed() {
        let dir = tempfile::tempdir().expect("temporary data directory");
        let mut store = ProfileStore::open(dir.path()).expect("open");
        let a = store.create("A").expect("first profile").id;
        let b = store.create("B").expect("second profile").id;
        store.save_queue(a, &mixed(a)).expect("save A");
        let mut conn = fixture(dir.path());
        let saved: Option<String> = profile::table
            .find(i64::try_from(a.0).expect("A id"))
            .select(profile::queue_json)
            .first(&mut conn)
            .expect("saved queue");
        let target = i64::try_from(b.0).expect("B id");
        assert_eq!(
            diesel::update(profile::table.find(target))
                .set((
                    profile::queue_json.eq(saved),
                    profile::searches_json.eq("[42]")
                ))
                .execute(&mut conn)
                .expect("misfiled fixture"),
            1
        );
        assert!(matches!(
            store.load_queue(b),
            Err(StoreError::Queue(QueueError::WrongProfile))
        ));
        assert!(matches!(
            store.remember_search(b, "new"),
            Err(StoreError::InvalidData)
        ));
        assert!(matches!(store.searches(b), Err(StoreError::InvalidData)));
        assert_eq!(
            diesel::update(profile::table.find(target))
                .set(profile::queue_json.eq("{}"))
                .execute(&mut conn)
                .expect("bad queue fixture"),
            1
        );
        assert!(matches!(store.load_queue(b), Err(StoreError::InvalidData)));
        assert_eq!(
            store.load_queue(a).expect("unaffected A").snapshot(a),
            mixed(a).snapshot(a)
        );
    }

    /// Labels for `mixed`, in reverse queue order.
    fn names() -> Vec<(EntryId, String)> {
        vec![
            (EntryId(u64::MAX), " Song ".to_owned()),
            (EntryId(1), "Film".to_owned()),
        ]
    }

    /// Read the raw sidecar column to prove what is stored.
    fn raw_labels(directory: &Path, owner: ProfileId) -> Option<String> {
        profile::table
            .find(i64::try_from(owner.0).expect("fixture id"))
            .select(profile::queue_labels_json)
            .first(&mut fixture(directory))
            .expect("label column")
    }

    /// spec: docs/specs/profile-store.spec.md#queue-labels
    #[test]
    fn labels_follow_queue_order_per_profile_and_plain_saves_retire_them() {
        let dir = tempfile::tempdir().expect("temporary data directory");
        let mut store = ProfileStore::open(dir.path()).expect("open");
        let a = store.create("A").expect("first profile").id;
        let b = store.create("B").expect("second profile").id;
        let mut queue = mixed(a);
        store.save_queue(a, &queue).expect("unlabeled save");
        assert_eq!(store.queue_labels(a).expect("no labels"), []);
        store
            .save_labeled_queue(a, &queue, &names())
            .expect("labeled save");
        assert_eq!(
            raw_labels(dir.path(), a).as_deref(),
            Some(r#"[{"id":1,"label":"Film"},{"id":18446744073709551615,"label":"Song"}]"#)
        );
        assert!(matches!(
            store.save_labeled_queue(b, &queue, &names()),
            Err(StoreError::Queue(QueueError::WrongProfile))
        ));
        drop(store);
        let mut store = ProfileStore::open(dir.path()).expect("reopen");
        let expected = [
            (EntryId(1), "Film".to_owned()),
            (EntryId(u64::MAX), "Song".to_owned()),
        ];
        assert_eq!(store.queue_labels(a).expect("restored labels"), expected);
        assert_eq!(store.queue_labels(b).expect("isolated B"), []);
        assert_eq!(raw_labels(dir.path(), b), None);
        assert!(queue.apply(a, Action::Move(EntryId(1), 1)).is_ok());
        store
            .save_labeled_queue(a, &queue, &names())
            .expect("reordered save");
        assert_eq!(
            store.queue_labels(a).expect("reordered labels"),
            [
                (EntryId(u64::MAX), "Song".to_owned()),
                (EntryId(1), "Film".to_owned())
            ]
        );
        assert!(queue.apply(a, Action::Remove(EntryId(1))).is_ok());
        assert!(matches!(
            store.save_labeled_queue(a, &queue, &names()),
            Err(StoreError::InvalidLabel)
        ));
        store.save_queue(a, &queue).expect("plain save");
        assert_eq!(store.queue_labels(a).expect("retired labels"), []);
        assert_eq!(raw_labels(dir.path(), a), None);
        assert_eq!(
            store.load_queue(a).expect("queue kept").snapshot(a),
            queue.snapshot(a)
        );
    }

    /// spec: docs/specs/profile-store.spec.md#queue-labels
    #[test]
    fn invalid_labels_and_failed_writes_keep_the_previous_pair() {
        let dir = tempfile::tempdir().expect("temporary data directory");
        let mut store = ProfileStore::open(dir.path()).expect("open");
        let a = store.create("A").expect("profile").id;
        let queue = mixed(a);
        store
            .save_labeled_queue(a, &queue, &names())
            .expect("baseline");
        let longest = "é".repeat(512);
        let mut changed = Queue::new(a);
        let media = Media {
            source: SourceId(7),
            title: TitleId::new("other").expect("fixture title"),
            kind: MediaKind::Video,
        };
        assert!(changed.apply(a, Action::Add(EntryId(9), media)).is_ok());
        let label = |id: u64, text: &str| (EntryId(id), text.to_owned());
        let rejected = [
            vec![label(9, "   ")],
            vec![label(9, "a\nb")],
            vec![label(9, &"é".repeat(513))],
            vec![label(9, "x"), label(9, "y")],
            vec![label(9, "x"), label(1, "y")],
            vec![label(1, "stale")],
            vec![],
        ];
        for labels in rejected {
            assert!(matches!(
                store.save_labeled_queue(a, &changed, &labels),
                Err(StoreError::InvalidLabel)
            ));
        }
        for id in [ProfileId(999), ProfileId(u64::MAX)] {
            assert!(matches!(
                store.queue_labels(id),
                Err(StoreError::MissingProfile)
            ));
            assert!(matches!(
                store.save_labeled_queue(id, &Queue::new(id), &[]),
                Err(StoreError::MissingProfile)
            ));
        }
        // Fixture trigger forces SQLite to abort the combined update.
        fixture(dir.path())
            .batch_execute(
                "CREATE TRIGGER fail_labels BEFORE UPDATE OF queue_labels_json ON profile \
                 BEGIN SELECT RAISE(ABORT, 'fixture'); END;",
            )
            .expect("failure trigger");
        assert!(matches!(
            store.save_labeled_queue(a, &changed, &[label(9, &longest)]),
            Err(StoreError::Storage(_))
        ));
        assert!(matches!(
            store.save_queue(a, &changed),
            Err(StoreError::Storage(_))
        ));
        assert_eq!(
            store.load_queue(a).expect("queue rolled back").snapshot(a),
            queue.snapshot(a)
        );
        assert_eq!(
            store.queue_labels(a).expect("labels rolled back"),
            [
                (EntryId(1), "Film".to_owned()),
                (EntryId(u64::MAX), "Song".to_owned())
            ]
        );
        fixture(dir.path())
            .batch_execute("DROP TRIGGER fail_labels;")
            .expect("drop trigger");
        store
            .save_labeled_queue(a, &changed, &[label(9, &longest)])
            .expect("512 characters");
        assert_eq!(
            store.queue_labels(a).expect("longest"),
            [label(9, &longest)]
        );
    }

    /// spec: docs/specs/profile-store.spec.md#queue-labels
    #[test]
    fn migration_keeps_old_snapshots_unlabeled_and_mismatched_labels_fail_closed() {
        use diesel_migrations::MigrationHarness;
        let dir = tempfile::tempdir().expect("temporary data directory");
        let mut store = ProfileStore::open(dir.path()).expect("open");
        let a = store.create("A").expect("first profile").id;
        let b = store.create("B").expect("second profile").id;
        store
            .save_labeled_queue(a, &mixed(a), &names())
            .expect("labeled save");
        drop(store);
        let mut conn = fixture(dir.path());
        for version in [
            "20261219000001",
            "20261219000000",
            "20261212000004",
            "20261212000003",
            "20261212000002",
        ] {
            let reverted = conn
                .revert_last_migration(super::MIGRATIONS)
                .expect("revert to the label column");
            assert_eq!(reverted.to_string(), version);
        }
        drop(conn);
        let mut store = ProfileStore::open(dir.path()).expect("reapply migration");
        assert_eq!(
            store.load_queue(a).expect("old snapshot").snapshot(a),
            mixed(a).snapshot(a)
        );
        assert_eq!(store.queue_labels(a).expect("old snapshot labels"), []);
        let target = i64::try_from(b.0).expect("B id");
        let empty = format!(r#"{{"profile":{},"selected":null,"entries":[]}}"#, b.0);
        let mut conn = fixture(dir.path());
        assert_eq!(
            diesel::update(profile::table.find(target))
                .set((
                    profile::queue_json.eq(empty),
                    profile::queue_labels_json.eq(r#"[{"id":1,"label":"x"}]"#),
                ))
                .execute(&mut conn)
                .expect("stale fixture"),
            1
        );
        assert!(matches!(
            store.queue_labels(b),
            Err(StoreError::InvalidData)
        ));
        for (queue, labels) in [(None, "[]"), (Some("{}"), "{}")] {
            assert!(
                diesel::update(profile::table.find(target))
                    .set((
                        profile::queue_json.eq(queue),
                        profile::queue_labels_json.eq(labels),
                    ))
                    .execute(&mut conn)
                    .is_err(),
                "SQLite rejects orphaned or non-array labels"
            );
        }
        assert_eq!(store.queue_labels(a).expect("unaffected A"), []);
    }
}
