//! Pair with a signed-in Jellyfin device from a synchronous worker.
//! The caller schedules polls, owns elapsed time and drops the challenge on
//! cancellation, expiry, denial or success.
//! spec: docs/specs/jellyfin-source.spec.md#quick-connect

use std::{fmt, time::Duration};

use serde::Deserialize;
use serde_json::json;

use super::{Error, Jellyfin, Server, valid_id};

/// Server's pending request lifetime.
const LIFETIME: Duration = Duration::from_secs(600);
/// Device pairing code width.
const CODE_DIGITS: usize = 6;

/// Pairing state returned by the server.
/// spec: docs/specs/jellyfin-source.spec.md#quick-connect
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct Challenge {
    /// User-facing pairing code.
    code: String,
    /// Worker-only credential for polling.
    secret: String,
}

/// A code and its matching secret bound to one server and device.
/// spec: docs/specs/jellyfin-source.spec.md#quick-connect
pub struct QuickConnect {
    /// Same identity and origin for all polls.
    server: Server,
    /// Server-issued pending request.
    challenge: Challenge,
}

impl fmt::Debug for QuickConnect {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("QuickConnect").finish_non_exhaustive()
    }
}

impl QuickConnect {
    /// Start a single pairing request on the configured server.
    /// spec: docs/specs/jellyfin-source.spec.md#quick-connect
    /// # Errors
    /// Returns configuration, transport, authorization or response errors.
    pub fn initiate(base: &str, device_id: &str) -> Result<Self, Error> {
        Self::start(Server::new(base, device_id)?)
    }

    /// Validate the code before exposing it to the display.
    /// spec: docs/specs/jellyfin-source.spec.md#quick-connect
    fn start(server: Server) -> Result<Self, Error> {
        let request = server
            .client
            .post(server.endpoint("QuickConnect/Initiate")?);
        let challenge: Challenge = server.send(request, &server.identity)?;
        if challenge.code.len() != CODE_DIGITS
            || !challenge.code.bytes().all(|b| b.is_ascii_digit())
            || !valid_id(&challenge.secret)
        {
            return Err(Error::InvalidResponse);
        }
        Ok(Self { server, challenge })
    }

    /// Display this code only while the user is pairing.
    /// spec: docs/specs/jellyfin-source.spec.md#quick-connect
    #[must_use]
    pub fn code(&self) -> &str {
        &self.challenge.code
    }

    /// Poll once using monotonic time elapsed since initiation.
    /// Returns None while awaiting approval and a session on approval.
    /// spec: docs/specs/jellyfin-source.spec.md#quick-connect
    /// # Errors
    /// Returns expired at ten minutes, unauthorized for denial or disabled
    /// pairing, and request or response errors for other failures.
    pub fn poll(&self, elapsed: Duration) -> Result<Option<Jellyfin>, Error> {
        if elapsed >= LIFETIME {
            return Err(Error::Expired);
        }
        // * The GET status endpoint exposes the secret to URL logs. Jellyfin
        // looks up an approved session on POST and returns 404 until it exists.
        let request = self
            .server
            .client
            .post(self.server.endpoint("Users/AuthenticateWithQuickConnect")?)
            .json(&json!({"Secret":self.challenge.secret}));
        match self.server.exchange(request) {
            Err(Error::Http(404)) => Ok(None),
            result => result.map(Some),
        }
    }
}

#[cfg(test)]
mod tests {
    //! Offline pairing tests with server-issued fixtures.
    use super::*;
    use crate::Fixture;
    use reqwest::{Method, StatusCode, header::AUTHORIZATION};
    use serde_json::Value;

    /// Start a new pairing with an offline initiation response.
    fn pairing(fixture: Fixture) -> QuickConnect {
        let mut server = Server::new("https://example.invalid/media", "television").unwrap();
        server.fixture = Some(|request| {
            assert_eq!(request.method(), Method::POST);
            assert_eq!(request.url().path(), "/media/QuickConnect/Initiate");
            let identity = request.headers()[AUTHORIZATION].to_str().unwrap();
            assert!(identity.contains(r#"DeviceId="television""#));
            assert!(!identity.contains("Token="));
            (
                StatusCode::OK,
                br#"{"Code":"123456","Secret":"private-pairing-value","Authenticated":false}"#
                    .to_vec(),
            )
        });
        let mut pairing = QuickConnect::start(server).unwrap();
        pairing.server.fixture = Some(fixture);
        pairing
    }

    /// spec: docs/specs/jellyfin-source.spec.md#quick-connect
    #[test]
    fn pending_exchange_posts_only_to_original_server_without_secret_in_url() {
        let pending = pairing(|request| {
            assert_eq!(request.method(), Method::POST);
            assert_eq!(
                request.url().as_str(),
                "https://example.invalid/media/Users/AuthenticateWithQuickConnect"
            );
            let body: Value =
                serde_json::from_slice(request.body().unwrap().as_bytes().unwrap()).unwrap();
            assert_eq!(body, json!({"Secret":"private-pairing-value"}));
            assert!(
                request.headers()[AUTHORIZATION]
                    .to_str()
                    .unwrap()
                    .contains(r#"DeviceId="television""#)
            );
            (StatusCode::NOT_FOUND, Vec::new())
        });
        assert_eq!(pending.code(), "123456");
        let debug = format!("{pending:?}");
        assert!(!debug.contains("private-pairing-value"));
        assert!(!debug.contains(pending.code()));
        assert!(pending.poll(Duration::from_secs(599)).unwrap().is_none());
    }

    /// spec: docs/specs/jellyfin-source.spec.md#quick-connect
    #[test]
    fn expiry_stops_requests_at_ten_minutes() {
        let pending = pairing(|_| panic!("Expired code sent to server"));
        assert_eq!(
            pending.poll(Duration::from_secs(600)).unwrap_err(),
            Error::Expired
        );
    }

    /// spec: docs/specs/jellyfin-source.spec.md#quick-connect
    #[test]
    fn denial_and_failures_do_not_expose_credentials_or_look_pending() {
        let pending = pairing(|_| (StatusCode::FORBIDDEN, b"private-pairing-value".to_vec()));
        let error = pending.poll(Duration::ZERO).unwrap_err();
        assert_eq!(error, Error::Unauthorized);
        assert!(!format!("{error:?}{error}").contains("private-pairing-value"));
        let failed = pairing(|_| (StatusCode::BAD_GATEWAY, Vec::new()));
        assert_eq!(failed.poll(Duration::ZERO).unwrap_err(), Error::Http(502));
        let malformed = pairing(|_| (StatusCode::OK, br#"{"User":{"Id":"user"}}"#.to_vec()));
        assert_eq!(
            malformed.poll(Duration::ZERO).unwrap_err(),
            Error::InvalidResponse
        );
    }

    /// spec: docs/specs/jellyfin-source.spec.md#quick-connect
    #[test]
    fn approved_pairing_yields_an_authenticated_session() {
        let pending = pairing(|_| {
            (
                StatusCode::OK,
                br#"{"User":{"Id":"person"},"AccessToken":"private-token"}"#.to_vec(),
            )
        });
        let session = pending.poll(Duration::ZERO).unwrap().unwrap();
        assert_eq!(session.user_id(), "person");
        assert!(
            session
                .authorization()
                .ends_with(r#"Token="private-token""#)
        );
        assert!(!format!("{session:?}").contains("private-token"));
    }

    /// spec: docs/specs/jellyfin-source.spec.md#quick-connect
    #[test]
    fn initiation_rejects_disabled_pairing_invalid_codes_and_missing_secrets() {
        let mut server = Server::new("https://example.invalid", "device").unwrap();
        server.fixture = Some(|_| (StatusCode::UNAUTHORIZED, Vec::new()));
        assert_eq!(
            QuickConnect::start(server.clone()).unwrap_err(),
            Error::Unauthorized
        );
        server.fixture = Some(|_| {
            (
                StatusCode::OK,
                br#"{"Code":"bad123","Secret":"private"}"#.to_vec(),
            )
        });
        assert_eq!(
            QuickConnect::start(server.clone()).unwrap_err(),
            Error::InvalidResponse
        );
        server.fixture = Some(|_| (StatusCode::OK, br#"{"Code":"123456","Secret":""}"#.to_vec()));
        assert_eq!(
            QuickConnect::start(server).unwrap_err(),
            Error::InvalidResponse
        );
    }
}
