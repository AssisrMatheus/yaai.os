//! Android HTTPS transport for worker-owned requests. The shared client loads
//! Android system roots through native TLS and verifies the host and chain.
//! spec: docs/specs/youtube-source.spec.md#transport

use std::{io::Read, sync::LazyLock};

use reqwest::{
    blocking::{Client, Request as HttpRequest},
    header::{CONTENT_TYPE, USER_AGENT},
    redirect::Policy,
};

use super::{Body, Request, SourceError};

/// Reuse the TLS trust store and connection pool across bounded requests.
/// spec: docs/specs/youtube-source.spec.md#transport
static CLIENT: LazyLock<Result<Client, SourceError>> = LazyLock::new(|| {
    Client::builder()
        .use_native_tls()
        .https_only(true)
        .redirect(Policy::none())
        .build()
        .map_err(|_| SourceError::Transport)
});

/// Build the wire request after the common host checks.
/// spec: docs/specs/youtube-source.spec.md#transport
fn prepare(client: &Client, request: &Request<'_>) -> Result<HttpRequest, SourceError> {
    let mut builder = match request.body {
        Some(Body::Form(data)) => client
            .post(request.endpoint)
            .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(data.to_vec()),
        Some(Body::Json(data)) => client
            .post(request.endpoint)
            .header(CONTENT_TYPE, "application/json")
            .body(data.to_vec()),
        None => client.get(request.endpoint),
    };
    if let Some(agent) = request.user_agent {
        builder = builder.header(USER_AGENT, agent);
    }
    if let Some(token) = request.bearer {
        builder = builder.bearer_auth(token);
    }
    builder
        .timeout(request.timeout)
        .build()
        .map_err(|_| SourceError::Transport)
}

/// Read one byte past the limit to distinguish exact-length and oversized bodies.
/// spec: docs/specs/youtube-source.spec.md#transport
fn bounded_body(reader: impl Read, limit: usize) -> Result<Vec<u8>, SourceError> {
    let cap = u64::try_from(limit)
        .ok()
        .and_then(|n| n.checked_add(1))
        .ok_or(SourceError::InvalidResponse)?;
    let mut body = Vec::new();
    let count = reader
        .take(cap)
        .read_to_end(&mut body)
        .map_err(|_| SourceError::Transport)?;
    if count > limit {
        return Err(SourceError::InvalidResponse);
    }
    Ok(body)
}

/// Retain provider errors for OAuth and API classification by the caller.
/// spec: docs/specs/youtube-source.spec.md#transport
#[cfg(target_os = "android")]
pub(super) fn transfer(request: &Request<'_>) -> Result<super::Response, SourceError> {
    let client = CLIENT.as_ref().map_err(|error| *error)?;
    let response = client
        .execute(prepare(client, request)?)
        .map_err(|_| SourceError::Transport)?;
    let status = response.status().as_u16();
    let content_type = response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let body = bounded_body(response, request.limit)?;
    Ok(super::Response {
        status,
        content_type,
        body,
    })
}

/// The issuer pins its own root. The ordinary Android transport trusts system roots.
#[derive(Clone)]
pub(super) struct Paired {
    /// No redirects, proxies, cookies or platform trust roots.
    client: Client,
    /// Installation-local token route.
    endpoint: url::Url,
}

/// Private installation file. Neither account data nor the Google secret belong here.
#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Pairing {
    /// Exact HTTPS origin.
    origin: String,
    /// Public device client.
    client_id: String,
    /// Certificate authority dedicated to this installation.
    ca: String,
    /// Device certificate chain and PKCS8 key in PEM format.
    identity: String,
}

impl super::YouTubeClient {
    /// Construct an isolated TV client from a privately provisioned pairing.
    ///
    /// # Errors
    /// Rejects malformed origins, certificates, keys and identifiers before I/O.
    /// spec: docs/specs/television-oauth.spec.md#device
    pub fn paired(config: &[u8]) -> Result<Self, SourceError> {
        let invalid = SourceError::MissingConfiguration;
        let pairing: Pairing = serde_json::from_slice(config).map_err(|_| invalid)?;
        let endpoint = token_endpoint(&pairing.origin).ok_or(invalid)?;
        if pairing.client_id.is_empty() || pairing.client_id.contains(char::is_whitespace) {
            return Err(invalid);
        }
        let ca = reqwest::Certificate::from_pem(pairing.ca.as_bytes()).map_err(|_| invalid)?;
        let identity =
            reqwest::Identity::from_pem(pairing.identity.as_bytes()).map_err(|_| invalid)?;
        let client = Client::builder()
            .use_rustls_tls()
            .tls_built_in_root_certs(false)
            .add_root_certificate(ca)
            .identity(identity)
            .https_only(true)
            .no_proxy()
            .redirect(Policy::none())
            .timeout(super::REQUEST_TIMEOUT)
            .build()
            .map_err(|_| invalid)?;
        Ok(Self {
            client_id: pairing.client_id,
            exchange: super::Exchange::Paired(Paired { client, endpoint }),
        })
    }
}

/// Only accept a canonical origin with no suffix, credentials or query.
fn token_endpoint(origin: &str) -> Option<url::Url> {
    let mut url = url::Url::parse(origin).ok()?;
    if url.scheme() != "https" || url.origin().ascii_serialization() != origin {
        return None;
    }
    url.set_path("/token");
    Some(url)
}

impl Paired {
    /// No account bearer or provider address is accepted by this transport.
    pub(super) fn exchange(
        &self,
        id: &str,
        field: &str,
        value: &str,
    ) -> Result<super::Response, SourceError> {
        let body = serde_json::json!({"client_id":id,(field):value}).to_string();
        if body.len() > 16 * 1024 {
            return Err(SourceError::InvalidResponse);
        }
        let response = self
            .client
            .post(self.endpoint.clone())
            .header(CONTENT_TYPE, "application/json")
            .body(body)
            .send()
            .map_err(|_| SourceError::Transport)?;
        let status = response.status().as_u16();
        if !matches!(status, 200 | 400 | 401 | 403 | 428 | 429) {
            return Err(SourceError::Http(status));
        }
        Ok(super::Response {
            status,
            content_type: None,
            body: bounded_body(response, 64 * 1024)?,
        })
    }
}

#[cfg(test)]
mod tests {
    //! Inspect Android wire requests on the host without contacting Google.
    use super::*;
    use crate::{REQUEST_TIMEOUT, RESPONSE_LIMIT, THUMBNAIL_LIMIT, THUMBNAIL_TIMEOUT, TOKEN_URL};
    use reqwest::{Method, header::AUTHORIZATION};

    /// spec: docs/specs/television-oauth.spec.md#device
    #[test]
    fn token_authority_is_an_exact_origin() {
        assert_eq!(
            token_endpoint("https://home.invalid:19191")
                .unwrap()
                .as_str(),
            "https://home.invalid:19191/token"
        );
        for bad in [
            "http://home.invalid",
            "https://u@home.invalid",
            "https://home.invalid/",
            "https://home.invalid/..",
            "https://home.invalid?a",
            "https://home.invalid#b",
        ] {
            assert!(token_endpoint(bad).is_none());
        }
        let bad = br#"{"client_id":"test","origin":"https://home.invalid","ca":"invalid","identity":"secret"}"#;
        assert!(matches!(
            crate::YouTubeClient::paired(bad),
            Err(SourceError::MissingConfiguration)
        ));
    }

    /// spec: docs/specs/youtube-source.spec.md#transport
    #[test]
    fn oauth_form_and_tv_json_keep_their_content_types_and_credentials() {
        let client = CLIENT.as_ref().unwrap();
        let form = Request {
            endpoint: TOKEN_URL,
            body: Some(Body::Form(b"sample=a%26b")),
            bearer: None,
            user_agent: None,
            timeout: REQUEST_TIMEOUT,
            limit: RESPONSE_LIMIT,
        };
        let wire = prepare(client, &form).unwrap();
        assert_eq!(wire.method(), Method::POST);
        assert_eq!(
            wire.headers()[CONTENT_TYPE],
            "application/x-www-form-urlencoded"
        );
        assert_eq!(wire.body().unwrap().as_bytes().unwrap(), b"sample=a%26b");
        assert!(!wire.headers().contains_key(AUTHORIZATION));
        let tv = Request {
            endpoint: "https://www.youtube.com/youtubei/v1/browse",
            body: Some(Body::Json(b"{}")),
            bearer: Some("private-value"),
            user_agent: Some("TV client"),
            ..form
        };
        let wire = prepare(client, &tv).unwrap();
        assert_eq!(wire.headers()[CONTENT_TYPE], "application/json");
        assert_eq!(wire.headers()[USER_AGENT], "TV client");
        assert_eq!(wire.headers()[AUTHORIZATION], "Bearer private-value");
        assert!(wire.headers()[AUTHORIZATION].is_sensitive());
        assert!(!format!("{wire:?}").contains("private-value"));
        assert_eq!(wire.timeout(), Some(&REQUEST_TIMEOUT));
        let invalid = Request {
            bearer: Some("private\nvalue"),
            ..tv
        };
        assert_eq!(
            prepare(client, &invalid).unwrap_err(),
            SourceError::Transport
        );
    }

    /// spec: docs/specs/youtube-source.spec.md#transport
    #[test]
    fn image_get_has_no_credentials_and_enforces_its_own_timeout() {
        let request = Request {
            endpoint: "https://i.ytimg.com/vi/abc/hqdefault.jpg",
            body: None,
            bearer: None,
            user_agent: None,
            timeout: THUMBNAIL_TIMEOUT,
            limit: THUMBNAIL_LIMIT,
        };
        let wire = prepare(CLIENT.as_ref().unwrap(), &request).unwrap();
        assert_eq!(wire.method(), Method::GET);
        assert!(!wire.headers().contains_key(AUTHORIZATION));
        assert_eq!(wire.timeout(), Some(&THUMBNAIL_TIMEOUT));
    }

    /// spec: docs/specs/youtube-source.spec.md#transport
    #[test]
    fn accepts_the_last_allowed_byte_and_rejects_the_next_one() {
        assert_eq!(bounded_body("abc".as_bytes(), 3).unwrap(), b"abc");
        assert_eq!(
            bounded_body("abcd".as_bytes(), 3),
            Err(SourceError::InvalidResponse)
        );
    }
}
