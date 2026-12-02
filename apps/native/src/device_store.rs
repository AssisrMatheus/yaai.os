//! Device data access, confined to the session worker.
//! spec: docs/specs/device-store.spec.md

use aes_gcm::{
    Aes256Gcm, Nonce,
    aead::{Aead, KeyInit, Payload},
};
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
        credential -> Binary,
    }
}

/// Storage errors deliberately omit paths, queries and secret material.
#[derive(Debug)]
pub(super) struct StoreError;

/// Inject the platform credential adapter, or a deterministic test substitute.
type KeyLoader = fn(&str, bool) -> Result<Vec<u8>, StoreError>;

/// The local repository, owned by a single background worker.
/// All queries require completed migrations; a failed key read cannot fall back to plaintext.
pub(super) struct DeviceStore {
    /// Worker-owned connection.
    connection: SqliteConnection,
    /// Native credential adapter, selected once during construction.
    key_loader: KeyLoader,
}

impl DeviceStore {
    /// Open the platform-local store and apply migrations.
    pub(super) fn open() -> Result<Self, StoreError> {
        let directory = dirs::data_local_dir().ok_or(StoreError)?.join("yaai.os");
        std::fs::create_dir_all(&directory).map_err(|_| StoreError)?;
        let path = directory.join("device.sqlite3");
        Self::connect(path.to_str().ok_or(StoreError)?, key::load)
    }

    /// Establish a connection and migrate it before any repository query.
    fn connect(path: &str, key_loader: KeyLoader) -> Result<Self, StoreError> {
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
        Ok(Self {
            connection,
            key_loader,
        })
    }

    /// Retrieve the saved refresh credential, requiring its existing key.
    pub(super) fn load(&mut self, id: &str) -> Result<Option<String>, StoreError> {
        use self::youtube_authorization::dsl::{credential, youtube_authorization};
        let encrypted: Option<Vec<u8>> = youtube_authorization
            .find(id)
            .select(credential)
            .first(&mut self.connection)
            .optional()
            .map_err(|_| StoreError)?;
        encrypted
            .map(|bytes| {
                let cipher = cipher((self.key_loader)(id, false)?)?;
                decrypt(&cipher, id, &bytes)
            })
            .transpose()
    }

    /// Replace the saved authorization atomically, encrypting before writing.
    pub(super) fn save(&mut self, id: &str, secret: &str) -> Result<(), StoreError> {
        let cipher = cipher((self.key_loader)(id, true)?)?;
        let bytes = encrypt(&cipher, id, secret)?;
        self.write(id, &bytes)
    }

    /// Write encrypted data with a typed conflict clause.
    fn write(&mut self, id: &str, bytes: &[u8]) -> Result<(), StoreError> {
        use self::youtube_authorization::dsl::{client_id, credential, youtube_authorization};
        let _ = diesel::insert_into(youtube_authorization)
            .values((client_id.eq(id), credential.eq(bytes)))
            .on_conflict(client_id)
            .do_update()
            .set(credential.eq(bytes))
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

/// Obtain the per-client encryption key from the native credential store.
fn cipher(key: Vec<u8>) -> Result<Aes256Gcm, StoreError> {
    let key = zeroize::Zeroizing::new(key);
    Aes256Gcm::new_from_slice(&key).map_err(|_| StoreError)
}

mod key;

/// Encrypt using a fresh random nonce and bind the ciphertext to its client.
fn encrypt(cipher: &Aes256Gcm, id: &str, secret: &str) -> Result<Vec<u8>, StoreError> {
    let mut nonce = [0_u8; 12];
    getrandom::fill(&mut nonce).map_err(|_| StoreError)?;
    let encrypted = cipher
        .encrypt(
            Nonce::from_slice(&nonce),
            Payload {
                msg: secret.as_bytes(),
                aad: id.as_bytes(),
            },
        )
        .map_err(|_| StoreError)?;
    let mut bytes = nonce.to_vec();
    bytes.extend(encrypted);
    Ok(bytes)
}

/// Reject malformed ciphertext or a mismatched client without exposing contents.
fn decrypt(cipher: &Aes256Gcm, id: &str, bytes: &[u8]) -> Result<String, StoreError> {
    let (nonce, encrypted) = bytes.split_at_checked(12).ok_or(StoreError)?;
    let plaintext = cipher
        .decrypt(
            Nonce::from_slice(nonce),
            Payload {
                msg: encrypted,
                aad: id.as_bytes(),
            },
        )
        .map_err(|_| StoreError)?;
    String::from_utf8(plaintext).map_err(|_| StoreError)
}

#[cfg(test)]
mod tests {
    //! Persistence and encryption contract, independent of a real user's keychain.
    use super::youtube_authorization::dsl::{credential, youtube_authorization};
    use super::{DeviceStore, StoreError, decrypt, encrypt};
    use aes_gcm::{Aes256Gcm, KeyInit};
    use diesel::prelude::*;

    /// External credential store substitute with a stable, test-only key.
    #[expect(
        clippy::unnecessary_wraps,
        reason = "matches the fallible platform adapter interface"
    )]
    fn test_key(_: &str, _: bool) -> Result<Vec<u8>, StoreError> {
        Ok(vec![7; 32])
    }

    /// Simulate an unavailable native key without treating it as an empty store.
    fn unavailable_key(_: &str, _: bool) -> Result<Vec<u8>, StoreError> {
        Err(StoreError)
    }

    /// Restore data across independent connections and verify sign-out removes it.
    #[test]
    #[expect(
        clippy::panic_in_result_fn,
        reason = "test assertions report contract failures"
    )]
    fn durable_encrypted_authorization() -> Result<(), StoreError> {
        let dir = tempfile::tempdir().map_err(|_| StoreError)?;
        let path = dir.path().join("device.sqlite3");
        let path = path.to_str().ok_or(StoreError)?;
        let cipher = Aes256Gcm::new_from_slice(&[7; 32]).map_err(|_| StoreError)?;
        let first = encrypt(&cipher, "client", "test-refresh")?;
        assert_ne!(first, encrypt(&cipher, "client", "test-refresh")?);
        assert!(decrypt(&cipher, "other-client", &first).is_err());
        assert!(decrypt(&cipher, "client", &[]).is_err());
        {
            let mut store = DeviceStore::connect(path, test_key)?;
            assert!(store.load("client")?.is_none());
            store.save("client", "test-refresh")?;
            store.save("client", "replacement-refresh")?;
            store.save("other-client", "other-refresh")?;
        }
        {
            let mut locked = DeviceStore::connect(path, unavailable_key)?;
            assert!(locked.load("client").is_err());
        }
        let mut store = DeviceStore::connect(path, test_key)?;
        let bytes: Vec<u8> = youtube_authorization
            .find("client")
            .select(credential)
            .first(&mut store.connection)
            .map_err(|_| StoreError)?;
        assert_eq!(decrypt(&cipher, "client", &bytes)?, "replacement-refresh");
        assert_eq!(
            store.load("client")?.as_deref(),
            Some("replacement-refresh")
        );
        assert!(
            !std::fs::read(path)
                .map_err(|_| StoreError)?
                .windows(b"replacement-refresh".len())
                .any(|window| window == b"replacement-refresh")
        );
        store.clear("client")?;
        drop(store);
        let mut store = DeviceStore::connect(path, test_key)?;
        assert!(store.load("client")?.is_none());
        assert_eq!(
            store.load("other-client")?.as_deref(),
            Some("other-refresh")
        );
        Ok(())
    }
}
