//! Android community requests use system roots and an isolated credential-free client.
//! spec: docs/specs/youtube-source.spec.md#community-services

use super::{CommunityError, REQUEST_LIMIT, Response, USER_AGENT};
use reqwest::{Client, Request, header::CONTENT_TYPE, redirect::Policy};
use std::{sync::LazyLock, time::Duration};
use tokio::runtime::{Builder, Runtime};

/// Workers drive their own futures, including the cancellation timer.
static RUNTIME: LazyLock<Result<Runtime, CommunityError>> = LazyLock::new(|| {
    Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| CommunityError::Unavailable)
});

/// Keep account cookies, headers, pairing certificates and proxies out of community requests.
static CLIENT: LazyLock<Result<Client, CommunityError>> = LazyLock::new(|| {
    Client::builder()
        .use_native_tls()
        .https_only(true)
        .no_proxy()
        .redirect(Policy::none())
        .build()
        .map_err(|_| CommunityError::Unavailable)
});

/// Check even while waiting for the first byte.
const POLL_INTERVAL: Duration = Duration::from_millis(50);

/// Apply the deadline to the entire exchange, including reading the body.
fn prepare(client: &Client, url: &url::Url) -> Result<Request, CommunityError> {
    client
        .get(url.clone())
        .header(reqwest::header::USER_AGENT, USER_AGENT)
        .timeout(REQUEST_LIMIT)
        .build()
        .map_err(|_| CommunityError::Unavailable)
}

/// Dropping the pending GET discards the partial body. No state is committed until completion.
pub(super) fn transfer(
    url: &url::Url,
    limit: usize,
    abort: &(dyn Fn() -> bool + Sync),
) -> Result<Response, CommunityError> {
    let runtime = RUNTIME.as_ref().map_err(|error| *error)?;
    runtime.block_on(async {
        let mut request = std::pin::pin!(fetch(url, limit));
        loop {
            if abort() {
                return Err(CommunityError::Cancelled);
            }
            if let Ok(result) = tokio::time::timeout(POLL_INTERVAL, request.as_mut()).await {
                return result;
            }
        }
    })
}

/// Bound the body even if the server omits the content length.
async fn fetch(url: &url::Url, limit: usize) -> Result<Response, CommunityError> {
    let client = CLIENT.as_ref().map_err(|error| *error)?;
    let mut response = client
        .execute(prepare(client, url)?)
        .await
        .map_err(|_| CommunityError::Unavailable)?;
    let status = u32::from(response.status().as_u16());
    let content_type = response
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let mut body = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| CommunityError::Unavailable)?
    {
        super::append(&mut body, &chunk, limit)?;
    }
    Ok(Response {
        status,
        content_type,
        body,
    })
}

/// Inspect Android policy on the host without opening a connection.
#[test]
fn android_get_is_bounded_credential_free_and_cancellable() {
    let url = url::Url::parse("https://sponsor.ajay.app/api/branding/62be").unwrap();
    let wire = prepare(CLIENT.as_ref().unwrap(), &url).unwrap();
    assert_eq!(wire.method(), reqwest::Method::GET);
    assert_eq!(wire.timeout(), Some(&REQUEST_LIMIT));
    assert!(!wire.headers().contains_key(reqwest::header::AUTHORIZATION));
    assert!(!wire.headers().contains_key(reqwest::header::COOKIE));
    assert_eq!(
        transfer(&url, 4, &|| true).unwrap_err(),
        CommunityError::Cancelled
    );
}
