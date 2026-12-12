//! Isolated household token transport. No shared Android trust roots.
//! spec: docs/specs/television-oauth.spec.md#device
use std::pin::Pin;

use http_body_util::{BodyExt, Full};
use hyper::body::Bytes;
use hyper_util::rt::TokioIo;
use openssl::{
    error::ErrorStack,
    pkey::PKey,
    ssl::{SslConnector, SslMethod, SslVerifyMode, SslVersion},
    x509::{X509, store::X509StoreBuilder},
};

use crate::SourceError;

/// Match the private listener's JSON request limit.
const REQUEST_BYTES: usize = 16 * 1024;
/// Bound both Hyper's header buffer and the decoded body.
const RESPONSE_BYTES: usize = 64 * 1024;

/// Replace the default roots, verify the key pair and require a verified server certificate.
fn connector(pairing: &Pairing) -> Result<SslConnector, ErrorStack> {
    let mut roots = X509StoreBuilder::new()?;
    roots.add_cert(X509::from_pem(pairing.ca.as_bytes())?)?;
    let mut builder = SslConnector::builder(SslMethod::tls_client())?;
    builder.set_cert_store(roots.build());
    builder.set_verify(SslVerifyMode::PEER);
    builder.set_min_proto_version(Some(SslVersion::TLS1_3))?;
    let pem = pairing.identity.as_bytes();
    let leaf = X509::from_pem(pem)?;
    let key = PKey::private_key_from_pem_callback(pem, |_| Ok(0))?;
    builder.set_certificate(&leaf)?;
    builder.set_private_key(&key)?;
    builder.check_private_key()?;
    Ok(builder.build())
}

/// The issuer pins its own root. The ordinary Android transport trusts system roots.
#[derive(Clone)]
pub(crate) struct Paired {
    /// No redirects, proxies, cookies or platform trust roots.
    client: SslConnector,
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

impl crate::YouTubeClient {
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
        let client = connector(&pairing).map_err(|_| invalid)?;
        Ok(Self {
            client_id: pairing.client_id,
            exchange: crate::Exchange::Paired(Paired { client, endpoint }),
        })
    }
}

/// Only accept a canonical origin with no suffix, credentials or query.
pub(super) fn token_endpoint(origin: &str) -> Option<url::Url> {
    let mut url = url::Url::parse(origin).ok()?;
    if url.scheme() != "https" || url.origin().ascii_serialization() != origin {
        return None;
    }
    url.set_path("/token");
    Some(url)
}

impl Paired {
    /// No account bearer or provider address is accepted by this transport.
    pub(crate) fn exchange(
        &self,
        id: &str,
        field: &str,
        value: &str,
    ) -> Result<crate::Response, SourceError> {
        let body = serde_json::json!({"client_id":id,(field):value}).to_string();
        if body.len() > REQUEST_BYTES {
            return Err(SourceError::InvalidResponse);
        }
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|_| SourceError::Transport)?;
        let result = runtime.block_on(async {
            tokio::time::timeout(crate::REQUEST_TIMEOUT, self.post(body)).await
        });
        // A platform resolver stuck in DNS must not delay the account worker on drop.
        runtime.shutdown_background();
        result.map_err(|_| SourceError::Transport)?
    }

    /// One connection, no pool, proxies or redirects. Drive Hyper only within this request's runtime.
    /// Cancellation drops the socket and aborts the driver. A sent grant may have been
    /// processed upstream, so a timeout preserves local authorization and never replays it.
    async fn post(&self, body: String) -> Result<crate::Response, SourceError> {
        let fail = SourceError::Transport;
        let host = self.endpoint.host_str().ok_or(fail)?;
        let name = host
            .strip_prefix('[')
            .and_then(|v| v.strip_suffix(']'))
            .unwrap_or(host);
        let port = self.endpoint.port_or_known_default().ok_or(fail)?;
        let socket = tokio::net::TcpStream::connect((name, port))
            .await
            .map_err(|_| fail)?;
        let ssl = self
            .client
            .configure()
            .and_then(|config| config.into_ssl(name))
            .map_err(|_| fail)?;
        let mut stream = tokio_openssl::SslStream::new(ssl, socket).map_err(|_| fail)?;
        Pin::new(&mut stream).connect().await.map_err(|_| fail)?;
        let (mut sender, connection) = hyper::client::conn::http1::Builder::new()
            .max_buf_size(RESPONSE_BYTES)
            .handshake(TokioIo::new(stream))
            .await
            .map_err(|_| fail)?;
        let request = hyper::Request::post("/token")
            .header(hyper::header::HOST, self.endpoint.authority())
            .header(hyper::header::CONTENT_TYPE, "application/json")
            .header(hyper::header::CONNECTION, "close")
            .body(Full::new(Bytes::from(body)))
            .map_err(|_| fail)?;
        let mut driver = tokio::task::JoinSet::new();
        let _connection = driver.spawn(connection);
        let response = sender.send_request(request).await.map_err(|_| fail)?;
        let status = response.status().as_u16();
        if !matches!(status, 200 | 400 | 401 | 403 | 428 | 429) {
            return Err(SourceError::Http(status));
        }
        let mut reader = response.into_body();
        let mut body = Vec::new();
        while let Some(frame) = reader.frame().await {
            if let Ok(bytes) = frame.map_err(|_| fail)?.into_data() {
                if bytes.len() > RESPONSE_BYTES.saturating_sub(body.len()) {
                    return Err(SourceError::InvalidResponse);
                }
                body.extend_from_slice(&bytes);
            }
        }
        Ok(crate::Response {
            status,
            content_type: None,
            body,
        })
    }
}
