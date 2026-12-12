//! plex.tv: PIN sign-in and the account's server list.

use std::time::Duration;

use url::Url;

use crate::transport::{Method, REQUEST_TIMEOUT, Request, Transport};
use crate::wire::{self, Pin, Resource, ResourceConnection};
use crate::{AccountToken, ClientIdentity, PlexError, ServerToken};

/// PIN routes.
const PINS_URL: &str = "https://plex.tv/api/v2/pins";
/// Resources route.
const RESOURCES_URL: &str = "https://clients.plex.tv/api/v2/resources";
/// Where the person enters the PIN code.
const LINK_URL: &str = "https://plex.tv/link";

/// A PIN waiting for the person to enter its code.
// spec: docs/specs/plex-source.spec.md#pin-sign-in
#[derive(Clone, PartialEq, Eq)]
pub struct PinCode {
    /// Identifier used for polling.
    id: u64,
    /// Code shown to the person.
    pub code: String,
    /// Lifetime reported when the PIN was created.
    pub expires_in: Duration,
    /// Page where the person enters the code.
    pub link_url: Url,
}

impl std::fmt::Debug for PinCode {
    // The identifier and code can be polled for the token, so neither is shown.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PinCode")
            .field("expires_in", &self.expires_in)
            .field("link_url", &self.link_url.as_str())
            .finish_non_exhaustive()
    }
}

/// The state of a PIN after one poll.
// spec: docs/specs/plex-source.spec.md#pin-sign-in
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PinOutcome {
    /// The person has not entered the code yet.
    Pending,
    /// Signed in.
    Authorized(AccountToken),
    /// The PIN expired or no longer exists; create another.
    Expired,
}

/// One address of a server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Connection {
    /// HTTPS origin.
    pub uri: Url,
    /// On the same network as the server.
    pub local: bool,
    /// Through the Plex relay.
    pub relay: bool,
}

/// A Plex Media Server the account can reach.
// spec: docs/specs/plex-source.spec.md#server-choice
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlexServer {
    /// Machine identifier.
    pub machine_id: String,
    /// Display name.
    pub name: String,
    /// Whether the account owns it.
    pub owned: bool,
    /// Server version, when reported.
    pub version: Option<String>,
    /// Access token for this server.
    pub token: ServerToken,
    /// HTTPS addresses: local, then remote, then relay.
    pub connections: Vec<Connection>,
}

/// The household's plex.tv account client.
#[derive(Debug)]
pub struct PlexAccount<T> {
    /// This device's identity.
    identity: ClientIdentity,
    /// The HTTP port.
    transport: T,
}

impl<T: Transport> PlexAccount<T> {
    /// A client sending through `transport`.
    pub fn new(identity: ClientIdentity, transport: T) -> Self {
        Self {
            identity,
            transport,
        }
    }

    /// Creates a PIN for the link page.
    ///
    /// # Errors
    ///
    /// Returns [`PlexError`] when plex.tv fails or answers malformed.
    // spec: docs/specs/plex-source.spec.md#pin-sign-in
    pub fn start_pin(&self) -> Result<PinCode, PlexError> {
        let pin: Pin = wire::send_json(
            &self.transport,
            &self.request(Method::Post, plex_url(PINS_URL)?),
        )?;
        if pin.code.trim().is_empty() {
            return Err(PlexError::Malformed("pin code"));
        }
        let seconds = pin
            .expires_in
            .and_then(|s| u64::try_from(s).ok())
            .filter(|s| *s > 0);
        let Some(seconds) = seconds else {
            return Err(PlexError::Malformed("pin lifetime"));
        };
        Ok(PinCode {
            id: pin.id,
            code: pin.code,
            expires_in: Duration::from_secs(seconds),
            link_url: plex_url(LINK_URL)?,
        })
    }

    /// Polls `pin` once.
    ///
    /// # Errors
    ///
    /// Returns [`PlexError`] when plex.tv fails or answers malformed; a missing PIN is [`PinOutcome::Expired`].
    // spec: docs/specs/plex-source.spec.md#pin-sign-in
    pub fn poll_pin(&self, pin: &PinCode) -> Result<PinOutcome, PlexError> {
        let url = plex_url(&format!("{PINS_URL}/{}", pin.id))?;
        let reply: Pin = match wire::send_json(&self.transport, &self.request(Method::Get, url)) {
            Ok(reply) => reply,
            Err(PlexError::NotFound) => return Ok(PinOutcome::Expired),
            Err(error) => return Err(error),
        };
        if let Some(token) = reply.auth_token.filter(|t| !t.trim().is_empty()) {
            return AccountToken::new(&token)
                .map(PinOutcome::Authorized)
                .map_err(|_| PlexError::Malformed("auth token"));
        }
        if reply.expires_in.is_none_or(|s| s <= 0) {
            return Ok(PinOutcome::Expired);
        }
        Ok(PinOutcome::Pending)
    }

    /// Lists the servers the account can use.
    ///
    /// # Errors
    ///
    /// Returns [`PlexError::Unauthorized`] for a revoked token, or another [`PlexError`] when plex.tv fails.
    // spec: docs/specs/plex-source.spec.md#server-choice
    pub fn servers(&self, token: &AccountToken) -> Result<Vec<PlexServer>, PlexError> {
        let mut url = plex_url(RESOURCES_URL)?;
        let _ = url
            .query_pairs_mut()
            .append_pair("includeHttps", "1")
            .append_pair("includeRelay", "1");
        let mut request = self.request(Method::Get, url);
        let (name, value) = token.header();
        request.headers.push((name, value.to_owned()));
        let resources: Vec<serde_json::Value> = wire::send_json(&self.transport, &request)?;
        Ok(wire::rows::<Resource>(resources)
            .filter_map(server)
            .collect())
    }

    /// A request carrying the identity headers.
    fn request(&self, method: Method, url: Url) -> Request {
        Request {
            method,
            url,
            headers: self.identity.headers(),
            timeout: REQUEST_TIMEOUT,
        }
    }
}

/// Parses one of the fixed plex.tv URLs.
fn plex_url(url: &str) -> Result<Url, PlexError> {
    Url::parse(url).map_err(|_| PlexError::InvalidInput("plex.tv url"))
}

/// A usable server from a resource, or `None`.
fn server(resource: Resource) -> Option<PlexServer> {
    if !resource.owned {
        return None;
    }
    let provides_server = resource
        .provides
        .split(',')
        .any(|role| role.trim() == "server");
    let token = resource
        .access_token
        .as_deref()
        .and_then(|t| ServerToken::new(t).ok());
    let (true, Some(token)) = (provides_server, token) else {
        return None;
    };
    if resource.client_identifier.trim().is_empty() || resource.name.trim().is_empty() {
        return None;
    }
    let mut connections: Vec<Connection> = wire::rows::<ResourceConnection>(resource.connections)
        .filter_map(|raw| connection(&raw))
        .collect();
    // Stable sort keeps provider order within each group.
    connections.sort_by_key(|c| match (c.relay, c.local) {
        (false, true) => 0,
        (false, false) => 1,
        (true, _) => 2,
    });
    (!connections.is_empty()).then_some(PlexServer {
        machine_id: resource.client_identifier,
        name: resource.name,
        owned: resource.owned,
        version: resource.product_version,
        token,
        connections,
    })
}

/// An HTTPS origin without user information, path, query or fragment, or `None`.
fn connection(raw: &ResourceConnection) -> Option<Connection> {
    let uri = Url::parse(&raw.uri).ok()?;
    let plain_origin = uri.scheme() == "https"
        && uri.host_str().is_some()
        && uri.username().is_empty()
        && uri.password().is_none()
        && matches!(uri.path(), "" | "/")
        && uri.query().is_none()
        && uri.fragment().is_none();
    plain_origin.then_some(Connection {
        uri,
        local: raw.local,
        relay: raw.relay,
    })
}

#[cfg(test)]
mod tests {
    use super::{PinOutcome, PlexAccount};
    use crate::transport::fake::FakeTransport;
    use crate::transport::{Method, TransportError, TransportFailure};
    use crate::{AccountToken, ClientIdentity, PlexError};

    fn identity() -> ClientIdentity {
        let Ok(identity) =
            ClientIdentity::new("yaai.os", "0.1.0", "device-1", "Living room", "Android")
        else {
            panic!("identity rejected");
        };
        identity
    }

    fn token() -> AccountToken {
        let Ok(token) = AccountToken::new("account-secret") else {
            panic!("token rejected");
        };
        token
    }

    #[test]
    fn pin_sign_in_creates_then_polls_until_authorized() {
        let fake = FakeTransport::default()
            .reply(
                201,
                r#"{"id":42,"code":"AB12","expiresIn":900,"authToken":null}"#,
            )
            .reply(
                200,
                r#"{"id":42,"code":"AB12","expiresIn":880,"authToken":null}"#,
            )
            .reply(
                200,
                r#"{"id":42,"code":"AB12","expiresIn":870,"authToken":"account-secret"}"#,
            );
        let account = PlexAccount::new(identity(), &fake);
        let Ok(pin) = account.start_pin() else {
            panic!("pin failed")
        };
        assert_eq!(pin.code, "AB12");
        assert_eq!(pin.expires_in.as_secs(), 900);
        assert_eq!(pin.link_url.as_str(), "https://plex.tv/link");
        assert!(
            !format!("{pin:?}").contains("AB12"),
            "debug form hides the code"
        );
        assert!(matches!(account.poll_pin(&pin), Ok(PinOutcome::Pending)));
        assert!(matches!(account.poll_pin(&pin), Ok(PinOutcome::Authorized(t)) if t == token()));

        let create = fake.request(0);
        assert_eq!(create.method, Method::Post);
        assert_eq!(create.url.as_str(), "https://plex.tv/api/v2/pins");
        assert_eq!(
            fake.request(1).url.as_str(),
            "https://plex.tv/api/v2/pins/42"
        );
        assert_eq!(
            fake.header(0, "X-Plex-Client-Identifier").as_deref(),
            Some("device-1")
        );
        assert_eq!(
            fake.header(0, "Accept").as_deref(),
            Some("application/json")
        );
        assert_eq!(fake.header(1, "X-Plex-Token"), None);
    }

    #[test]
    fn pin_expires_when_missing_or_out_of_time() {
        let fake = FakeTransport::default()
            .reply(201, r#"{"id":7,"code":"ZZZZ","expiresIn":900}"#)
            .reply(404, "")
            .reply(
                200,
                r#"{"id":7,"code":"ZZZZ","expiresIn":0,"authToken":null}"#,
            );
        let account = PlexAccount::new(identity(), &fake);
        let Ok(pin) = account.start_pin() else {
            panic!("pin failed")
        };
        assert!(matches!(account.poll_pin(&pin), Ok(PinOutcome::Expired)));
        assert!(matches!(account.poll_pin(&pin), Ok(PinOutcome::Expired)));
    }

    #[test]
    fn pin_creation_rejects_malformed_and_failed_answers() {
        let fake = FakeTransport::default()
            .reply(201, r#"{"id":7,"code":"","expiresIn":900}"#)
            .reply(201, r#"{"id":7,"code":"ABCD","expiresIn":-1}"#)
            .reply(201, "<html>")
            .reply(500, "secret-body")
            .fail(TransportError::new(TransportFailure::Timeout));
        let account = PlexAccount::new(identity(), &fake);
        assert!(matches!(
            account.start_pin(),
            Err(PlexError::Malformed("pin code"))
        ));
        assert!(matches!(
            account.start_pin(),
            Err(PlexError::Malformed("pin lifetime"))
        ));
        assert!(matches!(
            account.start_pin(),
            Err(PlexError::Malformed("json"))
        ));
        let Err(error) = account.start_pin() else {
            panic!("500 accepted")
        };
        assert!(matches!(error, PlexError::Http { status: 500 }));
        assert!(!error.to_string().contains("secret-body"));
        assert!(matches!(
            account.start_pin(),
            Err(PlexError::Transport(e)) if e.kind == TransportFailure::Timeout
        ));
    }

    #[test]
    fn servers_keep_https_connections_ordered_local_remote_relay() {
        let fake =
            FakeTransport::default().reply(200, include_str!("../tests/fixtures/resources.json"));
        let account = PlexAccount::new(identity(), &fake);
        let Ok(servers) = account.servers(&token()) else {
            panic!("servers failed")
        };
        assert_eq!(
            servers.len(),
            1,
            "player, tokenless and connectionless resources are dropped"
        );
        let Some(server) = servers.first() else {
            panic!("no server")
        };
        assert_eq!(server.machine_id, "abc123");
        assert_eq!(server.name, "Basement");
        assert!(server.owned);
        assert_eq!(server.token.expose(), "server-secret");
        let uris: Vec<&str> = server.connections.iter().map(|c| c.uri.as_str()).collect();
        assert_eq!(
            uris,
            [
                "https://10-0-0-2.abc123.plex.direct:32400/",
                "https://10-0-0-3.abc123.plex.direct:32400/",
                "https://203-0-113-9.abc123.plex.direct:32400/",
                "https://relay.abc123.plex.direct:8443/",
            ]
        );

        let request = fake.request(0);
        assert_eq!(request.url.host_str(), Some("clients.plex.tv"));
        assert_eq!(request.url.query(), Some("includeHttps=1&includeRelay=1"));
        assert!(
            !request.url.as_str().contains("secret"),
            "token stays out of the URL"
        );
        assert_eq!(
            fake.header(0, "X-Plex-Token").as_deref(),
            Some("account-secret")
        );
    }

    #[test]
    fn revoked_account_token_is_unauthorized() {
        let fake = FakeTransport::default().reply(401, "");
        let account = PlexAccount::new(identity(), &fake);
        assert!(matches!(
            account.servers(&token()),
            Err(PlexError::Unauthorized)
        ));
    }
}
