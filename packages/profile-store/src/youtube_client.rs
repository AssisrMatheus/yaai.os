//! Device-wide `YouTube` OAuth client credentials in the owner-only SQLite store.
//! spec: docs/specs/profile-store.spec.md#youtube-oauth-clients
//!
//! Stores runtime-discovered `YouTube` TV credentials (`kind = 'tv'`) and user-supplied
//! fallback credentials (`kind = 'custom'`). Diagnostics never print secrets.

use super::{
    ProfileStore, StoreError,
    grants::{ClientId, Secret},
};
use diesel::{prelude::*, upsert::excluded};

/// Maximum length in Unicode scalar values for stored OAuth client fields.
const FIELD_LIMIT: usize = 4096;

// spec: docs/specs/profile-store.spec.md#youtube-oauth-clients
diesel::table! {
    /// Device-wide `YouTube` OAuth client credentials keyed by source kind.
    youtube_client (kind) {
        /// `'tv'` for discovered `YouTube` TV credentials or `'custom'` for user fallback.
        kind -> Text,
        /// OAuth client identifier.
        client_id -> Text,
        /// OAuth client secret.
        client_secret -> Text,
        /// Script URL that produced a `'tv'` row, used to skip redundant script downloads.
        script_url -> Nullable<Text>,
    }
}

/// Source slot of a persisted `YouTube` OAuth client registration.
/// spec: docs/specs/profile-store.spec.md#youtube-oauth-clients
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum YouTubeClientKind {
    /// Runtime-discovered `YouTube` TV web app client (`SmartTube` main flow).
    Tv,
    /// User-supplied Google Cloud OAuth fallback client.
    Custom,
}

impl YouTubeClientKind {
    /// Canonical primary key value stored in `youtube_client.kind`.
    const fn as_str(self) -> &'static str {
        match self {
            Self::Tv => "tv",
            Self::Custom => "custom",
        }
    }
}

/// Persisted `YouTube` OAuth client credentials with redacted secret formatting.
/// spec: docs/specs/profile-store.spec.md#youtube-oauth-clients
#[derive(Debug, PartialEq, Eq)]
pub struct YouTubeClientRecord {
    /// OAuth client identifier.
    pub client_id: ClientId,
    /// OAuth client secret (redacted in `Debug`).
    pub client_secret: Secret,
    /// Optional TV `base-js` script URL associated with a [`YouTubeClientKind::Tv`] record.
    pub script_url: Option<String>,
}

/// Validate a non-empty trimmed text field without control characters.
fn valid_field(value: &str) -> bool {
    !value.is_empty()
        && value.trim() == value
        && !value.contains(char::is_control)
        && value.chars().count() <= FIELD_LIMIT
}

/// Validate every field of a `YouTube` OAuth client record.
fn valid_record(record: &YouTubeClientRecord) -> bool {
    valid_field(&record.client_id.0)
        && valid_field(&record.client_secret.0)
        && record.script_url.as_deref().is_none_or(valid_field)
}

impl ProfileStore {
    /// Load one persisted `YouTube` OAuth client registration by kind.
    /// spec: docs/specs/profile-store.spec.md#youtube-oauth-clients
    ///
    /// # Errors
    /// Reports corrupted stored data or database failures.
    pub fn load_youtube_client(
        &mut self,
        kind: YouTubeClientKind,
    ) -> Result<Option<YouTubeClientRecord>, StoreError> {
        use self::youtube_client as yc;
        let row = yc::table
            .find(kind.as_str())
            .select((yc::client_id, yc::client_secret, yc::script_url))
            .first::<(String, String, Option<String>)>(&mut self.connection)
            .optional()?;
        let Some((id, secret, script_url)) = row else {
            return Ok(None);
        };
        let record = YouTubeClientRecord {
            client_id: ClientId(id),
            client_secret: Secret(secret),
            script_url,
        };
        if !valid_record(&record) {
            return Err(StoreError::InvalidData);
        }
        Ok(Some(record))
    }

    /// Atomically insert or replace one persisted `YouTube` OAuth client registration.
    /// spec: docs/specs/profile-store.spec.md#youtube-oauth-clients
    ///
    /// # Errors
    /// Reports invalid fields or database failures.
    pub fn save_youtube_client(
        &mut self,
        kind: YouTubeClientKind,
        record: &YouTubeClientRecord,
    ) -> Result<(), StoreError> {
        use self::youtube_client as yc;
        if !valid_record(record) {
            return Err(StoreError::InvalidGrant);
        }
        // Single-statement atomic upsert per BP-STORE-025.
        let _ = diesel::insert_into(yc::table)
            .values((
                yc::kind.eq(kind.as_str()),
                yc::client_id.eq(&record.client_id.0),
                yc::client_secret.eq(&record.client_secret.0),
                yc::script_url.eq(record.script_url.as_deref()),
            ))
            .on_conflict(yc::kind)
            .do_update()
            .set((
                yc::client_id.eq(excluded(yc::client_id)),
                yc::client_secret.eq(excluded(yc::client_secret)),
                yc::script_url.eq(excluded(yc::script_url)),
            ))
            .execute(&mut self.connection)?;
        Ok(())
    }

    /// Remove one persisted `YouTube` OAuth client registration idempotently.
    /// spec: docs/specs/profile-store.spec.md#youtube-oauth-clients
    ///
    /// # Errors
    /// Reports database failures.
    pub fn remove_youtube_client(&mut self, kind: YouTubeClientKind) -> Result<(), StoreError> {
        // Zero-row delete means the slot was already empty.
        let _ = diesel::delete(youtube_client::table.find(kind.as_str()))
            .execute(&mut self.connection)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    //! Verify `youtube_client` SQLite persistence, constraints and redaction.
    use super::{YouTubeClientKind, YouTubeClientRecord};
    use crate::{
        ProfileStore, StoreError,
        grants::{ClientId, Secret},
    };
    use tempfile::TempDir;

    /// Save, reload, upsert and remove both `tv` and `custom` OAuth client slots.
    /// spec: docs/specs/profile-store.spec.md#youtube-oauth-clients
    #[test]
    fn round_trips_tv_and_custom_youtube_clients() {
        let dir = TempDir::new().unwrap();
        let tv = YouTubeClientRecord {
            client_id: ClientId("tv-id.apps.googleusercontent.com".into()),
            client_secret: Secret("tv-secret-value".into()),
            script_url: Some("https://www.youtube.com/s/_/kabuki/m=base".into()),
        };
        let custom = YouTubeClientRecord {
            client_id: ClientId("custom-id.apps.googleusercontent.com".into()),
            client_secret: Secret("custom-secret-value".into()),
            script_url: None,
        };
        assert!(!format!("{tv:?}").contains("tv-secret-value"));
        assert!(!format!("{custom:?}").contains("custom-secret-value"));

        {
            let mut store = ProfileStore::open(dir.path()).unwrap();
            assert_eq!(
                store.load_youtube_client(YouTubeClientKind::Tv).unwrap(),
                None
            );
            store
                .save_youtube_client(YouTubeClientKind::Tv, &tv)
                .unwrap();
            store
                .save_youtube_client(YouTubeClientKind::Custom, &custom)
                .unwrap();
        }

        let mut store = ProfileStore::open(dir.path()).unwrap();
        assert_eq!(
            store.load_youtube_client(YouTubeClientKind::Tv).unwrap(),
            Some(tv)
        );
        assert_eq!(
            store
                .load_youtube_client(YouTubeClientKind::Custom)
                .unwrap(),
            Some(custom)
        );

        let updated_tv = YouTubeClientRecord {
            client_id: ClientId("tv-id-2.apps.googleusercontent.com".into()),
            client_secret: Secret("tv-secret-2".into()),
            script_url: Some("https://www.youtube.com/s/_/kabuki/m=main".into()),
        };
        store
            .save_youtube_client(YouTubeClientKind::Tv, &updated_tv)
            .unwrap();
        assert_eq!(
            store.load_youtube_client(YouTubeClientKind::Tv).unwrap(),
            Some(updated_tv)
        );

        store.remove_youtube_client(YouTubeClientKind::Tv).unwrap();
        store.remove_youtube_client(YouTubeClientKind::Tv).unwrap();
        assert_eq!(
            store.load_youtube_client(YouTubeClientKind::Tv).unwrap(),
            None
        );
        assert!(
            store
                .load_youtube_client(YouTubeClientKind::Custom)
                .unwrap()
                .is_some()
        );
    }

    /// Reject blank, padded or control-bearing client credentials before writing.
    /// spec: docs/specs/profile-store.spec.md#youtube-oauth-clients
    #[test]
    fn rejects_invalid_youtube_client_records() {
        let dir = TempDir::new().unwrap();
        let mut store = ProfileStore::open(dir.path()).unwrap();
        for invalid in [
            YouTubeClientRecord {
                client_id: ClientId(String::new()),
                client_secret: Secret("secret".into()),
                script_url: None,
            },
            YouTubeClientRecord {
                client_id: ClientId(" id ".into()),
                client_secret: Secret("secret".into()),
                script_url: None,
            },
            YouTubeClientRecord {
                client_id: ClientId("id".into()),
                client_secret: Secret("bad\nsecret".into()),
                script_url: None,
            },
            YouTubeClientRecord {
                client_id: ClientId("id".into()),
                client_secret: Secret("secret".into()),
                script_url: Some(" ".into()),
            },
        ] {
            assert!(matches!(
                store.save_youtube_client(YouTubeClientKind::Custom, &invalid),
                Err(StoreError::InvalidGrant)
            ));
        }
    }
}
