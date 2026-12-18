//! Viewer-scoped OAuth lifetime on the serial account worker.
//! spec: docs/specs/youtube-source.spec.md#device-authorization
use super::{Account, worker_time};
use serde_json::{Value, json};
use std::{path::Path, time::Instant};
use yaai_profile_store::{
    ProfileStore,
    grants::{ClientId, Grant, Provider, Secret},
};
use yaai_services::queue::ProfileId;
use yaai_youtube_source::{AccessToken, DeviceCode, PollOutcome, SourceError, YouTubeClient};

/// The worker may own one viewer and one pending user challenge.
pub(super) struct Viewer {
    /// Identity supplied by the profile picker, never inferred from a grant.
    owner: ProfileId,
    /// Connection used only by this serial worker.
    store: ProfileStore,
    /// Installation-specific authorization client.
    client: YouTubeClient,
    /// No access token before a successful durable save.
    session: Option<Account>,
    /// Private challenge and start time.
    challenge: Option<(DeviceCode, Instant)>,
    /// Retry an interrupted save before exchanging another credential.
    pending: Option<AccessToken>,
}

impl Viewer {
    /// Use only the private build registration, preserving viewer grants for the same client.
    pub(super) fn open(
        directory: &Path,
        owner: ProfileId,
        registration: &[u8],
    ) -> Result<Self, SourceError> {
        #[derive(serde::Deserialize)]
        #[serde(rename_all = "camelCase", deny_unknown_fields)]
        struct Registration {
            client_id: String,
            client_secret: String,
        }
        let config: Registration =
            serde_json::from_slice(registration).map_err(|_| SourceError::MissingConfiguration)?;
        let client = YouTubeClient::new(config.client_id, config.client_secret)?;
        let store = ProfileStore::open(directory).map_err(|_| SourceError::InvalidResponse)?;
        Ok(Self {
            owner,
            store,
            client,
            session: None,
            challenge: None,
            pending: None,
        })
    }

    /// Reject late actions from the previous profile.
    pub(super) fn matches(&self, owner: ProfileId) -> bool {
        self.owner == owner
    }

    /// Delete just this client and viewer after revocation or confirmed sign-out.
    fn forget(&mut self) -> Result<(), SourceError> {
        self.store
            .remove_grant(
                self.owner,
                Provider::YouTube(&ClientId(self.client.client_id().to_owned())),
            )
            .map_err(|_| SourceError::InvalidResponse)?;
        self.session = None;
        self.pending = None;
        self.challenge = None;
        Ok(())
    }

    /// Load the exact profile credential. Never fall back to device-wide authorization.
    fn restore(&mut self, handoff: &mut Option<String>) -> Result<AccessToken, SourceError> {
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
        let refresh = match grant {
            Some(Grant::YouTube { refresh_token, .. }) => refresh_token.0,
            None if let Some(data) = import => {
                let [id, token]: [String; 2] =
                    serde_json::from_str(&data).map_err(|_| SourceError::MissingConfiguration)?;
                if id != client.0 {
                    return Err(SourceError::MissingConfiguration);
                }
                token
            }
            _ => return Err(SourceError::NoRefreshToken),
        };
        self.client.restore(&refresh)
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
        let token = self.pending.take().ok_or(SourceError::InvalidResponse)?;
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
    ) -> Result<Value, SourceError> {
        if action == 13 {
            self.forget()?;
            return Ok(json!({"disconnected":true}));
        }
        if action == 12 {
            self.challenge = None;
            return Ok(json!({"cancelled":true}));
        }
        if self.session.is_some() {
            return Err(SourceError::InvalidResponse);
        }
        if action == 10 {
            let code = self.client.start_sign_in()?;
            if !current() {
                return Ok(json!({"cancelled":true}));
            }
            let reply = json!({"code":code.user_code,"url":code.verification_url,"delay":code.interval.as_secs()});
            self.challenge = Some((code, worker_time()));
            return Ok(reply);
        }
        let (code, start) = self
            .challenge
            .as_mut()
            .ok_or(SourceError::InvalidResponse)?;
        let outcome = if start.elapsed() >= code.expires_in {
            PollOutcome::Expired
        } else {
            self.client.poll_sign_in(code)?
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
                Ok(json!({"connected":true}))
            }
            PollOutcome::Pending => Ok(json!({"delay":code.interval.as_secs()})),
            PollOutcome::SlowDown => {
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
    ) -> Result<Value, SourceError> {
        if self.pending.is_some() {
            self.commit()?;
        }
        if self.session.is_none() {
            self.pending = Some(self.restore(handoff)?);
            self.commit()?;
        }
        let session = self.session.as_ref().ok_or(SourceError::InvalidResponse)?;
        let renewing = session.issued.elapsed().as_secs()
            >= session.token.expires_in.as_secs().saturating_sub(60);
        if renewing {
            self.pending = Some(self.client.refresh(&session.token)?);
            self.commit()?;
        }
        let account = self.session.as_mut().ok_or(SourceError::InvalidResponse)?;
        match account.request(action, index, term) {
            Err(SourceError::Unauthorized) if !renewing => {
                self.pending = Some(self.client.refresh(&account.token)?);
                self.commit()?;
                if matches!(action, 0 | 1 | 5 | 7 | 29 | 32 | 35..=44 | 46 | 47) {
                    self.session
                        .as_mut()
                        .ok_or(SourceError::InvalidResponse)?
                        .request(action, index, term)
                } else {
                    Err(SourceError::InvalidResponse)
                }
            }
            other => other,
        }
    }

    /// Only definitive revocation retires a stored grant.
    pub(super) fn run(
        &mut self,
        action: i32,
        index: i32,
        term: &str,
        handoff: &mut Option<String>,
        current: impl FnOnce() -> bool,
    ) -> Result<Value, SourceError> {
        if matches!(action, 10..=13) {
            return self.pairing(action, current);
        }
        let result = self.request(action, index, term, handoff);
        if matches!(result, Err(SourceError::Revoked)) {
            self.forget()?;
        }
        result
    }
}
