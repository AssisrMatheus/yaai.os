//! Viewer-scoped OAuth lifetime on the serial account worker.
//! spec: docs/specs/youtube-source.spec.md#device-authorization
use super::{Account, worker_time};
use serde_json::{Value, json};
use std::{path::Path, sync::Mutex, time::Instant};
use yaai_profile_store::{
    ProfileStore,
    grants::{ClientId, Grant, Provider, Secret},
    youtube_client::{YouTubeClientKind, YouTubeClientRecord},
};
use yaai_services::queue::ProfileId;
use yaai_youtube_source::{
    AccessToken, CachedTvRegistration, DeviceCode, PollOutcome, SourceError, TvOAuthCache,
    YouTubeClient,
};

/// Process-wide in-memory cache of runtime-discovered `YouTube` TV OAuth credentials.
///
/// Coalesces cold discovery across the account worker and tracks any rejected TV pair
/// for this process lifetime. Persisted alongside this in SQLite `youtube_client` (`kind = 'tv'`).
/// spec: docs/specs/youtube-source.spec.md#device-authorization
static TV_OAUTH_CACHE: Mutex<TvOAuthCache> = Mutex::new(TvOAuthCache::new());

/// Origin of the active OAuth client registration for this viewer session.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ClientOrigin {
    /// Explicit Android managed configuration or private household build asset.
    Explicit,
    /// Main `SmartTube`-style path: retrieved from `YouTube` TV's web app and persisted in SQLite.
    TvDiscovered,
    /// Fallback path: user-supplied Google Cloud OAuth credentials pasted via phone QR handoff.
    CustomFallback,
}

/// Failure while opening or running a viewer OAuth operation.
pub(super) enum WorkerError {
    /// Adapter or storage failure.
    Source(SourceError),
    /// `YouTube` TV credentials were unavailable or rejected (or a custom fallback client was
    /// rejected) and the TV should launch the phone OAuth credential handoff.
    NeedCustomClient {
        /// True when Google explicitly rejected previously pasted custom credentials.
        denied: bool,
    },
}

impl From<SourceError> for WorkerError {
    fn from(error: SourceError) -> Self {
        Self::Source(error)
    }
}

/// Convert a persisted SQLite `tv` record into a validated [`CachedTvRegistration`].
fn cached_tv_from_store(store: &mut ProfileStore) -> Option<CachedTvRegistration> {
    let record = store.load_youtube_client(YouTubeClientKind::Tv).ok()??;
    let script_url = record.script_url?;
    CachedTvRegistration::new(record.client_id.0, record.client_secret.0, &script_url).ok()
}

/// Persist a newly discovered `YouTube` TV registration in the owner-only SQLite store.
fn persist_tv_registration(store: &mut ProfileStore, registration: &CachedTvRegistration) {
    let record = YouTubeClientRecord {
        client_id: ClientId(registration.client_id().to_owned()),
        client_secret: Secret(registration.client_secret().to_owned()),
        script_url: Some(registration.script_url().to_owned()),
    };
    // Best-effort persistence: in-memory cache still serves the active session if storage is busy.
    let _ = store.save_youtube_client(YouTubeClientKind::Tv, &record);
}

/// Load a user-supplied fallback OAuth client from SQLite.
fn custom_client_from_store(store: &mut ProfileStore) -> Option<YouTubeClient> {
    let record = store
        .load_youtube_client(YouTubeClientKind::Custom)
        .ok()??;
    YouTubeClient::new(record.client_id.0, record.client_secret.0).ok()
}

/// Return whether `owner` already has a saved `YouTube` refresh grant for `client_id`.
fn has_grant(store: &mut ProfileStore, owner: ProfileId, client_id: &str) -> bool {
    store
        .load_grant(owner, Provider::YouTube(&ClientId(client_id.to_owned())))
        .ok()
        .flatten()
        .is_some()
}

/// Mark a discovered TV client as definitively rejected, clear its SQLite row, and fall back
/// to a saved custom client or prompt for phone paste.
fn abandon_rejected_tv(
    store: &mut ProfileStore,
    rejected: &YouTubeClient,
) -> Result<(YouTubeClient, ClientOrigin), WorkerError> {
    if let Ok(mut cache) = TV_OAUTH_CACHE.lock() {
        cache.mark_rejected(rejected);
    }
    let _ = store.remove_youtube_client(YouTubeClientKind::Tv);
    if let Some(custom) = custom_client_from_store(store) {
        Ok((custom, ClientOrigin::CustomFallback))
    } else {
        Err(WorkerError::NeedCustomClient { denied: false })
    }
}

/// Resolve the active `YouTube` OAuth client:
/// 1. Honor a freshly pasted custom client (`prefer_custom`).
/// 2. Prefer whichever persisted client (`'tv'` if not rejected, else `'custom'`) already holds
///    this viewer's grant so signed-in viewers are never logged out when discovery recovers.
/// 3. Follow `SmartTube`'s main path (live `/tv` discovery + SQLite `'tv'` cache) unless TV
///    credentials were already rejected in this process.
/// 4. Fall back to a saved `'custom'` client or phone paste, while keeping transient outages
///    (`Transport`, HTTP 408/429/5xx) retryable instead of prompting for Google Cloud setup.
fn resolve_discovered_or_fallback(
    store: &mut ProfileStore,
    owner: ProfileId,
    prefer_custom: bool,
) -> Result<(YouTubeClient, ClientOrigin), WorkerError> {
    if prefer_custom && let Some(custom) = custom_client_from_store(store) {
        return Ok((custom, ClientOrigin::CustomFallback));
    }

    let now = worker_time();
    let mut cache = TV_OAUTH_CACHE
        .lock()
        .map_err(|_| SourceError::InvalidResponse)?;
    let cached_tv = cached_tv_from_store(store);
    let saved_tv_client = cached_tv
        .as_ref()
        .and_then(|saved| saved.to_client().ok())
        .filter(|client| !cache.is_rejected(client));

    // Keep an existing viewer's signed-in client stable across restarts and outages.
    if let Some(tv_client) = &saved_tv_client
        && has_grant(store, owner, tv_client.client_id())
    {
        cache.seed(tv_client.clone(), now);
        return Ok((tv_client.clone(), ClientOrigin::TvDiscovered));
    }
    if let Some(custom) = custom_client_from_store(store)
        && has_grant(store, owner, custom.client_id())
    {
        return Ok((custom, ClientOrigin::CustomFallback));
    }

    // If Google already rejected the TV client and its SQLite row was cleared, skip `/tv` fetches.
    // When `cached_tv` is still present (after a transient outage during re-discovery), retry `/tv`.
    if cache.has_rejected() && cached_tv.is_none() {
        drop(cache);
        return if let Some(custom) = custom_client_from_store(store) {
            Ok((custom, ClientOrigin::CustomFallback))
        } else {
            Err(WorkerError::NeedCustomClient { denied: false })
        };
    }

    let had_rejected = cache.has_rejected();
    let mut fresh_tv: Option<CachedTvRegistration> = None;
    let tv_result = cache.get_with(now, || {
        let discovered = YouTubeClient::discover_tv_cached(if had_rejected {
            None
        } else {
            cached_tv.as_ref()
        })?;
        let client = discovered.to_client()?;
        fresh_tv = Some(discovered);
        Ok(client)
    });
    match tv_result {
        Ok(client) => {
            if let Some(discovered) = fresh_tv
                && cached_tv.as_ref() != Some(&discovered)
            {
                persist_tv_registration(store, &discovered);
            }
            Ok((client, ClientOrigin::TvDiscovered))
        }
        Err(error) => {
            if let Some(tv_client) = saved_tv_client {
                cache.seed(tv_client.clone(), now);
                return Ok((tv_client, ClientOrigin::TvDiscovered));
            }
            drop(cache);
            if TvOAuthCache::is_transient_outage(error) {
                return Err(WorkerError::Source(error));
            }
            if cached_tv.is_some() {
                let _ = store.remove_youtube_client(YouTubeClientKind::Tv);
            }
            if let Some(custom) = custom_client_from_store(store) {
                Ok((custom, ClientOrigin::CustomFallback))
            } else {
                Err(WorkerError::NeedCustomClient { denied: false })
            }
        }
    }
}

/// Invalidate rejected `YouTube` TV credentials, attempt fresh discovery once, and fall back
/// to a saved custom client or prompt for phone paste if TV discovery fails or returns the same
/// rejected pair. Transient outages preserve the saved `'tv'` row and return a retryable error.
fn recover_after_tv_rejection(
    store: &mut ProfileStore,
    rejected: &YouTubeClient,
) -> Result<(YouTubeClient, ClientOrigin), WorkerError> {
    let now = worker_time();
    let mut cache = TV_OAUTH_CACHE
        .lock()
        .map_err(|_| SourceError::InvalidResponse)?;
    let mut fresh_tv: Option<CachedTvRegistration> = None;
    let refreshed = cache.refresh_after_rejection_with(now, rejected, || {
        let discovered = YouTubeClient::discover_tv_cached(None)?;
        let client = discovered.to_client()?;
        fresh_tv = Some(discovered);
        Ok(client)
    });
    drop(cache);
    match refreshed {
        Ok(client) => {
            if let Some(discovered) = fresh_tv {
                persist_tv_registration(store, &discovered);
            }
            Ok((client, ClientOrigin::TvDiscovered))
        }
        Err(error) if TvOAuthCache::is_transient_outage(error) => Err(WorkerError::Source(error)),
        Err(_) => abandon_rejected_tv(store, rejected),
    }
}

/// Save a user-supplied Google Cloud OAuth client received via the phone QR handoff.
/// spec: docs/specs/youtube-source.spec.md#device-authorization
pub(super) fn save_custom_client(directory: &Path, payload: &str) -> Result<Value, WorkerError> {
    #[derive(serde::Deserialize)]
    #[serde(rename_all = "camelCase", deny_unknown_fields)]
    struct CustomRegistration {
        /// User's Google Cloud OAuth client identifier.
        client_id: String,
        /// User's Google Cloud OAuth client secret.
        client_secret: String,
    }
    let parsed: CustomRegistration =
        serde_json::from_str(payload).map_err(|_| SourceError::InvalidResponse)?;
    let secret = parsed.client_secret.clone();
    let validated = YouTubeClient::new(parsed.client_id, parsed.client_secret)?;
    let record = YouTubeClientRecord {
        client_id: ClientId(validated.client_id().to_owned()),
        client_secret: Secret(secret),
        script_url: None,
    };
    let mut store = ProfileStore::open(directory).map_err(|_| SourceError::InvalidResponse)?;
    store
        .save_youtube_client(YouTubeClientKind::Custom, &record)
        .map_err(|_| SourceError::InvalidResponse)?;
    Ok(json!({"savedClient": true}))
}

/// Return the stored `YouTube` OAuth client identifier that holds `owner`'s grant for Settings
/// connection status, reading only local SQLite and never blocking `libraryThread` on network I/O.
/// spec: docs/specs/youtube-source.spec.md#device-authorization
pub(crate) fn resolved_client_id(store: &mut ProfileStore, owner: ProfileId) -> Option<String> {
    for kind in [YouTubeClientKind::Tv, YouTubeClientKind::Custom] {
        if let Ok(Some(record)) = store.load_youtube_client(kind)
            && has_grant(store, owner, &record.client_id.0)
        {
            return Some(record.client_id.0);
        }
    }
    None
}

/// The worker may own one viewer and one pending user challenge.
pub(super) struct Viewer {
    /// Identity supplied by the profile picker, never inferred from a grant.
    owner: ProfileId,
    /// Connection used only by this serial worker.
    store: ProfileStore,
    /// Active OAuth authorization client.
    client: YouTubeClient,
    /// Where `client` came from, controlling rejection recovery.
    origin: ClientOrigin,
    /// No access token before a successful durable save.
    session: Option<Account>,
    /// Private challenge and start time.
    challenge: Option<(DeviceCode, Instant)>,
    /// Retry an interrupted save before exchanging another credential.
    pending: Option<AccessToken>,
    /// False until this grant has an explicit channel.
    chosen: bool,
}

impl Viewer {
    /// Use an explicit registration when provided, otherwise follow grant-preserving
    /// `SmartTube` TV credential discovery with SQLite persistence and custom-client fallback.
    pub(super) fn open(
        directory: &Path,
        owner: ProfileId,
        registration: &[u8],
        prefer_custom: bool,
    ) -> Result<Self, WorkerError> {
        let mut store = ProfileStore::open(directory).map_err(|_| SourceError::InvalidResponse)?;
        let (client, origin) = if registration.is_empty() {
            resolve_discovered_or_fallback(&mut store, owner, prefer_custom)?
        } else {
            #[derive(serde::Deserialize)]
            #[serde(rename_all = "camelCase", deny_unknown_fields)]
            struct Registration {
                client_id: String,
                client_secret: String,
            }
            let config: Registration = serde_json::from_slice(registration)
                .map_err(|_| SourceError::MissingConfiguration)?;
            (
                YouTubeClient::new(config.client_id, config.client_secret)?,
                ClientOrigin::Explicit,
            )
        };
        Ok(Self {
            owner,
            store,
            client,
            origin,
            session: None,
            challenge: None,
            pending: None,
            chosen: false,
        })
    }

    /// Reject late actions from the previous profile.
    pub(super) fn matches(&self, owner: ProfileId) -> bool {
        self.owner == owner
    }

    /// Replace the worker's client after re-discovering rotated `YouTube` TV credentials.
    fn install_client(
        client: &mut YouTubeClient,
        origin: &mut ClientOrigin,
        session: &mut Option<Account>,
        fresh: YouTubeClient,
        next_origin: ClientOrigin,
    ) {
        if let Some(account) = session {
            account.client = fresh.clone();
        }
        *client = fresh;
        *origin = next_origin;
    }

    /// Recover from an OAuth client-credential rejection according to the active client origin.
    fn recover_rejection(
        store: &mut ProfileStore,
        client: &mut YouTubeClient,
        origin: &mut ClientOrigin,
        session: &mut Option<Account>,
        error: SourceError,
    ) -> Result<(), WorkerError> {
        match *origin {
            ClientOrigin::Explicit => Err(WorkerError::Source(error)),
            ClientOrigin::TvDiscovered => {
                let (fresh, next_origin) = recover_after_tv_rejection(store, client)?;
                Self::install_client(client, origin, session, fresh, next_origin);
                Ok(())
            }
            ClientOrigin::CustomFallback => {
                let _ = store.remove_youtube_client(YouTubeClientKind::Custom);
                Err(WorkerError::NeedCustomClient { denied: true })
            }
        }
    }

    /// Handle a second client-credential rejection after a TV client retry already failed.
    fn handle_second_rejection(
        store: &mut ProfileStore,
        client: &mut YouTubeClient,
        origin: &mut ClientOrigin,
        session: &mut Option<Account>,
        error: SourceError,
    ) -> Result<(), WorkerError> {
        match *origin {
            ClientOrigin::Explicit => Err(WorkerError::Source(error)),
            ClientOrigin::TvDiscovered => {
                let (fallback, next_origin) = abandon_rejected_tv(store, client)?;
                Self::install_client(client, origin, session, fallback, next_origin);
                Ok(())
            }
            ClientOrigin::CustomFallback => {
                let _ = store.remove_youtube_client(YouTubeClientKind::Custom);
                Err(WorkerError::NeedCustomClient { denied: true })
            }
        }
    }

    /// Delete all `YouTube` grants for this viewer on explicit sign-out or revocation so no
    /// rotated or fallback grant is left orphaned.
    fn forget(&mut self) -> Result<(), SourceError> {
        self.store
            .remove_all_youtube_grants(self.owner)
            .map_err(|_| SourceError::InvalidResponse)?;
        self.session = None;
        self.pending = None;
        self.challenge = None;
        Ok(())
    }

    /// Load the exact profile credential. Never fall back to device-wide authorization.
    fn load_refresh_token(&mut self, handoff: &mut Option<String>) -> Result<String, SourceError> {
        let client = ClientId(self.client.client_id().to_owned());
        let grant = self
            .store
            .load_grant(self.owner, Provider::YouTube(&client))
            .map_err(|_| SourceError::InvalidResponse)?;
        let import = if self.owner == ProfileId(1) {
            handoff.take()
        } else {
            None
        };
        match grant {
            Some(Grant::YouTube { refresh_token, .. }) => Ok(refresh_token.0),
            None if let Some(data) = import => {
                let [id, token]: [String; 2] =
                    serde_json::from_str(&data).map_err(|_| SourceError::MissingConfiguration)?;
                if id != client.0 {
                    return Err(SourceError::MissingConfiguration);
                }
                Ok(token)
            }
            _ => Err(SourceError::NoRefreshToken),
        }
    }

    /// Restore a saved refresh token, recovering from rotated TV or bad custom credentials once.
    fn restore(&mut self, handoff: &mut Option<String>) -> Result<AccessToken, WorkerError> {
        let refresh = self.load_refresh_token(handoff)?;
        match self.client.restore(&refresh) {
            Err(error) if TvOAuthCache::is_client_rejection(error) => {
                let previous_id = self.client.client_id().to_owned();
                Self::recover_rejection(
                    &mut self.store,
                    &mut self.client,
                    &mut self.origin,
                    &mut self.session,
                    error,
                )?;
                let retried = if self.client.client_id() == previous_id {
                    self.client.restore(&refresh)
                } else {
                    let next = self.load_refresh_token(&mut None)?;
                    self.client.restore(&next)
                };
                match retried {
                    Err(second) if TvOAuthCache::is_client_rejection(second) => {
                        Self::handle_second_rejection(
                            &mut self.store,
                            &mut self.client,
                            &mut self.origin,
                            &mut self.session,
                            second,
                        )?;
                        let next = self.load_refresh_token(&mut None)?;
                        self.client.restore(&next).map_err(WorkerError::Source)
                    }
                    other => other.map_err(WorkerError::Source),
                }
            }
            other => other.map_err(WorkerError::Source),
        }
    }

    /// Refresh an active token using disjoint borrows, recovering from client rejection once.
    fn refresh_with(
        store: &mut ProfileStore,
        client: &mut YouTubeClient,
        origin: &mut ClientOrigin,
        account: &mut Account,
    ) -> Result<AccessToken, WorkerError> {
        match client.refresh(&account.token) {
            Err(error) if TvOAuthCache::is_client_rejection(error) => {
                let previous_id = client.client_id().to_owned();
                match *origin {
                    ClientOrigin::Explicit => return Err(WorkerError::Source(error)),
                    ClientOrigin::TvDiscovered => {
                        let (fresh, next_origin) = recover_after_tv_rejection(store, client)?;
                        account.client = fresh.clone();
                        *client = fresh;
                        *origin = next_origin;
                    }
                    ClientOrigin::CustomFallback => {
                        let _ = store.remove_youtube_client(YouTubeClientKind::Custom);
                        return Err(WorkerError::NeedCustomClient { denied: true });
                    }
                }
                if client.client_id() != previous_id {
                    return Err(WorkerError::Source(SourceError::NoRefreshToken));
                }
                match client.refresh(&account.token) {
                    Err(second) if TvOAuthCache::is_client_rejection(second) => {
                        if *origin == ClientOrigin::TvDiscovered {
                            let (fallback, next_origin) = abandon_rejected_tv(store, client)?;
                            account.client = fallback.clone();
                            *client = fallback;
                            *origin = next_origin;
                            Err(WorkerError::Source(SourceError::NoRefreshToken))
                        } else {
                            let _ = store.remove_youtube_client(YouTubeClientKind::Custom);
                            Err(WorkerError::NeedCustomClient { denied: true })
                        }
                    }
                    other => other.map_err(WorkerError::Source),
                }
            }
            other => other.map_err(WorkerError::Source),
        }
    }

    /// Start device sign-in, recovering from rotated TV or bad custom credentials once.
    fn start_sign_in(&mut self) -> Result<DeviceCode, WorkerError> {
        match self.client.start_sign_in() {
            Err(error) if TvOAuthCache::is_client_rejection(error) => {
                Self::recover_rejection(
                    &mut self.store,
                    &mut self.client,
                    &mut self.origin,
                    &mut self.session,
                    error,
                )?;
                match self.client.start_sign_in() {
                    Err(second) if TvOAuthCache::is_client_rejection(second) => {
                        Self::handle_second_rejection(
                            &mut self.store,
                            &mut self.client,
                            &mut self.origin,
                            &mut self.session,
                            second,
                        )?;
                        match self.client.start_sign_in() {
                            Err(third)
                                if self.origin == ClientOrigin::CustomFallback
                                    && TvOAuthCache::is_client_rejection(third) =>
                            {
                                let _ = self.store.remove_youtube_client(YouTubeClientKind::Custom);
                                Err(WorkerError::NeedCustomClient { denied: true })
                            }
                            other => other.map_err(WorkerError::Source),
                        }
                    }
                    other => other.map_err(WorkerError::Source),
                }
            }
            other => other.map_err(WorkerError::Source),
        }
    }

    /// Poll a pending device challenge using disjoint borrows, recovering from client rejection once.
    fn poll_with(
        store: &mut ProfileStore,
        client: &mut YouTubeClient,
        origin: &mut ClientOrigin,
        session: &mut Option<Account>,
        code: &DeviceCode,
    ) -> Result<PollOutcome, WorkerError> {
        match client.poll_sign_in(code) {
            Err(error) if TvOAuthCache::is_client_rejection(error) => {
                let previous_id = client.client_id().to_owned();
                Self::recover_rejection(store, client, origin, session, error)?;
                if client.client_id() != previous_id {
                    return Err(WorkerError::Source(error));
                }
                match client.poll_sign_in(code) {
                    Err(second) if TvOAuthCache::is_client_rejection(second) => {
                        Self::handle_second_rejection(store, client, origin, session, second)?;
                        Err(WorkerError::Source(second))
                    }
                    other => other.map_err(WorkerError::Source),
                }
            }
            other => other.map_err(WorkerError::Source),
        }
    }

    /// Store rotations before installing the corresponding access token.
    fn commit(&mut self) -> Result<(), SourceError> {
        let token = self.pending.as_ref().ok_or(SourceError::InvalidResponse)?;
        let refresh = token
            .refresh_credential()
            .ok_or(SourceError::NoRefreshToken)?;
        self.store
            .save_grant(
                self.owner,
                &Grant::YouTube {
                    client_id: ClientId(self.client.client_id().to_owned()),
                    refresh_token: Secret(refresh.to_owned()),
                },
            )
            .map_err(|_| SourceError::InvalidResponse)?;
        let page = self
            .store
            .youtube_page(self.owner, &ClientId(self.client.client_id().to_owned()))
            .map_err(|_| SourceError::InvalidResponse)?;
        let mut token = self.pending.take().ok_or(SourceError::InvalidResponse)?;
        token.select_page(page.as_deref().unwrap_or_default())?;
        self.chosen = page.is_some();
        if let Some(account) = &mut self.session {
            account.token = token;
            account.issued = worker_time();
        } else {
            self.session = Some(Account::new(self.client.clone(), token));
        }
        Ok(())
    }

    /// One explicit pairing operation. The platform schedules polls and cancellation.
    fn pairing(
        &mut self,
        action: i32,
        current: impl FnOnce() -> bool,
    ) -> Result<Value, WorkerError> {
        if action == 13 {
            self.forget()?;
            return Ok(json!({"disconnected":true}));
        }
        if action == 12 {
            self.challenge = None;
            return Ok(json!({"cancelled":true}));
        }
        if self.session.is_some() {
            return Err(SourceError::InvalidResponse.into());
        }
        if action == 10 {
            let code = self.start_sign_in()?;
            if !current() {
                return Ok(json!({"cancelled":true}));
            }
            let reply = json!({"code":code.user_code,"url":code.verification_url,"delay":code.interval.as_secs()});
            self.challenge = Some((code, worker_time()));
            return Ok(reply);
        }
        let outcome = {
            let Self {
                store,
                client,
                origin,
                session,
                challenge,
                ..
            } = self;
            let (code, start) = challenge.as_ref().ok_or(SourceError::InvalidResponse)?;
            if start.elapsed() >= code.expires_in {
                PollOutcome::Expired
            } else {
                Self::poll_with(store, client, origin, session, code)?
            }
        };
        if !current() {
            self.challenge = None;
            return Ok(json!({"cancelled":true}));
        }
        match outcome {
            PollOutcome::Authorized(token) => {
                self.challenge = None;
                self.pending = Some(token);
                self.commit()?;
                Ok(json!({"connected":true,"chooseChannel":!self.chosen}))
            }
            PollOutcome::Pending => {
                let (code, _) = self
                    .challenge
                    .as_ref()
                    .ok_or(SourceError::InvalidResponse)?;
                Ok(json!({"delay":code.interval.as_secs()}))
            }
            PollOutcome::SlowDown => {
                let (code, _) = self
                    .challenge
                    .as_mut()
                    .ok_or(SourceError::InvalidResponse)?;
                code.interval = code
                    .interval
                    .saturating_add(std::time::Duration::from_secs(5));
                Ok(json!({"delay":code.interval.as_secs()}))
            }
            PollOutcome::Expired | PollOutcome::Denied => {
                self.challenge = None;
                Ok(json!({"expired":true}))
            }
        }
    }

    /// A rejected read may be retried once. Never blindly repeat a write.
    fn request(
        &mut self,
        action: i32,
        index: i32,
        term: &str,
        handoff: &mut Option<String>,
    ) -> Result<Value, WorkerError> {
        if self.pending.is_some() {
            self.commit()?;
        }
        if self.session.is_none() {
            self.pending = Some(self.restore(handoff)?);
            self.commit()?;
        }
        let renewing = {
            let Self {
                store,
                client,
                origin,
                session,
                pending,
                ..
            } = self;
            let account = session.as_mut().ok_or(SourceError::InvalidResponse)?;
            let renewing = account.issued.elapsed().as_secs()
                >= account.token.expires_in.as_secs().saturating_sub(60);
            if renewing {
                *pending = Some(Self::refresh_with(store, client, origin, account)?);
            }
            renewing
        };
        if renewing {
            self.commit()?;
        }
        {
            let Self {
                store,
                client,
                origin,
                session,
                pending,
                ..
            } = self;
            let account = session.as_mut().ok_or(SourceError::InvalidResponse)?;
            match account.request(action, index, term) {
                Err(SourceError::Unauthorized) if !renewing => {
                    *pending = Some(Self::refresh_with(store, client, origin, account)?);
                }
                other => return other.map_err(WorkerError::Source),
            }
        }
        self.commit()?;
        if crate::youtube_retry::read_only(action) {
            self.session
                .as_mut()
                .ok_or(SourceError::InvalidResponse)?
                .request(action, index, term)
                .map_err(WorkerError::Source)
        } else {
            Err(SourceError::InvalidResponse.into())
        }
    }

    /// Consume only this viewer's most recent channel list and reset all channel-bound state.
    /// spec: docs/specs/youtube-source.spec.md#channel-selection
    fn choose_channel(&mut self, index: i32, ticket: &str) -> Result<Value, SourceError> {
        let invalid = SourceError::InvalidQuery;
        let account = self.session.as_mut().ok_or(invalid)?;
        let (_, rows) = account
            .picker
            .as_ref()
            .filter(|(key, _)| ticket.parse::<i32>() == Ok(*key))
            .ok_or(invalid)?;
        let page = rows
            .get(usize::try_from(index).map_err(|_| invalid)?)
            .ok_or(invalid)?
            .page();
        let mut token = account.token.clone();
        token.select_page(page)?;
        self.store
            .set_youtube_page(
                self.owner,
                &ClientId(self.client.client_id().to_owned()),
                Some(page),
            )
            .map_err(|_| SourceError::InvalidResponse)?;
        let issued = account.issued;
        *account = Account::new(self.client.clone(), token);
        account.issued = issued;
        self.chosen = true;
        Ok(json!({"channelSaved":true}))
    }

    /// Only definitive revocation retires a stored grant. Client switches clear the active
    /// in-memory session so subsequent sign-in is unblocked and stale refresh tokens cannot
    /// be sent to the replacement client.
    pub(super) fn run(
        &mut self,
        action: i32,
        index: i32,
        term: &str,
        handoff: &mut Option<String>,
        current: impl FnOnce() -> bool,
    ) -> Result<Value, WorkerError> {
        if matches!(action, 10..=13) {
            return self.pairing(action, current);
        }
        if action == 55 {
            if !current() {
                return Err(SourceError::InvalidQuery.into());
            }
            return self
                .choose_channel(index, term)
                .map_err(WorkerError::Source);
        }
        let mut result = self.request(action, index, term, handoff);
        if action == 0
            && !self.chosen
            && let Ok(reply) = &mut result
        {
            reply["chooseChannel"] = json!(true);
        }
        if let Err(error) = &result {
            match error {
                WorkerError::Source(SourceError::Revoked) => {
                    self.forget()?;
                }
                WorkerError::Source(SourceError::NoRefreshToken)
                | WorkerError::NeedCustomClient { .. } => {
                    self.session = None;
                    self.pending = None;
                    self.challenge = None;
                }
                WorkerError::Source(
                    SourceError::MissingConfiguration
                    | SourceError::Transport
                    | SourceError::Http(_)
                    | SourceError::InvalidResponse
                    | SourceError::MembershipPending
                    | SourceError::Unauthorized
                    | SourceError::InsufficientScope
                    | SourceError::InvalidVideoId
                    | SourceError::InvalidQuery,
                ) => {}
            }
        }
        result
    }
}
