//! Device data access, confined to the session worker.
//! spec: docs/specs/device-store.spec.md

use diesel::{
    Connection, OptionalExtension, SqliteConnection, connection::SimpleConnection, prelude::*,
};
use diesel_migrations::{EmbeddedMigrations, MigrationHarness, embed_migrations};
use libsqlite3_sys as _;

/// Ordered schema migrations shipped in the executable.
const MIGRATIONS: EmbeddedMigrations = embed_migrations!();

diesel::table! {
    youtube_authorization (client_id) {
        client_id -> Text,
        credential -> Text,
    }
}

/// Storage errors deliberately omit paths, queries and secret material.
#[derive(Debug)]
pub(super) struct StoreError;

/// The local repository, owned by a single background worker.
/// All queries require completed migrations.
pub(super) struct DeviceStore {
    /// Worker-owned connection.
    connection: SqliteConnection,
}

impl DeviceStore {
    /// Open the platform-local store and apply migrations.
    pub(super) fn open() -> Result<Self, StoreError> {
        let directory = dirs::data_local_dir().ok_or(StoreError)?.join("yaai.os");
        std::fs::create_dir_all(&directory).map_err(|_| StoreError)?;
        let path = directory.join("device.sqlite3");
        #[cfg(unix)]
        restrict_file(&path)?;
        Self::connect(path.to_str().ok_or(StoreError)?)
    }

    /// Establish a connection and migrate it before any repository query.
    fn connect(path: &str) -> Result<Self, StoreError> {
        let mut connection = SqliteConnection::establish(path).map_err(|_| StoreError)?;
        // Connection configuration uses SQLite pragmas, not data query text.
        connection
            .batch_execute(
                "PRAGMA foreign_keys = ON; PRAGMA secure_delete = ON; PRAGMA busy_timeout = 5000;",
            )
            .map_err(|_| StoreError)?;
        let _ = connection
            .run_pending_migrations(MIGRATIONS)
            .map_err(|_| StoreError)?;
        Ok(Self { connection })
    }

    /// Retrieve the saved refresh credential.
    pub(super) fn load(&mut self, id: &str) -> Result<Option<String>, StoreError> {
        use self::youtube_authorization::dsl::{credential, youtube_authorization};
        youtube_authorization
            .find(id)
            .select(credential)
            .first(&mut self.connection)
            .optional()
            .map_err(|_| StoreError)
    }

    /// Replace the saved authorization atomically.
    pub(super) fn save(&mut self, id: &str, secret: &str) -> Result<(), StoreError> {
        use self::youtube_authorization::dsl::{client_id, credential, youtube_authorization};
        let _ = diesel::insert_into(youtube_authorization)
            .values((client_id.eq(id), credential.eq(secret)))
            .on_conflict(client_id)
            .do_update()
            .set(credential.eq(secret))
            .execute(&mut self.connection)
            .map_err(|_| StoreError)?;
        Ok(())
    }

    /// Forget the persisted authorization before acknowledging sign-out.
    pub(super) fn clear(&mut self, id: &str) -> Result<(), StoreError> {
        use self::youtube_authorization::dsl::youtube_authorization;
        let _ = diesel::delete(youtube_authorization.find(id))
            .execute(&mut self.connection)
            .map_err(|_| StoreError)?;
        Ok(())
    }
}

/// Create or restrict the database file before SQLite can write session credentials.
#[cfg(unix)]
fn restrict_file(path: &std::path::Path) -> Result<(), StoreError> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

    let file = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(path)
        .map_err(|_| StoreError)?;
    file.set_permissions(std::fs::Permissions::from_mode(0o600))
        .map_err(|_| StoreError)
}

#[cfg(test)]
mod tests {
    //! Persistence contract, independent of platform credential services.
    use super::youtube_authorization::dsl::{credential, youtube_authorization};
    use super::{DeviceStore, MIGRATIONS, StoreError};
    use diesel::prelude::*;
    use diesel_migrations::MigrationHarness;

    /// An existing encrypted authorization requires signing in once after migration.
    #[test]
    #[expect(
        clippy::panic_in_result_fn,
        reason = "test assertions report contract failures"
    )]
    fn upgrade_legacy_authorization() -> Result<(), StoreError> {
        let dir = tempfile::tempdir().map_err(|_| StoreError)?;
        let path = dir.path().join("device.sqlite3");
        let path = path.to_str().ok_or(StoreError)?;
        {
            let mut connection = SqliteConnection::establish(path).map_err(|_| StoreError)?;
            let _ = connection
                .run_next_migration(MIGRATIONS)
                .map_err(|_| StoreError)?;
            // The historical binary column is not represented by the current typed schema.
            let _ = diesel::sql_query(
                "INSERT INTO youtube_authorization (client_id, credential) VALUES (?, ?)",
            )
            .bind::<diesel::sql_types::Text, _>("client")
            .bind::<diesel::sql_types::Binary, _>(vec![7_u8; 32])
            .execute(&mut connection)
            .map_err(|_| StoreError)?;
        }
        let mut store = DeviceStore::connect(path)?;
        assert!(store.load("client")?.is_none());
        store.save("client", "new-refresh")?;
        assert_eq!(store.load("client")?.as_deref(), Some("new-refresh"));
        Ok(())
    }

    /// Restore data across independent connections and verify sign-out removes it.
    #[test]
    #[expect(
        clippy::panic_in_result_fn,
        reason = "test assertions report contract failures"
    )]
    fn durable_authorization() -> Result<(), StoreError> {
        let dir = tempfile::tempdir().map_err(|_| StoreError)?;
        let path = dir.path().join("device.sqlite3");
        let path = path.to_str().ok_or(StoreError)?;
        {
            let mut store = DeviceStore::connect(path)?;
            assert!(store.load("client")?.is_none());
            store.save("client", "test-refresh")?;
            store.save("client", "replacement-refresh")?;
            store.save("other-client", "other-refresh")?;
        }
        let mut store = DeviceStore::connect(path)?;
        let saved: String = youtube_authorization
            .find("client")
            .select(credential)
            .first(&mut store.connection)
            .map_err(|_| StoreError)?;
        assert_eq!(saved, "replacement-refresh");
        assert_eq!(
            store.load("client")?.as_deref(),
            Some("replacement-refresh")
        );
        assert!(store.save("client", "").is_err());
        assert_eq!(
            store.load("client")?.as_deref(),
            Some("replacement-refresh")
        );
        store.clear("client")?;
        drop(store);
        let mut store = DeviceStore::connect(path)?;
        assert!(store.load("client")?.is_none());
        assert_eq!(
            store.load("other-client")?.as_deref(),
            Some("other-refresh")
        );
        Ok(())
    }
}
