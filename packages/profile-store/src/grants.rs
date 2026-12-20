//! Durable provider grants for one profile on the database worker.
//! spec: docs/specs/profile-store.spec.md#provider-grants
//!
//! Sign-in, restore and sign-out use indexed keys. No per-request reads.
//! The caller supplies device identity and retries failed saves before use.

use super::{ProfileStore, StoreError, key, profile, updated};
use diesel::{prelude::*, result::DatabaseErrorKind, result::Error, upsert::excluded};
use std::fmt;
use yaai_services::queue::ProfileId;

// spec: docs/specs/profile-store.spec.md#provider-grants
diesel::table! {
    /// Plex account and chosen server.
    profile_plex (profile_id) {
        /// Owner.
        profile_id -> BigInt,
        /// Durable account token.
        credential -> Text,
        /// Server selection after discovery.
        machine_id -> Nullable<Text>,
    }
}

// spec: docs/specs/profile-store.spec.md#provider-grants
diesel::table! {
    /// Jellyfin session and its destination.
    profile_jellyfin (profile_id) {
        /// Owner.
        profile_id -> BigInt,
        /// Durable session token.
        credential -> Text,
        /// Configured base URL.
        server -> Text,
        /// Selected user.
        user_id -> Text,
    }
}

// spec: docs/specs/profile-store.spec.md#provider-grants
diesel::table! {
    /// `YouTube` authorization per client.
    profile_youtube (profile_id, client_id) {
        /// Owner.
        profile_id -> BigInt,
        /// OAuth client identity.
        client_id -> Text,
        /// Refresh token.
        credential -> Text,
        /// Null until a viewer chooses the owner or a brand channel.
        page_id -> Nullable<Text>,
    }
}

// spec: docs/specs/profile-store.spec.md#provider-grants
diesel::table! {
    /// Twitch authorization per client.
    profile_twitch (profile_id, client_id) {
        /// Owner.
        profile_id -> BigInt,
        /// Public OAuth client identity.
        client_id -> Text,
        /// Rotating refresh token.
        credential -> Text,
    }
}

/// Secret material for a trusted provider adapter.
/// spec: docs/specs/profile-store.spec.md#provider-grants
#[derive(PartialEq, Eq)]
pub struct Secret(pub String);

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[redacted]")
    }
}

/// Plex machine identifier.
/// spec: docs/specs/profile-store.spec.md#provider-grants
#[derive(Debug, PartialEq, Eq)]
pub struct MachineId(pub String);

/// Jellyfin user identifier.
/// spec: docs/specs/profile-store.spec.md#provider-grants
#[derive(Debug, PartialEq, Eq)]
pub struct UserId(pub String);

/// OAuth client identifier.
/// spec: docs/specs/profile-store.spec.md#provider-grants
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientId(pub String);

/// Exact grant key within a profile.
/// spec: docs/specs/profile-store.spec.md#provider-grants
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Provider<'a> {
    /// Household server account.
    Plex,
    /// Configured server and user.
    Jellyfin,
    /// Authorization specific to an OAuth client.
    YouTube(&'a ClientId),
    /// Twitch authorization specific to the configured public client.
    Twitch(&'a ClientId),
}

/// Durable data required for session restoration.
/// spec: docs/specs/profile-store.spec.md#provider-grants
#[derive(PartialEq, Eq)]
pub enum Grant {
    /// Discover server tokens again on restore.
    Plex {
        /// Long-lived account token.
        account_token: Secret,
        /// Absent until a server has been chosen.
        machine_id: Option<MachineId>,
    },
    /// Reuse the same device identity on restore.
    Jellyfin {
        /// Configured base URL including any path prefix.
        server: String,
        /// Selected user.
        user_id: UserId,
        /// Long-lived session token.
        session_token: Secret,
    },
    /// Exchange the refresh token for temporary access at runtime.
    YouTube {
        /// Client that issued the grant.
        client_id: ClientId,
        /// Durable refresh token.
        refresh_token: Secret,
    },
    /// A single-use refresh token for the Twitch device grant.
    Twitch {
        /// Client that issued the grant.
        client_id: ClientId,
        /// Replace on each successful refresh.
        refresh_token: Secret,
    },
}

impl fmt::Debug for Grant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Grant([redacted])")
    }
}

/// Check opaque values without modifying them.
fn valid(value: &str) -> bool {
    !value.is_empty() && value.trim() == value && !value.contains(char::is_control)
}

/// Prevent embedded credentials in stored server addresses. The adapter parses the URL.
fn valid_server(server: &str) -> bool {
    valid(server)
        && !server.contains(['?', '#', '\\'])
        && server
            .strip_prefix("https://")
            .or_else(|| server.strip_prefix("http://"))
            .and_then(|rest| rest.split('/').next())
            .is_some_and(|authority| !authority.is_empty() && !authority.contains(['@', ' ']))
}

/// Validate both new and restored grants.
/// spec: docs/specs/profile-store.spec.md#provider-grants
fn valid_grant(grant: &Grant) -> bool {
    match grant {
        Grant::Plex {
            account_token,
            machine_id,
        } => valid(&account_token.0) && machine_id.as_ref().is_none_or(|id| valid(&id.0)),
        Grant::Jellyfin {
            server,
            user_id,
            session_token,
        } => valid_server(server) && valid(&user_id.0) && valid(&session_token.0),
        Grant::YouTube {
            client_id,
            refresh_token,
        }
        | Grant::Twitch {
            client_id,
            refresh_token,
        } => valid(&client_id.0) && valid(&refresh_token.0),
    }
}

/// Distinguish a missing owner from an absent grant.
fn require_profile(conn: &mut SqliteConnection, id: i64) -> Result<(), StoreError> {
    let _: i64 = profile::table.find(id).select(profile::id).first(conn)?;
    Ok(())
}

/// Resolve and validate a read or removal key.
fn grant_key(owner: ProfileId, provider: Provider<'_>) -> Result<i64, StoreError> {
    if let Provider::YouTube(client) | Provider::Twitch(client) = provider
        && !valid(&client.0)
    {
        return Err(StoreError::InvalidGrant);
    }
    key(owner)
}

/// Preserve provider digits verbatim, including leading zeroes.
// spec: docs/specs/profile-store.spec.md#provider-grants
fn valid_page(page: &str) -> bool {
    (1..=32).contains(&page.len()) && page.bytes().all(|byte| byte.is_ascii_digit())
}

impl ProfileStore {
    /// Return the chosen channel, an empty string for the owner, or no choice yet.
    /// spec: docs/specs/profile-store.spec.md#provider-grants
    ///
    /// # Errors
    /// Reports invalid data, a missing grant or a database failure.
    pub fn youtube_page(
        &mut self,
        owner: ProfileId,
        client: &ClientId,
    ) -> Result<Option<String>, StoreError> {
        use profile_youtube as y;
        let id = grant_key(owner, Provider::YouTube(client))?;
        let page = y::table
            .find((id, &client.0))
            .select(y::page_id)
            .first::<Option<String>>(&mut self.connection)
            .optional()?
            .ok_or(StoreError::InvalidGrant)?;
        match page.as_deref() {
            Some("owner") => Ok(Some(String::new())),
            Some(value) if !valid_page(value) => Err(StoreError::InvalidData),
            _ => Ok(page),
        }
    }

    /// Choose a brand channel, the owner (empty string), or clear the choice.
    /// spec: docs/specs/profile-store.spec.md#provider-grants
    ///
    /// # Errors
    /// Reports an invalid channel, a missing grant or a database failure.
    pub fn set_youtube_page(
        &mut self,
        owner: ProfileId,
        client: &ClientId,
        page: Option<&str>,
    ) -> Result<(), StoreError> {
        use profile_youtube as y;
        let id = grant_key(owner, Provider::YouTube(client))?;
        let stored = match page {
            Some("") => Some("owner"),
            Some(value) if !valid_page(value) => return Err(StoreError::InvalidGrant),
            _ => page,
        };
        let count = diesel::update(y::table.find((id, &client.0)))
            .set(y::page_id.eq(stored))
            .execute(&mut self.connection)?;
        if count != 1 {
            return Err(StoreError::InvalidGrant);
        }
        Ok(())
    }

    /// Replace only this profile's grant, borrowing it so a failed save can be retried.
    /// spec: docs/specs/profile-store.spec.md#provider-grants
    ///
    /// # Errors
    ///
    /// Reports an invalid grant, missing owner or database failure.
    pub fn save_grant(&mut self, owner: ProfileId, grant: &Grant) -> Result<(), StoreError> {
        use profile_jellyfin as j;
        use profile_plex as p;
        use profile_twitch as t;
        use profile_youtube as y;
        let id = key(owner)?;
        if !valid_grant(grant) {
            return Err(StoreError::InvalidGrant);
        }
        let result = match grant {
            Grant::Plex {
                account_token,
                machine_id,
            } => diesel::insert_into(p::table)
                .values((
                    p::profile_id.eq(id),
                    p::credential.eq(&account_token.0),
                    p::machine_id.eq(machine_id.as_ref().map(|id| &id.0)),
                ))
                .on_conflict(p::profile_id)
                .do_update()
                .set((
                    p::credential.eq(excluded(p::credential)),
                    p::machine_id.eq(excluded(p::machine_id)),
                ))
                .execute(&mut self.connection),
            Grant::Jellyfin {
                server,
                user_id,
                session_token,
            } => diesel::insert_into(j::table)
                .values((
                    j::profile_id.eq(id),
                    j::credential.eq(&session_token.0),
                    j::server.eq(server),
                    j::user_id.eq(&user_id.0),
                ))
                .on_conflict(j::profile_id)
                .do_update()
                .set((
                    j::credential.eq(excluded(j::credential)),
                    j::server.eq(excluded(j::server)),
                    j::user_id.eq(excluded(j::user_id)),
                ))
                .execute(&mut self.connection),
            Grant::YouTube {
                client_id,
                refresh_token,
            } => diesel::insert_into(y::table)
                .values((
                    y::profile_id.eq(id),
                    y::client_id.eq(&client_id.0),
                    y::credential.eq(&refresh_token.0),
                ))
                .on_conflict((y::profile_id, y::client_id))
                .do_update()
                .set(y::credential.eq(excluded(y::credential)))
                .execute(&mut self.connection),
            Grant::Twitch {
                client_id,
                refresh_token,
            } => diesel::insert_into(t::table)
                .values((
                    t::profile_id.eq(id),
                    t::client_id.eq(&client_id.0),
                    t::credential.eq(&refresh_token.0),
                ))
                .on_conflict((t::profile_id, t::client_id))
                .do_update()
                .set(t::credential.eq(excluded(t::credential)))
                .execute(&mut self.connection),
        };
        match result {
            Err(Error::DatabaseError(DatabaseErrorKind::ForeignKeyViolation, _)) => {
                Err(StoreError::MissingProfile)
            }
            other => updated(other?),
        }
    }

    /// Restore the exact grant or return absence for a signed-out profile.
    /// spec: docs/specs/profile-store.spec.md#provider-grants
    ///
    /// # Errors
    ///
    /// Reports a missing profile, invalid key or data, or database failure.
    pub fn load_grant(
        &mut self,
        owner: ProfileId,
        provider: Provider<'_>,
    ) -> Result<Option<Grant>, StoreError> {
        use profile_jellyfin as j;
        use profile_plex as p;
        use profile_twitch as t;
        use profile_youtube as y;
        let id = grant_key(owner, provider)?;
        require_profile(&mut self.connection, id)?;
        let grant = match provider {
            Provider::Plex => p::table
                .find(id)
                .select((p::credential, p::machine_id))
                .first::<(String, Option<String>)>(&mut self.connection)
                .optional()?
                .map(|(token, machine)| Grant::Plex {
                    account_token: Secret(token),
                    machine_id: machine.map(MachineId),
                }),
            Provider::Jellyfin => j::table
                .find(id)
                .select((j::credential, j::server, j::user_id))
                .first::<(String, String, String)>(&mut self.connection)
                .optional()?
                .map(|(token, server, user)| Grant::Jellyfin {
                    session_token: Secret(token),
                    server,
                    user_id: UserId(user),
                }),
            Provider::YouTube(client) => y::table
                .find((id, &client.0))
                .select(y::credential)
                .first::<String>(&mut self.connection)
                .optional()?
                .map(|token| Grant::YouTube {
                    client_id: client.clone(),
                    refresh_token: Secret(token),
                }),
            Provider::Twitch(client) => t::table
                .find((id, &client.0))
                .select(t::credential)
                .first::<String>(&mut self.connection)
                .optional()?
                .map(|token| Grant::Twitch {
                    client_id: client.clone(),
                    refresh_token: Secret(token),
                }),
        };
        if grant.as_ref().is_some_and(|value| !valid_grant(value)) {
            return Err(StoreError::InvalidData);
        }
        Ok(grant)
    }

    /// Forget one grant. Repeated sign-out succeeds.
    /// spec: docs/specs/profile-store.spec.md#provider-grants
    ///
    /// # Errors
    ///
    /// Reports a missing profile, invalid key or database failure.
    pub fn remove_grant(
        &mut self,
        owner: ProfileId,
        provider: Provider<'_>,
    ) -> Result<(), StoreError> {
        let id = grant_key(owner, provider)?;
        require_profile(&mut self.connection, id)?;
        // A zero-row delete means sign-out already completed.
        let _ = match provider {
            Provider::Plex => {
                diesel::delete(profile_plex::table.find(id)).execute(&mut self.connection)?
            }
            Provider::Jellyfin => {
                diesel::delete(profile_jellyfin::table.find(id)).execute(&mut self.connection)?
            }
            Provider::YouTube(client) => {
                diesel::delete(profile_youtube::table.find((id, &client.0)))
                    .execute(&mut self.connection)?
            }
            Provider::Twitch(client) => diesel::delete(profile_twitch::table.find((id, &client.0)))
                .execute(&mut self.connection)?,
        };
        Ok(())
    }

    /// Forget every `YouTube` grant owned by `owner`, regardless of OAuth `client_id`.
    /// spec: docs/specs/youtube-source.spec.md#device-authorization
    ///
    /// # Errors
    ///
    /// Reports a missing profile or database failure.
    pub fn remove_all_youtube_grants(&mut self, owner: ProfileId) -> Result<(), StoreError> {
        let id = key(owner)?;
        require_profile(&mut self.connection, id)?;
        // One bulk delete removes rotated or fallback YouTube grants for this viewer only.
        let _ = diesel::delete(profile_youtube::table.filter(profile_youtube::profile_id.eq(id)))
            .execute(&mut self.connection)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    //! Offline grant lifecycle checks against fresh device databases.
    use super::{
        ClientId, Grant, MachineId, ProfileId, ProfileStore, Provider, Secret, StoreError, UserId,
        profile, profile_plex,
    };
    use crate::MIGRATIONS;
    use diesel::{connection::SimpleConnection, prelude::*};
    use diesel_migrations::MigrationHarness;

    /// A durable session with a selected user and server prefix.
    fn jellyfin(server: &str, user: &str, token: &str) -> Grant {
        Grant::Jellyfin {
            server: server.to_owned(),
            user_id: UserId(user.to_owned()),
            session_token: Secret(token.to_owned()),
        }
    }

    /// A synthetic OAuth grant for a single client.
    fn youtube(client_id: &ClientId, token: &str) -> Grant {
        Grant::YouTube {
            client_id: client_id.clone(),
            refresh_token: Secret(token.to_owned()),
        }
    }

    /// A synthetic grant with a rotating refresh token.
    fn twitch(client_id: &ClientId, token: &str) -> Grant {
        Grant::Twitch {
            client_id: client_id.clone(),
            refresh_token: Secret(token.to_owned()),
        }
    }

    /// spec: docs/specs/profile-store.spec.md#provider-grants
    #[test]
    fn twitch_upgrade_keeps_existing_youtube_sessions_and_starts_disconnected() {
        let dir = tempfile::tempdir().expect("private fixture");
        let mut store = ProfileStore::open(dir.path()).expect("open");
        let owner = store.create("Existing").expect("profile").id;
        let client = ClientId("tv".into());
        let grant = youtube(&client, "original");
        store
            .save_grant(owner, &grant)
            .expect("save existing grant");
        for version in ["20261219000001", "20261219000000", "20261212000004"] {
            let reverted = store
                .connection
                .revert_last_migration(MIGRATIONS)
                .expect("previous schema");
            assert_eq!(reverted.to_string(), version);
        }
        drop(store);

        let mut store = ProfileStore::open(dir.path()).expect("upgrade");
        assert_eq!(store.youtube_page(owner, &client).expect("unchosen"), None);
        assert_eq!(
            store
                .load_grant(owner, Provider::YouTube(&client))
                .expect("original grant"),
            Some(grant)
        );
        assert_eq!(
            store
                .load_grant(owner, Provider::Twitch(&client))
                .expect("new provider"),
            None
        );
    }

    /// spec: docs/specs/profile-store.spec.md#provider-grants
    #[test]
    fn youtube_page_follows_one_grant_until_disconnect() {
        let dir = tempfile::tempdir().expect("private fixture");
        let mut store = ProfileStore::open(dir.path()).expect("open");
        let a = store.create("A").expect("viewer").id;
        let b = store.create("B").expect("viewer").id;
        let tv = ClientId("tv".into());
        let other = ClientId("other".into());
        for (owner, client) in [(a, &tv), (a, &other), (b, &tv)] {
            store
                .save_grant(owner, &youtube(client, "initial"))
                .expect("grant");
        }
        let brand = "01234567890123456789012345678901";
        store.set_youtube_page(a, &tv, Some(brand)).expect("brand");
        store.set_youtube_page(a, &other, Some("")).expect("owner");
        store
            .save_grant(a, &youtube(&tv, "rotated"))
            .expect("rotate");
        drop(store);
        let mut store = ProfileStore::open(dir.path()).expect("restart");
        assert_eq!(store.youtube_page(a, &tv).unwrap().as_deref(), Some(brand));
        assert_eq!(store.youtube_page(a, &other).unwrap().as_deref(), Some(""));
        assert_eq!(store.youtube_page(b, &tv).unwrap(), None);
        store.set_youtube_page(a, &other, None).expect("clear");
        assert_eq!(store.youtube_page(a, &other).unwrap(), None);
        store
            .remove_grant(a, Provider::YouTube(&tv))
            .expect("disconnect");
        assert!(matches!(
            store.youtube_page(a, &tv),
            Err(StoreError::InvalidGrant)
        ));
        assert!(matches!(
            store.set_youtube_page(a, &tv, Some("1")),
            Err(StoreError::InvalidGrant)
        ));
        store
            .save_grant(a, &youtube(&tv, "replacement"))
            .expect("reconnect");
        assert_eq!(store.youtube_page(a, &tv).unwrap(), None);
    }

    /// spec: docs/specs/profile-store.spec.md#provider-grants
    #[test]
    fn invalid_youtube_pages_fail_at_both_storage_boundaries() {
        use super::profile_youtube as y;
        let dir = tempfile::tempdir().expect("private fixture");
        let mut store = ProfileStore::open(dir.path()).expect("open");
        let a = store.create("A").expect("viewer").id;
        let tv = ClientId("tv".into());
        store
            .save_grant(a, &youtube(&tv, "initial"))
            .expect("grant");
        store.set_youtube_page(a, &tv, Some("1")).expect("brand");
        for page in [" 1", "1\0", "١", "12a", "012345678901234567890123456789012"] {
            assert!(matches!(
                store.set_youtube_page(a, &tv, Some(page)),
                Err(StoreError::InvalidGrant)
            ));
            assert!(
                diesel::update(y::table)
                    .set(y::page_id.eq(page))
                    .execute(&mut store.connection)
                    .is_err()
            );
        }
        assert!(store.set_youtube_page(a, &tv, Some("owner")).is_err());
        assert_eq!(store.youtube_page(a, &tv).unwrap().as_deref(), Some("1"));
        store.connection.batch_execute("PRAGMA ignore_check_constraints = ON; UPDATE profile_youtube SET page_id = 'invalid';").expect("corrupt fixture");
        assert!(matches!(
            store.youtube_page(a, &tv),
            Err(StoreError::InvalidData)
        ));
    }

    /// spec: docs/specs/profile-store.spec.md#provider-grants
    #[test]
    fn migration_preserves_existing_profiles_and_rejects_corrupt_grants() {
        let mut conn = SqliteConnection::establish(":memory:").expect("disposable store");
        let _ = conn
            .run_next_migration(MIGRATIONS)
            .expect("initial profile schema");
        let id: i64 = diesel::insert_into(profile::table)
            .values(profile::display_name.eq("Existing"))
            .returning(profile::id)
            .get_result(&mut conn)
            .expect("original profile");
        let mut store = ProfileStore::from_connection(conn).expect("upgrade");
        let owner = store
            .list()
            .expect("preserved profiles")
            .first()
            .expect("existing profile")
            .id;
        assert_eq!(
            store.load_grant(owner, Provider::Plex).expect("signed out"),
            None
        );
        assert_eq!(
            diesel::insert_into(profile_plex::table)
                .values((
                    profile_plex::profile_id.eq(id),
                    profile_plex::credential.eq("corrupt\nfixture")
                ))
                .execute(&mut store.connection)
                .expect("corrupt fixture"),
            1
        );
        assert!(matches!(
            store.load_grant(owner, Provider::Plex),
            Err(StoreError::InvalidData)
        ));
        store
            .remove_grant(owner, Provider::Plex)
            .expect("clear invalid grant");
    }

    /// spec: docs/specs/profile-store.spec.md#provider-grants
    #[test]
    fn rotation_and_removal_survive_restart_and_isolate_profiles_providers_and_clients() {
        let dir = tempfile::tempdir().expect("private fixture");
        let mut store = ProfileStore::open(dir.path()).expect("open");
        let a = store.create("Home").expect("first").id;
        let b = store.create("Home").expect("second").id;
        let client = ClientId("tv".into());
        let other = ClientId("desktop".into());
        let cases = [
            (
                Provider::Plex,
                Grant::Plex {
                    account_token: Secret("account-a".into()),
                    machine_id: None,
                },
                Grant::Plex {
                    account_token: Secret("account-b".into()),
                    machine_id: Some(MachineId("chosen".into())),
                },
            ),
            (
                Provider::Jellyfin,
                jellyfin("http://local.invalid", "user-a", "session-a"),
                jellyfin("https://host.invalid/path", "user-b", "session-b"),
            ),
            (
                Provider::YouTube(&client),
                youtube(&client, "initial"),
                youtube(&client, "rotated"),
            ),
            (
                Provider::Twitch(&client),
                twitch(&client, "initial-twitch"),
                twitch(&client, "rotated-twitch"),
            ),
        ];
        store
            .save_grant(a, &youtube(&other, "other"))
            .expect("second client");
        store
            .save_grant(a, &twitch(&other, "other-twitch"))
            .expect("second Twitch client");
        for (provider, first, second) in &cases {
            store.save_grant(a, first).expect("initial");
            assert_eq!(store.load_grant(b, *provider).expect("absent"), None);
            store.save_grant(b, first).expect("another owner");
            store.save_grant(a, second).expect("rotate");
        }
        drop(store);
        let mut store = ProfileStore::open(dir.path()).expect("reopen");
        for (provider, _, second) in &cases {
            assert_eq!(
                store.load_grant(a, *provider).expect("rotated").as_ref(),
                Some(second)
            );
            store.remove_grant(a, *provider).expect("sign out");
            store.remove_grant(a, *provider).expect("repeat sign out");
        }
        drop(store);
        let mut store = ProfileStore::open(dir.path()).expect("reopen after sign out");
        for (provider, first, _) in &cases {
            assert_eq!(store.load_grant(a, *provider).expect("removed"), None);
            assert_eq!(
                store.load_grant(b, *provider).expect("retained").as_ref(),
                Some(first)
            );
        }
        assert_eq!(
            store
                .load_grant(a, Provider::YouTube(&other))
                .expect("other client"),
            Some(youtube(&other, "other"))
        );
        assert_eq!(
            store
                .load_grant(a, Provider::Twitch(&other))
                .expect("other Twitch client"),
            Some(twitch(&other, "other-twitch"))
        );
    }

    /// spec: docs/specs/profile-store.spec.md#provider-grants
    #[test]
    fn failed_rotation_preserves_the_prior_grant_and_allows_retry() {
        let dir = tempfile::tempdir().expect("private fixture");
        let mut store = ProfileStore::open(dir.path()).expect("open");
        let owner = store.create("Home").expect("profile").id;
        let client = ClientId("tv".into());
        let key = Provider::YouTube(&client);
        let rotated = youtube(&client, "new-private-token");
        store
            .save_grant(owner, &youtube(&client, "old"))
            .expect("initial");
        // SQLite's query-only pragma simulates a read-only store without filesystem changes.
        store
            .connection
            .batch_execute("PRAGMA query_only = ON")
            .expect("read-only fixture");
        let error = store.save_grant(owner, &rotated).expect_err("read-only");
        assert!(matches!(error, StoreError::Storage(_)));
        assert!(!format!("{error:?} {error}").contains("new-private-token"));
        assert_eq!(
            store.load_grant(owner, key).expect("retained"),
            Some(youtube(&client, "old"))
        );
        drop(store);
        let mut store = ProfileStore::open(dir.path()).expect("writable again");
        store.save_grant(owner, &rotated).expect("retry");
        assert_eq!(store.load_grant(owner, key).expect("saved"), Some(rotated));
    }

    /// spec: docs/specs/profile-store.spec.md#provider-grants
    #[test]
    fn invalid_grants_and_missing_profiles_never_replace_a_session_or_expose_secrets() {
        let dir = tempfile::tempdir().expect("private fixture");
        let mut store = ProfileStore::open(dir.path()).expect("open");
        let owner = store.create("Home").expect("profile").id;
        let server = "https://example.invalid";
        let grant = jellyfin(server, "user", "private");
        store.save_grant(owner, &grant).expect("initial");
        assert!(!format!("{:?}", Secret("private".into())).contains("private"));
        assert!(!format!("{grant:?}").contains("private"));
        assert!(!format!("{grant:?}").contains(server));
        for missing in [ProfileId(0), ProfileId(999), ProfileId(u64::MAX)] {
            assert!(matches!(
                store.save_grant(missing, &grant),
                Err(StoreError::MissingProfile)
            ));
            assert!(matches!(
                store.load_grant(missing, Provider::Jellyfin),
                Err(StoreError::MissingProfile)
            ));
            assert!(matches!(
                store.remove_grant(missing, Provider::Jellyfin),
                Err(StoreError::MissingProfile)
            ));
        }
        for invalid in [
            jellyfin("https://private@server.invalid", "user", "token"),
            jellyfin("https://server.invalid?private", "user", "token"),
            jellyfin("https:///path", "user", "token"),
            jellyfin("https://host.invalid#fragment", "user", "token"),
            jellyfin("https://host.invalid\\path", "user", "token"),
            jellyfin(server, " ", "private"),
            jellyfin(server, "user", "private\n"),
            Grant::Plex {
                account_token: Secret(String::new()),
                machine_id: None,
            },
            Grant::Plex {
                account_token: Secret("private".into()),
                machine_id: Some(MachineId(" padded".into())),
            },
            youtube(&ClientId(String::new()), "private"),
            youtube(&ClientId("tv".into()), ""),
            twitch(&ClientId(String::new()), "private"),
            twitch(&ClientId("tv".into()), "private\n"),
        ] {
            let err = store
                .save_grant(owner, &invalid)
                .expect_err("invalid grant");
            assert!(matches!(err, StoreError::InvalidGrant));
            assert!(!format!("{err:?} {err}").contains("private"));
        }
        let invalid_client = ClientId(" ".into());
        assert!(matches!(
            store.load_grant(owner, Provider::YouTube(&invalid_client)),
            Err(StoreError::InvalidGrant)
        ));
        assert!(matches!(
            store.remove_grant(owner, Provider::YouTube(&invalid_client)),
            Err(StoreError::InvalidGrant)
        ));
        assert_eq!(
            store
                .load_grant(owner, Provider::Jellyfin)
                .expect("prior session"),
            Some(grant)
        );
    }

    /// Removing all `YouTube` grants clears every client for that viewer without touching others.
    /// spec: docs/specs/youtube-source.spec.md#device-authorization
    #[test]
    fn remove_all_youtube_grants_clears_every_client_for_owner_only() {
        let dir = tempfile::tempdir().unwrap();
        let mut store = ProfileStore::open(dir.path()).unwrap();
        let a = store.create("A").unwrap().id;
        let b = store.create("B").unwrap().id;
        let tv = ClientId("tv.apps.googleusercontent.com".into());
        let custom = ClientId("custom.apps.googleusercontent.com".into());
        store.save_grant(a, &youtube(&tv, "a-tv")).unwrap();
        store.save_grant(a, &youtube(&custom, "a-custom")).unwrap();
        store.save_grant(b, &youtube(&tv, "b-tv")).unwrap();

        store.remove_all_youtube_grants(a).unwrap();

        assert_eq!(store.load_grant(a, Provider::YouTube(&tv)).unwrap(), None);
        assert_eq!(
            store.load_grant(a, Provider::YouTube(&custom)).unwrap(),
            None
        );
        assert_eq!(
            store.load_grant(b, Provider::YouTube(&tv)).unwrap(),
            Some(youtube(&tv, "b-tv"))
        );
    }
}
