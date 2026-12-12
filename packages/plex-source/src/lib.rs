//! Plex adapter: PIN sign-in, server choice, library pages, search, resume points, direct playback metadata and
//! server video alternatives.
//!
//! Every call blocks on HTTPS and belongs on a worker thread, never the UI thread. Tokens travel only in headers.
// spec: docs/specs/plex-source.spec.md

mod account;
mod server;
mod transport;
mod wire;

use std::fmt;

pub use account::{Connection, PinCode, PinOutcome, PlexAccount, PlexServer};
pub use server::{
    AudioTrack, Delivery, DirectPlay, DynamicRange, Item, ItemKind, Library, LibraryKind, Page,
    PlaybackState, PlexServerClient, SubtitleTrack,
};
pub use transport::{
    HttpTransport, Method, Request, Response, Transport, TransportError, TransportFailure,
};

/// Header that carries a Plex token.
// spec: docs/specs/plex-source.spec.md#transport
pub const TOKEN_HEADER: &str = "X-Plex-Token";

/// Why a Plex call failed. One variant per caller decision.
// spec: docs/specs/plex-source.spec.md#transport
#[derive(Debug, thiserror::Error)]
pub enum PlexError {
    /// An argument was rejected before any request.
    #[error("invalid plex input: {0}")]
    InvalidInput(&'static str),
    /// Plex rejected the token; sign in again.
    #[error("plex rejected the token")]
    Unauthorized,
    /// The requested PIN, item or library does not exist.
    #[error("plex item not found")]
    NotFound,
    /// Any other unsuccessful HTTP status.
    #[error("plex answered with HTTP {status}")]
    Http {
        /// The status code.
        status: u16,
    },
    /// The exchange failed before a response.
    #[error(transparent)]
    Transport(#[from] TransportError),
    /// The response did not have the expected shape.
    #[error("malformed plex response: {0}")]
    Malformed(&'static str),
    /// No connection of the chosen server answered as that server.
    #[error("no plex connection answered as the chosen server")]
    NoReachableConnection,
    /// The item has no part that can play directly.
    #[error("plex item has no direct playback part")]
    NoDirectPlay,
    /// The server offered no alternative matching the requested delivery.
    #[error("plex offered no matching alternative")]
    NoAlternative,
}

/// How this device introduces itself to Plex.
// spec: docs/specs/plex-source.spec.md#identity
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientIdentity {
    /// `X-Plex-Product`.
    product: String,
    /// `X-Plex-Version`.
    version: String,
    /// `X-Plex-Client-Identifier`, stable per installation.
    client_identifier: String,
    /// `X-Plex-Device-Name`.
    device_name: String,
    /// `X-Plex-Platform`.
    platform: String,
}

impl ClientIdentity {
    /// Validates the identity fields.
    ///
    /// # Errors
    ///
    /// Returns [`PlexError::InvalidInput`] when a field is blank or not visible ASCII.
    pub fn new(
        product: &str,
        version: &str,
        client_identifier: &str,
        device_name: &str,
        platform: &str,
    ) -> Result<Self, PlexError> {
        Ok(Self {
            product: header_value(product, "product")?,
            version: header_value(version, "version")?,
            client_identifier: header_value(client_identifier, "client identifier")?,
            device_name: header_value(device_name, "device name")?,
            platform: header_value(platform, "platform")?,
        })
    }

    /// The identity headers every request carries, plus the JSON accept header.
    fn headers(&self) -> Vec<(&'static str, String)> {
        vec![
            ("Accept", "application/json".to_owned()),
            ("X-Plex-Product", self.product.clone()),
            ("X-Plex-Version", self.version.clone()),
            ("X-Plex-Client-Identifier", self.client_identifier.clone()),
            ("X-Plex-Device-Name", self.device_name.clone()),
            ("X-Plex-Platform", self.platform.clone()),
        ]
    }
}

/// Accepts a nonblank value of visible ASCII and spaces, trimmed.
fn header_value(value: &str, field: &'static str) -> Result<String, PlexError> {
    let value = value.trim_matches(' ');
    if value.is_empty() || !value.chars().all(|c| c == ' ' || c.is_ascii_graphic()) {
        return Err(PlexError::InvalidInput(field));
    }
    Ok(value.to_owned())
}

/// Longest accepted rating or library key, in digits; a `u64` has at most 20.
const MAX_KEY_DIGITS: usize = 20;

/// Accepts a token: nonblank visible ASCII without spaces.
fn token_value(token: &str) -> Result<String, PlexError> {
    let token = header_value(token, "token")?;
    if token.contains(' ') {
        return Err(PlexError::InvalidInput("token"));
    }
    Ok(token)
}

/// Whether `key` is a nonempty run of at most [`MAX_KEY_DIGITS`] ASCII digits.
fn is_key(key: &str) -> bool {
    !key.is_empty() && key.len() <= MAX_KEY_DIGITS && key.bytes().all(|b| b.is_ascii_digit())
}

/// The plex.tv account token from PIN sign-in. Sent only to plex.tv hosts.
#[derive(Clone, PartialEq, Eq)]
pub struct AccountToken(String);

impl AccountToken {
    /// Wraps a token restored from the device store.
    ///
    /// # Errors
    ///
    /// Returns [`PlexError::InvalidInput`] when the token is blank, holds a space or is not visible ASCII.
    pub fn new(token: &str) -> Result<Self, PlexError> {
        token_value(token).map(Self)
    }

    /// The raw token, for persistence through the device store.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// The `X-Plex-Token` header pair.
    #[must_use]
    pub fn header(&self) -> (&'static str, &str) {
        (TOKEN_HEADER, &self.0)
    }
}

impl fmt::Debug for AccountToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("AccountToken(redacted)")
    }
}

/// A server's access token from the resources list. Sent only to that server.
#[derive(Clone, PartialEq, Eq)]
pub struct ServerToken(String);

impl ServerToken {
    /// Wraps a token restored from the device store.
    ///
    /// # Errors
    ///
    /// Returns [`PlexError::InvalidInput`] when the token is blank, holds a space or is not visible ASCII.
    pub fn new(token: &str) -> Result<Self, PlexError> {
        token_value(token).map(Self)
    }

    /// The raw token, for persistence through the device store.
    #[must_use]
    pub fn expose(&self) -> &str {
        &self.0
    }

    /// The `X-Plex-Token` header pair, for the player and artwork loader.
    #[must_use]
    pub fn header(&self) -> (&'static str, &str) {
        (TOKEN_HEADER, &self.0)
    }
}

impl fmt::Debug for ServerToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ServerToken(redacted)")
    }
}

/// A metadata rating key.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ItemKey(String);

impl ItemKey {
    /// Accepts a nonempty key of at most 20 ASCII digits.
    ///
    /// # Errors
    ///
    /// Returns [`PlexError::InvalidInput`] for anything else.
    pub fn new(key: &str) -> Result<Self, PlexError> {
        Self::parse(key).ok_or(PlexError::InvalidInput("item key"))
    }

    /// The key when valid.
    fn parse(key: &str) -> Option<Self> {
        is_key(key).then(|| Self(key.to_owned()))
    }

    /// The key as Plex writes it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// A library section key.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct LibraryKey(String);

impl LibraryKey {
    /// Accepts a nonempty key of at most 20 ASCII digits.
    ///
    /// # Errors
    ///
    /// Returns [`PlexError::InvalidInput`] for anything else.
    pub fn new(key: &str) -> Result<Self, PlexError> {
        Self::parse(key).ok_or(PlexError::InvalidInput("library key"))
    }

    /// The key when valid.
    fn parse(key: &str) -> Option<Self> {
        is_key(key).then(|| Self(key.to_owned()))
    }

    /// The key as Plex writes it.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::{AccountToken, ClientIdentity, ItemKey, LibraryKey, PlexError, ServerToken};

    #[test]
    fn identity_rejects_blank_and_non_ascii_fields() {
        assert!(ClientIdentity::new("yaai", "1", "id\n", "TV", "Android").is_err());
        assert!(matches!(
            ClientIdentity::new("yaai", "1", " ", "tv", "Android"),
            Err(PlexError::InvalidInput("client identifier"))
        ));
        assert!(matches!(
            ClientIdentity::new("yaai", "1", "id", "Salle télé", "Android"),
            Err(PlexError::InvalidInput("device name"))
        ));
        assert!(ClientIdentity::new("yaai", "1", "id", "Living room", "Android").is_ok());
    }

    #[test]
    fn token_debug_never_shows_the_secret() {
        let Ok(token) = AccountToken::new("s3cr3t-token") else {
            panic!("token rejected");
        };
        assert_eq!(format!("{token:?}"), "AccountToken(redacted)");
        assert_eq!(token.header(), ("X-Plex-Token", "s3cr3t-token"));
        assert!(AccountToken::new("has space").is_err());
        let Ok(server) = ServerToken::new("server-secret") else {
            panic!("token rejected");
        };
        assert_eq!(format!("{server:?}"), "ServerToken(redacted)");
    }

    #[test]
    fn keys_accept_only_digits() {
        assert!(ItemKey::new("12345").is_ok());
        assert!(LibraryKey::new("12345678901234567890").is_ok());
        for bad in ["", "12a", "../1", "1/2", "123456789012345678901"] {
            assert!(ItemKey::new(bad).is_err(), "{bad} accepted");
            assert!(LibraryKey::new(bad).is_err(), "{bad} accepted");
        }
    }
}
