//! Bounded, credential-free HTTPS reads from the community services.
//! spec: docs/specs/gpui-adapter.spec.md#community-services

use curl::easy::Easy;
use std::time::Duration;

/// Upper bound on one community request, connection included.
const REQUEST_LIMIT: Duration = Duration::from_secs(5);
/// The only hosts a community request may reach.
const ALLOWED_HOSTS: [&str; 2] = ["sponsor.ajay.app", "dearrow-thumb.ajay.app"];
/// Generic client name; it identifies no person, device or account.
const USER_AGENT: &str = "yaai.os";

/// Recoverable community-service failures with no URL, body or transport detail attached.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CommunityError {
    /// The selected URL does not identify exactly one `YouTube` video.
    InvalidSelection,
    /// The service could not be reached or returned an unusable answer.
    Unavailable,
    /// The caller cancelled the request.
    Cancelled,
}

/// One completed transfer; the body is bounded by the caller's limit.
#[derive(Debug)]
pub(super) struct Response {
    /// HTTP status code.
    pub(super) status: u32,
    /// Declared media type, if any.
    pub(super) content_type: Option<String>,
    /// Response body.
    pub(super) body: Vec<u8>,
}

impl Response {
    /// RFC 9110 success class.
    pub(super) fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }
}

/// Accept only HTTPS on an allowed host, on the default port, without user information.
fn allowed(url: &url::Url) -> bool {
    url.scheme() == "https"
        && url
            .host_str()
            .is_some_and(|host| ALLOWED_HOSTS.contains(&host))
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
}

/// Perform one GET with verified TLS, no redirects, no cookies and no credentials.
///
/// `abort` is polled during the transfer; returning `true` stops it with [`CommunityError::Cancelled`].
///
/// # Errors
/// Returns `Unavailable` for a refused origin, a transport failure or a body over `limit`.
pub(super) fn get(
    url: &url::Url,
    limit: usize,
    abort: &(dyn Fn() -> bool + Sync),
) -> Result<Response, CommunityError> {
    if !allowed(url) {
        return Err(CommunityError::Unavailable);
    }
    if abort() {
        return Err(CommunityError::Cancelled);
    }
    let mut easy = Easy::new();
    let mut body = Vec::new();
    let mut oversized = false;
    let mut aborted = false;
    let result = configure(&mut easy, url).and_then(|()| {
        let mut transfer = easy.transfer();
        transfer.write_function(|chunk| {
            if body.len().saturating_add(chunk.len()) > limit {
                oversized = true;
                return Ok(0);
            }
            body.extend_from_slice(chunk);
            Ok(chunk.len())
        })?;
        transfer.progress_function(|_, _, _, _| {
            aborted = abort();
            !aborted
        })?;
        transfer.perform()
    });
    if aborted {
        return Err(CommunityError::Cancelled);
    }
    // Curl errors can quote the request; only a redacted classification leaves this function.
    if oversized || result.is_err() {
        return Err(CommunityError::Unavailable);
    }
    let status = easy
        .response_code()
        .map_err(|_| CommunityError::Unavailable)?;
    let content_type = easy
        .content_type()
        .map_err(|_| CommunityError::Unavailable)?
        .map(str::to_owned);
    Ok(Response {
        status,
        content_type,
        body,
    })
}

/// Apply the transport policy shared by every community request.
fn configure(easy: &mut Easy, url: &url::Url) -> Result<(), curl::Error> {
    easy.url(url.as_str())?;
    easy.get(true)?;
    easy.timeout(REQUEST_LIMIT)?;
    easy.connect_timeout(REQUEST_LIMIT)?;
    easy.follow_location(false)?;
    easy.ssl_verify_peer(true)?;
    easy.ssl_verify_host(true)?;
    easy.useragent(USER_AGENT)?;
    easy.progress(true)
}

#[cfg(test)]
mod tests {
    //! Origin policy and cancellation, checked before any connection is attempted.
    use super::*;

    /// Only HTTPS on the two community hosts may be requested.
    #[test]
    fn refuses_unlisted_origins_without_connecting() {
        for refused in [
            "http://sponsor.ajay.app/api/branding/abcd",
            "https://sponsor.ajay.app:8443/api/branding/abcd",
            "https://user@sponsor.ajay.app/api/branding/abcd",
            "https://sponsor.ajay.app.attacker.invalid/api/branding/abcd",
            "https://www.youtube.com/watch?v=Ab9_-123456",
        ] {
            let url = url::Url::parse(refused).unwrap();
            assert_eq!(
                get(&url, 1, &|| false).unwrap_err(),
                CommunityError::Unavailable,
                "{refused}"
            );
        }
        let allowed = url::Url::parse("https://sponsor.ajay.app/api/branding/abcd").unwrap();
        assert_eq!(
            get(&allowed, 1, &|| true).unwrap_err(),
            CommunityError::Cancelled
        );
    }
}
