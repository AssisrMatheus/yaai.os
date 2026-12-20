//! Android HTTPS transport for worker-owned requests. The shared client loads
//! Android system roots through native TLS and verifies the host and chain.
//! spec: docs/specs/youtube-source.spec.md#transport

use std::{sync::LazyLock, time::Duration};

use reqwest::{
    Client, Request as HttpRequest,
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
        if let Some(page) = request.page {
            let mut value = reqwest::header::HeaderValue::from_str(page)
                .map_err(|_| SourceError::InvalidResponse)?;
            value.set_sensitive(true);
            builder = builder.header("X-Goog-Pageid", value);
        }
    }
    builder
        .timeout(request.timeout)
        .build()
        .map_err(|_| SourceError::Transport)
}

tokio::task_local! {
    /// Scoped to one synchronous account action, never inherited by unrelated writes.
    static CURRENT: Box<dyn Fn() -> bool>;
}

/// Run a collection read with a liveness probe on the calling Android worker.
/// spec: docs/specs/youtube-source.spec.md#transport
pub fn collection_read<T>(current: impl Fn() -> bool + 'static, read: impl FnOnce() -> T) -> T {
    CURRENT.sync_scope(Box::new(current), read)
}

/// Keep the connection pool and runtime available across reads.
static RUNTIME: LazyLock<Result<tokio::runtime::Runtime, SourceError>> = LazyLock::new(|| {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| SourceError::Transport)
});

/// Dropping the future cancels a pending connection or body without publishing partial data.
async fn while_current<T>(
    read: impl Future<Output = Result<T, SourceError>>,
) -> Result<T, SourceError> {
    const PROBE: Duration = Duration::from_millis(50);
    let mut pending = std::pin::pin!(read);
    while CURRENT.try_with(|current| current()).unwrap_or(true) {
        if let Ok(result) = tokio::time::timeout(PROBE, pending.as_mut()).await {
            return result;
        }
    }
    Err(SourceError::Transport)
}

/// Only signed-in reads participate. Token exchange and anonymous images remain independent.
pub(super) fn transfer(request: &Request<'_>) -> Result<super::Response, SourceError> {
    let runtime = RUNTIME.as_ref().map_err(|error| *error)?;
    if request.bearer.is_some() && CURRENT.try_with(|_| ()).is_ok() {
        runtime.block_on(while_current(fetch(request)))
    } else {
        runtime.block_on(fetch(request))
    }
}

/// Reject an oversized response before extending the output buffer.
fn append(body: &mut Vec<u8>, chunk: &[u8], limit: usize) -> Result<(), SourceError> {
    if chunk.len() > limit.saturating_sub(body.len()) {
        return Err(SourceError::InvalidResponse);
    }
    body.extend_from_slice(chunk);
    Ok(())
}

/// Retain provider status for OAuth and API classification by the caller.
async fn fetch(request: &Request<'_>) -> Result<super::Response, SourceError> {
    let client = CLIENT.as_ref().map_err(|error| *error)?;
    let mut response = client
        .execute(prepare(client, request)?)
        .await
        .map_err(|_| SourceError::Transport)?;
    let status = response.status().as_u16();
    let content_type = response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| SourceError::Transport)? {
        append(&mut body, &chunk, request.limit)?;
    }
    Ok(super::Response {
        status,
        content_type,
        body,
    })
}

mod paired;
pub(super) use paired::Paired;

#[cfg(test)]
use paired::token_endpoint;

#[cfg(test)]
mod paired_tests;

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
            page: None,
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
            page: Some("123456789"),
            user_agent: Some("TV client"),
            ..form
        };
        let wire = prepare(client, &tv).unwrap();
        assert_eq!(wire.headers()[CONTENT_TYPE], "application/json");
        assert_eq!(wire.headers()[USER_AGENT], "TV client");
        assert_eq!(wire.headers()[AUTHORIZATION], "Bearer private-value");
        assert!(wire.headers()[AUTHORIZATION].is_sensitive());
        assert_eq!(wire.headers()["X-Goog-Pageid"], "123456789");
        assert!(wire.headers()["X-Goog-Pageid"].is_sensitive());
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
            page: None,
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
        let mut body = Vec::new();
        append(&mut body, b"abc", 3).unwrap();
        assert_eq!(
            append(&mut body, b"d", 3),
            Err(SourceError::InvalidResponse)
        );
        assert_eq!(body, b"abc");
    }

    /// A superseded request never opens a socket and cannot cancel the next action.
    #[test]
    fn collection_cancellation_ends_with_its_scope() {
        let request = Request {
            endpoint: "https://www.youtube.com/",
            body: None,
            bearer: Some("fixture"),
            page: None,
            user_agent: None,
            timeout: REQUEST_TIMEOUT,
            limit: RESPONSE_LIMIT,
        };
        collection_read(
            || false,
            || assert!(matches!(transfer(&request), Err(SourceError::Transport))),
        );
        assert!(CURRENT.try_with(|_| ()).is_err());
    }
}
