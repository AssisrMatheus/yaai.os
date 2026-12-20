//! Authorized `YouTube` account adapter. Calls block for at most the request timeout;
//! invoke them on a worker, wait the device interval between polls, and stop at expiry.
//! No credentials or tokens are exposed by diagnostics.

// spec: docs/specs/youtube-source.spec.md
#[cfg(not(target_os = "android"))]
use curl::easy::{Easy, List};
use serde::Deserialize;
use std::{fmt, time::Duration};
use thiserror::Error;

#[cfg(any(target_os = "android", test))]
mod android;
/// Credential-free community titles, thumbnails and sponsor skips.
pub mod community;
#[cfg(any(target_os = "android", test))]
pub use android::collection_read;
/// Single-use read-ahead buffer for one signed-in account.
pub mod read_ahead;
#[cfg(target_os = "android")]
use android::transfer;
/// Select and validate compatible native streams for a requested video.
pub mod streams;
mod tv;
mod tv_oauth;

pub use tv::{
    ChannelPage, Collection, Comment, CommentId, CommentPage, Comments, HomePage, HomeRow,
    Identity, LiveChatMessage, LiveChatPage, PlaybackNonce, PlaybackSession, PlaylistOption,
    Rating, RecordingLabels, SearchChannel, ShelfFeed, VideoChannel, VideoId,
};
pub use tv_oauth::{CachedTvRegistration, TV_CLIENT_CACHE_TTL, TvOAuthCache};

/// Official Google OAuth device code endpoint.
const DEVICE_URL: &str = "https://oauth2.googleapis.com/device/code";
/// Official Google OAuth token endpoint.
const TOKEN_URL: &str = "https://oauth2.googleapis.com/token";
/// Official `YouTube` Data API list endpoint.
const VIDEOS_URL: &str = "https://www.googleapis.com/youtube/v3/videos";
/// Least-privilege scope that permits rating, Watch later and history writes.
const ACCOUNT_SCOPE: &str = "https://www.googleapis.com/auth/youtube";
/// Device authorization grant identifier.
const DEVICE_GRANT: &str = "urn:ietf:params:oauth:grant-type:device_code";
/// Bound each request, including reading the response body.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
/// Page size supported by videos.list.
const PAGE_SIZE: &str = "50";
/// Maximum supported response body in bytes.
const RESPONSE_LIMIT: usize = 1024 * 1024;

/// An adapter failure, deliberately free of credentials and provider response data.
#[derive(Debug, Error, Clone, Copy, PartialEq, Eq)]
pub enum SourceError {
    /// The OAuth client is not configured.
    #[error("YouTube OAuth client is not configured")]
    MissingConfiguration,
    /// Network connection failed or timed out.
    #[error("YouTube request failed")]
    Transport,
    /// The provider refused the request.
    #[error("YouTube request refused (HTTP {0})")]
    Http(u16),
    /// The provider response did not match the expected contract.
    #[error("Invalid YouTube response")]
    InvalidResponse,
    /// An accepted playlist edit still has its original membership on readback.
    #[error("Playlist change not yet confirmed")]
    MembershipPending,
    /// Authorization is no longer valid.
    #[error("YouTube authorization is no longer valid")]
    Unauthorized,
    /// The provider definitively rejected the saved grant.
    #[error("YouTube authorization was revoked or expired")]
    Revoked,
    /// Google granted insufficient access for account collections.
    #[error("YouTube account access requires sign-in")]
    InsufficientScope,
    /// There is no refresh credential in the session.
    #[error("YouTube authorization cannot be refreshed")]
    NoRefreshToken,
    /// A caller-supplied video identifier is not a `YouTube` identifier.
    #[error("Invalid YouTube video identifier")]
    InvalidVideoId,
    /// A search term or page continuation was blank.
    #[error("Enter a YouTube search term or request a fresh page")]
    InvalidQuery,
}

/// Pending device authorization. Only the user-facing code and URL should be displayed.
#[derive(Clone, Deserialize)]
pub struct DeviceCode {
    /// Opaque credential sent only to Google's token endpoint.
    #[serde(rename = "device_code")]
    credential: String,
    /// Code the user enters on their own device.
    pub user_code: String,
    /// Verification address supplied by Google.
    pub verification_url: String,
    /// Minimum delay between poll requests.
    #[serde(deserialize_with = "seconds")]
    pub interval: Duration,
    /// Time before the grant expires.
    #[serde(deserialize_with = "seconds")]
    pub expires_in: Duration,
}

impl fmt::Debug for DeviceCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("DeviceCode").finish_non_exhaustive()
    }
}

/// Worker authorization session, never printed or serialized.
#[derive(Clone, Deserialize)]
pub struct AccessToken {
    /// Credential for authorized API calls.
    #[serde(rename = "access_token")]
    bearer: String,
    /// Selected TV brand channel. The token endpoint cannot choose a page.
    #[serde(skip)]
    page: Option<String>,
    /// Optional credential for obtaining a replacement access token.
    refresh_token: Option<String>,
    /// Granted scopes when the provider includes them.
    scope: Option<String>,
    /// Lifetime of the access token.
    #[serde(deserialize_with = "seconds")]
    pub expires_in: Duration,
}

impl AccessToken {
    /// Refresh credential for the trusted device repository.
    #[must_use]
    pub fn refresh_credential(&self) -> Option<&str> {
        self.refresh_token
            .as_deref()
            .filter(|value| !value.is_empty())
    }
}

impl fmt::Debug for AccessToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccessToken").finish_non_exhaustive()
    }
}

/// Result of a single device authorization poll.
#[derive(Debug, Clone)]
pub enum PollOutcome {
    /// Awaiting the user's decision.
    Pending,
    /// Polling too frequently; increase the interval before retrying.
    SlowDown,
    /// User granted account access.
    Authorized(AccessToken),
    /// Device grant has expired.
    Expired,
    /// User denied access.
    Denied,
}

/// Metadata from a requested video list, without playback credentials.
// spec: docs/specs/youtube-source.spec.md#video-tile-labels
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Video {
    /// Provider's stable video identifier.
    pub id: VideoId,
    /// Human-readable title.
    pub title: String,
    /// Channel display name on the TV tile.
    pub channel: Option<String>,
    /// Publication label in the provider's locale.
    pub published: Option<String>,
    /// View count label in the provider's locale.
    pub views: Option<String>,
    /// Display clock on the thumbnail, unsuitable for playback calculations.
    pub duration: Option<String>,
    /// TV tile explicitly identifies a live broadcast.
    pub live: bool,
    /// The provider lists this result as a music entry.
    pub music: bool,
    /// Display-only history hint. Never a playback seek target.
    pub watched_percent: Option<u8>,
    /// Optional provider thumbnail URL.
    pub thumbnail_url: Option<String>,
    /// External `YouTube` watch page.
    pub watch_url: String,
}

/// One page of videos in provider order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoPage {
    /// Videos on this page.
    pub videos: Vec<Video>,
    /// Opaque token for requesting the next page, if one exists.
    pub next_page_token: Option<String>,
}

/// Explicitly configured Google OAuth and `YouTube` API adapter.
#[derive(Clone)]
pub struct YouTubeClient {
    /// Configured device client identifier.
    client_id: String,
    /// Only a trusted, directly configured host holds the Google secret.
    exchange: Exchange,
}

/// Token operations are separate from all requests using an account bearer.
#[derive(Clone)]
enum Exchange {
    /// Host-controlled client configuration.
    Direct(String),
    /// Dedicated HTTPS client with mutually authenticated installation certificates.
    #[cfg(any(target_os = "android", test))]
    Paired(android::Paired),
}

impl fmt::Debug for YouTubeClient {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("YouTubeClient").finish_non_exhaustive()
    }
}

impl YouTubeClient {
    /// Construct the HTTPS adapter once from configured credentials.
    ///
    /// # Errors
    /// Returns an error when either credential is absent.
    pub fn new(client_id: String, client_secret: String) -> Result<Self, SourceError> {
        if client_id.trim().is_empty() || client_secret.trim().is_empty() {
            return Err(SourceError::MissingConfiguration);
        }
        Ok(Self {
            client_id,
            exchange: Exchange::Direct(client_secret),
        })
    }

    /// Retrieve `YouTube` TV's OAuth client credentials from `YouTube`'s TV web app.
    ///
    /// Performs uncached HTTPS requests to `https://www.youtube.com/tv` and its `base-js` /
    /// `m=base` script (falling back to the legacy `m=main` path), mirroring `SmartTube`.
    /// Callers should cache the resulting client with [`TvOAuthCache`] and SQLite persistence.
    ///
    /// # Errors
    /// Returns transport, HTTP or protocol errors if retrieval or extraction fails.
    // spec: docs/specs/youtube-source.spec.md#device-authorization
    pub fn discover_tv() -> Result<Self, SourceError> {
        tv_oauth::discover_tv()
    }

    /// Retrieve `YouTube` TV's OAuth credentials together with the `base-js` script URL,
    /// skipping the script download when `/tv` still references `cached.script_url()`.
    ///
    /// # Errors
    /// Returns transport, HTTP or protocol errors if retrieval or extraction fails.
    // spec: docs/specs/youtube-source.spec.md#device-authorization
    pub fn discover_tv_cached(
        cached: Option<&CachedTvRegistration>,
    ) -> Result<CachedTvRegistration, SourceError> {
        tv_oauth::discover_tv_cached(cached)
    }

    /// Request a device authorization for the account scope and the values to display.
    ///
    /// # Errors
    /// Returns a request or response error if authorization cannot begin.
    pub fn start_sign_in(&self) -> Result<DeviceCode, SourceError> {
        let response = post_form(
            DEVICE_URL,
            &[
                ("client_id", self.client_id.as_str()),
                ("scope", ACCOUNT_SCOPE),
            ],
        )?;
        let code: DeviceCode = decode_success(&response)?;
        if code.credential.is_empty()
            || code.user_code.is_empty()
            || code.interval.is_zero()
            || code.expires_in.is_zero()
            || !is_https(&code.verification_url)
        {
            return Err(SourceError::InvalidResponse);
        }
        Ok(code)
    }

    /// Make a single poll. The worker controls polling intervals, expiry and cancellation.
    ///
    /// # Errors
    /// Returns an unexpected request or response error.
    pub fn poll_sign_in(&self, code: &DeviceCode) -> Result<PollOutcome, SourceError> {
        let response = self.exchange("device_code", &code.credential, DEVICE_GRANT)?;
        poll_response(&response)
    }

    /// The configured public OAuth client identifier.
    #[must_use]
    pub fn client_id(&self) -> &str {
        &self.client_id
    }

    /// Compare two direct OAuth clients by both identifier and secret without exposing either.
    #[must_use]
    pub fn same_credentials(&self, other: &Self) -> bool {
        if self.client_id != other.client_id {
            return false;
        }
        match (&self.exchange, &other.exchange) {
            (Exchange::Direct(left), Exchange::Direct(right)) => left == right,
            #[cfg(any(target_os = "android", test))]
            _ => false,
        }
    }

    /// Refresh an access token, preserving the previous refresh credential if necessary.
    ///
    /// # Errors
    /// Returns an error when refresh is unavailable or fails.
    pub fn refresh(&self, token: &AccessToken) -> Result<AccessToken, SourceError> {
        let credential = token
            .refresh_credential()
            .ok_or(SourceError::NoRefreshToken)?;
        self.restore(credential)
    }

    /// Exchange a saved refresh credential for an active session.
    ///
    /// # Errors
    /// Returns an authorization, transport or protocol error.
    pub fn restore(&self, credential: &str) -> Result<AccessToken, SourceError> {
        let response = self.exchange("refresh_token", credential, "refresh_token")?;
        refresh_response(&response, credential)
    }

    /// Send only the grant type and its credential to the configured authority.
    fn exchange(&self, field: &str, value: &str, grant: &str) -> Result<Response, SourceError> {
        match &self.exchange {
            Exchange::Direct(secret) => post_form(
                TOKEN_URL,
                &[
                    ("client_id", self.client_id.as_str()),
                    ("client_secret", secret.as_str()),
                    (field, value),
                    ("grant_type", grant),
                ],
            ),
            #[cfg(any(target_os = "android", test))]
            Exchange::Paired(host) => host.exchange(&self.client_id, field, value),
        }
    }

    /// Request one page of the authenticated user's explicit likes.
    ///
    /// # Errors
    /// Returns an error for authorization, transport or malformed metadata.
    pub fn liked_videos(
        &self,
        token: &AccessToken,
        page_token: Option<&str>,
    ) -> Result<VideoPage, SourceError> {
        if token.page.is_some() {
            return tv::channel_likes(token, page_token);
        }
        Self::videos_page(token, page_token, ("myRating", "like"))
    }

    /// Read a filtered Data API video list with its own continuation.
    fn videos_page(
        token: &AccessToken,
        page_token: Option<&str>,
        filter: (&str, &str),
    ) -> Result<VideoPage, SourceError> {
        let mut request = url::Url::parse(VIDEOS_URL).map_err(|_| SourceError::InvalidResponse)?;
        {
            let mut query = request.query_pairs_mut();
            let _ = query
                .append_pair("part", "snippet")
                .append_pair(filter.0, filter.1)
                .append_pair("maxResults", PAGE_SIZE); // Pairs are appended in place.
            if let Some(page) = page_token {
                let _ = query.append_pair("pageToken", page); // Pair is appended in place.
            }
        }
        let response = perform(&Request {
            endpoint: request.as_str(),
            body: None,
            bearer: Some(&token.bearer),
            page: None,
            user_agent: None,
            timeout: REQUEST_TIMEOUT,
            limit: RESPONSE_LIMIT,
        })?;
        let page: VideoPageResponse = decode_success(&response)?;
        page.try_into()
    }
}

/// Maximum duration for optional artwork loads.
const THUMBNAIL_TIMEOUT: Duration = Duration::from_secs(5);
/// Maximum downloaded JPEG size in bytes.
const THUMBNAIL_LIMIT: usize = 2 * 1024 * 1024;

/// Download an optional JPEG thumbnail from the approved `YouTube` asset origin.
///
/// An absent, rejected or unavailable image produces `None` so the caller can
/// display the same fallback. This performs one bounded blocking network request,
/// never follows redirects and never attaches credentials.
#[must_use]
pub fn thumbnail(url: &str) -> Option<Vec<u8>> {
    if !approved_thumbnail(url) && !approved_branding(url) {
        return None;
    }
    let url = url::Url::parse(url).ok()?;
    let response = perform(&Request {
        endpoint: url.as_str(),
        body: None,
        bearer: None,
        page: None,
        user_agent: None,
        timeout: THUMBNAIL_TIMEOUT,
        limit: THUMBNAIL_LIMIT,
    })
    .ok()?;
    jpeg_thumbnail(response)
}

/// Return optional artwork only for successful JPEG responses.
fn jpeg_thumbnail(response: Response) -> Option<Vec<u8>> {
    if !is_success(response.status) {
        return None;
    }
    let content_type = response.content_type.as_deref()?;
    if !content_type
        .split(';')
        .next()?
        .trim()
        .eq_ignore_ascii_case("image/jpeg")
    {
        return None;
    }
    response
        .body
        .starts_with(&[0xff, 0xd8, 0xff])
        .then_some(response.body)
}

/// Private bounded HTTP response; never log its contents.
#[derive(Clone)]
struct Response {
    /// HTTP response code.
    status: u16,
    /// Declared response media type.
    content_type: Option<String>,
    /// Body bytes; bounded during transport.
    body: Vec<u8>,
}

/// Request payload and its declared media type.
#[derive(Clone, Copy)]
enum Body<'a> {
    /// URL-encoded OAuth form.
    Form(&'a [u8]),
    /// JSON document for the TV endpoints.
    Json(&'a [u8]),
}

/// One bounded HTTPS transfer; a missing body sends GET.
struct Request<'a> {
    /// Absolute HTTPS address.
    endpoint: &'a str,
    /// Optional POST payload.
    body: Option<Body<'a>>,
    /// Access token, sent only to approved account hosts.
    bearer: Option<&'a str>,
    /// Numeric identity on signed `YouTube` TV requests only.
    page: Option<&'a str>,
    /// Client identity the endpoint expects.
    user_agent: Option<&'a str>,
    /// Bound on connection and the whole transfer.
    timeout: Duration,
    /// Maximum accepted body in bytes.
    limit: usize,
}

/// Encode a provider form and send it through the common transport.
fn post_form(endpoint: &str, fields: &[(&str, &str)]) -> Result<Response, SourceError> {
    let body = url::form_urlencoded::Serializer::new(String::new())
        .extend_pairs(fields)
        .finish();
    perform(&Request {
        endpoint,
        body: Some(Body::Form(body.as_bytes())),
        bearer: None,
        page: None,
        user_agent: None,
        timeout: REQUEST_TIMEOUT,
        limit: RESPONSE_LIMIT,
    })
}

/// Perform one HTTPS transfer with certificate verification, no redirects and a body cap.
/// spec: docs/specs/youtube-source.spec.md#transport
fn perform(request: &Request<'_>) -> Result<Response, SourceError> {
    if !is_https(request.endpoint) {
        return Err(SourceError::InvalidResponse);
    }
    if request.bearer.is_some() && !bearer_host(request.endpoint) {
        return Err(SourceError::InvalidResponse);
    }
    if let Some(page) = request.page
        && (request.bearer.is_none()
            || !request.endpoint.starts_with("https://www.youtube.com/")
            || !tv::valid_page(page))
    {
        return Err(SourceError::InvalidResponse);
    }
    read_ahead::through(request, || transfer(request))
}

/// Desktop transport. spec: docs/specs/youtube-source.spec.md#transport
#[cfg(not(target_os = "android"))]
fn transfer(request: &Request<'_>) -> Result<Response, SourceError> {
    let mut easy = Easy::new();
    easy.url(request.endpoint).map_err(redact_transport)?;
    easy.timeout(request.timeout).map_err(redact_transport)?;
    easy.connect_timeout(request.timeout)
        .map_err(redact_transport)?;
    easy.follow_location(false).map_err(redact_transport)?;
    easy.ssl_verify_peer(true).map_err(redact_transport)?;
    easy.ssl_verify_host(true).map_err(redact_transport)?;
    if let Some(agent) = request.user_agent {
        easy.useragent(agent).map_err(redact_transport)?;
    }
    let mut headers = List::new();
    match request.body {
        Some(Body::Form(data)) => easy.post_fields_copy(data).map_err(redact_transport)?,
        Some(Body::Json(data)) => {
            easy.post_fields_copy(data).map_err(redact_transport)?;
            headers
                .append("Content-Type: application/json")
                .map_err(redact_transport)?;
        }
        None => {}
    }
    if let Some(token) = request.bearer {
        headers
            .append(&format!("Authorization: Bearer {token}"))
            .map_err(redact_transport)?;
    }
    if let Some(page) = request.page {
        headers
            .append(&format!("X-Goog-Pageid: {page}"))
            .map_err(redact_transport)?;
    }
    easy.http_headers(headers).map_err(redact_transport)?;
    let limit = request.limit;
    let mut body = Vec::new();
    let mut oversized = false;
    let result = {
        let mut transfer = easy.transfer();
        transfer
            .write_function(|chunk| {
                if body.len().saturating_add(chunk.len()) > limit {
                    oversized = true;
                    return Ok(0);
                }
                body.extend_from_slice(chunk);
                Ok(chunk.len())
            })
            .map_err(redact_transport)?;
        transfer.perform()
    };
    if oversized {
        return Err(SourceError::InvalidResponse);
    }
    result.map_err(redact_transport)?;
    let status = u16::try_from(easy.response_code().map_err(redact_transport)?)
        .map_err(|_| SourceError::InvalidResponse)?;
    let content_type = easy
        .content_type()
        .map_err(redact_transport)?
        .map(str::to_owned);
    Ok(Response {
        status,
        content_type,
        body,
    })
}

/// Hosts that may receive the account's access token.
fn bearer_host(endpoint: &str) -> bool {
    url::Url::parse(endpoint).is_ok_and(|url| {
        url.scheme() == "https"
            && matches!(
                url.host_str(),
                Some("www.googleapis.com" | "www.youtube.com" | "s.youtube.com")
            )
            && url.port().is_none()
            && url.username().is_empty()
            && url.password().is_none()
    })
}

/// Curl failures may include request details; expose only a redacted classification.
#[cfg(not(target_os = "android"))]
fn redact_transport(_: curl::Error) -> SourceError {
    SourceError::Transport
}

/// RFC HTTP success status range.
fn is_success(status: u16) -> bool {
    (200..300).contains(&status)
}

/// Channel avatars and banners live on separate, credential-free origins.
// spec: docs/specs/youtube-source.spec.md#channel-page
fn approved_branding(value: &str) -> bool {
    url::Url::parse(value).is_ok_and(|url| {
        url.scheme() == "https"
            && matches!(
                url.host_str(),
                Some("yt3.googleusercontent.com" | "yt3.ggpht.com")
            )
            && url.port().is_none()
            && url.username().is_empty()
            && url.password().is_none()
            && url.path() != "/"
    })
}

/// Accept only the documented `YouTube` image origins and video-thumbnail paths.
fn approved_thumbnail(value: &str) -> bool {
    url::Url::parse(value).is_ok_and(|url| {
        url.scheme() == "https"
            && matches!(
                url.host_str(),
                Some(
                    "i.ytimg.com"
                        | "i1.ytimg.com"
                        | "i2.ytimg.com"
                        | "i3.ytimg.com"
                        | "i4.ytimg.com"
                        | "img.youtube.com"
                )
            )
            && url.port().is_none()
            && url.username().is_empty()
            && url.password().is_none()
            && (url.path().starts_with("/vi/") || url.path().starts_with("/vi_live/"))
    })
}

/// Provider error response; only the stable error code is used.
#[derive(Deserialize)]
struct OAuthError {
    /// Stable OAuth error code.
    error: OAuthErrorCode,
}

/// Stable protocol codes, mapped without relying on localized error descriptions.
#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum OAuthErrorCode {
    /// Awaiting consent.
    AuthorizationPending,
    /// Polling too frequently.
    SlowDown,
    /// User denied access.
    AccessDenied,
    /// OAuth device grant expired.
    ExpiredToken,
    /// Revoked or expired refresh authorization.
    InvalidGrant,
    /// Other provider error codes.
    #[serde(other)]
    Unknown,
}

/// Interpret one polling result using the provider's stable protocol codes.
fn poll_response(response: &Response) -> Result<PollOutcome, SourceError> {
    if is_success(response.status) {
        return checked_token(decode_success(response)?).map(PollOutcome::Authorized);
    }
    let error: OAuthError = decode(response)?;
    match error.error {
        OAuthErrorCode::AuthorizationPending => Ok(PollOutcome::Pending),
        OAuthErrorCode::SlowDown => Ok(PollOutcome::SlowDown),
        OAuthErrorCode::AccessDenied => Ok(PollOutcome::Denied),
        OAuthErrorCode::ExpiredToken => Ok(PollOutcome::Expired),
        OAuthErrorCode::InvalidGrant | OAuthErrorCode::Unknown => {
            Err(SourceError::Http(response.status))
        }
    }
}

/// Decode refresh responses without mistaking transient failures for revoked grants.
fn refresh_response(response: &Response, credential: &str) -> Result<AccessToken, SourceError> {
    if response.status == 400
        && matches!(
            decode::<OAuthError>(response),
            Ok(OAuthError {
                error: OAuthErrorCode::InvalidGrant
            })
        )
    {
        return Err(SourceError::Revoked);
    }
    let mut refreshed = checked_token(decode_success(response)?)?;
    if refreshed.refresh_credential().is_none() {
        refreshed.refresh_token = Some(credential.to_owned());
    }
    Ok(refreshed)
}

/// Deserialize seconds as an explicitly typed duration.
fn seconds<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<Duration, D::Error> {
    u64::deserialize(deserializer).map(Duration::from_secs)
}

/// Decode a successful HTTP response, rejecting error status without exposing its body.
fn decode_success<T: serde::de::DeserializeOwned>(response: &Response) -> Result<T, SourceError> {
    check_status(response)?;
    decode(response)
}

/// The one mapping from provider status to adapter error; 401 asks the caller to refresh.
fn check_status(response: &Response) -> Result<(), SourceError> {
    if response.status == 401 {
        return Err(SourceError::Unauthorized);
    }
    if !is_success(response.status) {
        return Err(SourceError::Http(response.status));
    }
    Ok(())
}

/// Read and decode a bounded response; foreign diagnostics may contain private data.
fn decode<T: serde::de::DeserializeOwned>(response: &Response) -> Result<T, SourceError> {
    serde_json::from_slice(&response.body).map_err(|_| SourceError::InvalidResponse)
}

/// Reject unusable credentials at the adapter boundary.
fn checked_token(token: AccessToken) -> Result<AccessToken, SourceError> {
    if token.scope.as_ref().is_some_and(|scope| {
        !scope
            .split_ascii_whitespace()
            .any(|value| value == ACCOUNT_SCOPE)
    }) {
        return Err(SourceError::InsufficientScope);
    }
    if token.bearer.is_empty()
        || token.expires_in.is_zero()
        || !token.bearer.bytes().all(|byte| {
            byte.is_ascii_alphanumeric()
                || matches!(byte, b'-' | b'.' | b'_' | b'~' | b'+' | b'/' | b'=')
        })
    {
        Err(SourceError::InvalidResponse)
    } else {
        Ok(token)
    }
}

/// Only secure provider URLs reach the caller.
fn is_https(value: &str) -> bool {
    url::Url::parse(value).is_ok_and(|url| url.scheme() == "https" && url.host_str().is_some())
}

/// Wire representation of the paginated videos.list response.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct VideoPageResponse {
    /// Provider response items.
    items: Vec<VideoResponse>,
    /// Provider's opaque next-page token.
    next_page_token: Option<String>,
}

/// Wire representation of a video resource.
#[derive(Deserialize)]
struct VideoResponse {
    /// Stable identifier.
    id: String,
    /// Metadata requested with part=snippet.
    snippet: Snippet,
}

/// Wire representation of the metadata snippet.
#[derive(Deserialize)]
struct Snippet {
    /// Exact provider title.
    title: String,
    /// Available thumbnails keyed by size.
    #[serde(default)]
    thumbnails: Thumbnails,
}

/// Thumbnail sizes returned by the provider.
#[derive(Default, Deserialize)]
struct Thumbnails {
    /// High-resolution option.
    high: Option<Thumbnail>,
    /// Medium-resolution option.
    medium: Option<Thumbnail>,
    /// Default option.
    default: Option<Thumbnail>,
}

/// One remote thumbnail.
#[derive(Deserialize)]
struct Thumbnail {
    /// Provider asset address.
    url: String,
}

impl Video {
    /// Build the metadata and its external watch page from a validated identifier.
    // spec: docs/specs/youtube-source.spec.md#video-tile-labels
    fn new(id: VideoId, title: String, thumbnail_url: Option<String>) -> Self {
        Self {
            watch_url: format!("https://www.youtube.com/watch?v={}", id.as_str()),
            id,
            title,
            thumbnail_url,
            channel: None,
            published: None,
            views: None,
            duration: None,
            live: false,
            music: false,
            watched_percent: None,
        }
    }
}

impl TryFrom<VideoPageResponse> for VideoPage {
    type Error = SourceError;

    fn try_from(page: VideoPageResponse) -> Result<Self, Self::Error> {
        let videos = page
            .items
            .into_iter()
            .map(Video::try_from)
            .collect::<Result<_, _>>()?;
        Ok(Self {
            videos,
            next_page_token: page.next_page_token,
        })
    }
}

impl TryFrom<VideoResponse> for Video {
    type Error = SourceError;

    fn try_from(video: VideoResponse) -> Result<Self, Self::Error> {
        let id = VideoId::try_from(video.id.as_str()).map_err(|_| SourceError::InvalidResponse)?;
        let thumbnails = video.snippet.thumbnails;
        let thumbnail_url = [thumbnails.high, thumbnails.medium, thumbnails.default]
            .into_iter()
            .flatten()
            .map(|thumbnail| thumbnail.url)
            .find(|url| approved_thumbnail(url));
        Ok(Self::new(id, video.snippet.title, thumbnail_url))
    }
}

#[cfg(test)]
mod tests {
    //! Provider response fixtures exercise the same decoder transformations as network calls.
    use super::{
        AccessToken, DeviceCode, PollOutcome, Response, SourceError, VideoPage, VideoPageResponse,
        YouTubeClient, approved_thumbnail, jpeg_thumbnail, poll_response, refresh_response,
        thumbnail,
    };
    use std::time::Duration;

    /// Restore retains the old credential unless the provider rotates it.
    #[test]
    #[expect(
        clippy::panic_in_result_fn,
        reason = "test assertions report failed fixtures"
    )]
    fn refresh_retains_or_rotates_credential() -> Result<(), SourceError> {
        let success = Response {
            content_type: None,
            status: 200,
            body: br#"{"access_token":"new-token","expires_in":3600}"#.to_vec(),
        };
        assert_eq!(
            refresh_response(&success, "saved")?.refresh_credential(),
            Some("saved")
        );
        let rotated = Response {
            content_type: None,
            status: 200,
            body: br#"{"access_token":"new-token","refresh_token":"rotated","expires_in":3600}"#
                .to_vec(),
        };
        assert_eq!(
            refresh_response(&rotated, "saved")?.refresh_credential(),
            Some("rotated")
        );
        let readonly = Response {
            content_type: None,
            status: 200,
            body: br#"{"access_token":"token","expires_in":3600,"scope":"https://www.googleapis.com/auth/youtube.readonly"}"#.to_vec(),
        };
        assert_eq!(
            refresh_response(&readonly, "saved").err(),
            Some(SourceError::InsufficientScope)
        );
        let revoked = Response {
            content_type: None,
            status: 400,
            body: br#"{"error":"invalid_grant"}"#.to_vec(),
        };
        assert_eq!(
            refresh_response(&revoked, "saved").err(),
            Some(SourceError::Revoked)
        );
        let transient = Response {
            content_type: None,
            status: 503,
            body: Vec::new(),
        };
        assert_eq!(
            refresh_response(&transient, "saved").err(),
            Some(SourceError::Http(503))
        );
        Ok(())
    }

    /// Configuration validation needs no external service.
    #[test]
    fn rejects_missing_configuration() {
        assert_eq!(
            YouTubeClient::new(String::new(), "secret".into()).err(),
            Some(SourceError::MissingConfiguration)
        );
    }

    /// Verify the provider's code/lifetime is interpreted without exposing credentials.
    #[test]
    #[expect(
        clippy::panic_in_result_fn,
        reason = "test assertions report failed fixtures"
    )]
    fn redacts_credentials() -> Result<(), serde_json::Error> {
        let device: DeviceCode = serde_json::from_str(
            r#"{"device_code":"device-private","user_code":"USERCODE","verification_url":"https://www.google.com/device","interval":5,"expires_in":1800}"#,
        )?;
        assert_eq!(device.interval, Duration::from_secs(5));
        assert_eq!(device.user_code, "USERCODE");
        assert!(!format!("{device:?}").contains("device-private"));
        let token: AccessToken = serde_json::from_str(
            r#"{"access_token":"token-private","refresh_token":"refresh-private","expires_in":3600}"#,
        )?;
        assert!(!format!("{token:?}").contains("private"));
        Ok(())
    }

    /// Preserve order, title, pagination and optional thumbnail without inventing a feed.
    #[test]
    #[expect(
        clippy::panic_in_result_fn,
        reason = "test assertions report failed fixtures"
    )]
    fn maps_liked_video_metadata() -> Result<(), Box<dyn std::error::Error>> {
        let response: VideoPageResponse = serde_json::from_str(
            r#"{"items":[{"id":"first_id","snippet":{"title":"First <video>","thumbnails":{"high":{"url":"https://i.ytimg.com/vi/first_id/hqdefault.jpg"}}}},{"id":"second-id","snippet":{"title":"Second"}}],"nextPageToken":"next"}"#,
        )?;
        let page = VideoPage::try_from(response)?;
        let videos = page
            .videos
            .iter()
            .map(|video| {
                (
                    video.watch_url.as_str(),
                    video.title.as_str(),
                    video.thumbnail_url.as_deref(),
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(
            videos,
            vec![
                (
                    "https://www.youtube.com/watch?v=first_id",
                    "First <video>",
                    Some("https://i.ytimg.com/vi/first_id/hqdefault.jpg")
                ),
                ("https://www.youtube.com/watch?v=second-id", "Second", None)
            ]
        );
        assert_eq!(page.next_page_token.as_deref(), Some("next"));
        Ok(())
    }

    /// Refuse unapproved origins and paths before initiating any request.
    #[test]
    fn restricts_thumbnail_origins() {
        assert!(approved_thumbnail(
            "https://i.ytimg.com/vi/example/hqdefault.jpg"
        ));
        for value in [
            "http://i.ytimg.com/vi/x/hqdefault.jpg",
            "https://i.ytimg.com.attacker.invalid/vi/x/hqdefault.jpg",
            "https://i.ytimg.com@attacker.invalid/vi/x/hqdefault.jpg",
            "https://i.ytimg.com:444/vi/x/hqdefault.jpg",
            "https://i.ytimg.com/other/x.jpg",
            "https://user@i.ytimg.com/vi/x.jpg",
        ] {
            assert!(!approved_thumbnail(value));
            assert!(thumbnail(value).is_none());
        }
    }

    /// Polling protocol statuses are distinct from unexpected errors.
    #[test]
    fn maps_poll_outcomes() {
        let response = |status, body: &str| Response {
            status,
            content_type: Some("application/json".into()),
            body: body.as_bytes().to_vec(),
        };
        assert!(matches!(
            poll_response(&response(428, r#"{"error":"authorization_pending"}"#)),
            Ok(PollOutcome::Pending)
        ));
        assert!(matches!(
            poll_response(&response(403, r#"{"error":"slow_down"}"#)),
            Ok(PollOutcome::SlowDown)
        ));
        assert!(matches!(
            poll_response(&response(403, r#"{"error":"access_denied"}"#)),
            Ok(PollOutcome::Denied)
        ));
        assert!(matches!(
            poll_response(&response(400, r#"{"error":"expired_token"}"#)),
            Ok(PollOutcome::Expired)
        ));
        assert!(matches!(
            poll_response(&response(400, r#"{"error":"invalid_client"}"#)),
            Err(SourceError::Http(400))
        ));
        assert!(matches!(
            poll_response(&response(
                200,
                r#"{"access_token":"token-private","expires_in":3600}"#
            )),
            Ok(PollOutcome::Authorized(_))
        ));
        assert!(matches!(
            poll_response(&response(
                200,
                r#"{"access_token":"invalid\r\nheader","expires_in":3600}"#
            )),
            Err(SourceError::InvalidResponse)
        ));
    }

    /// Artwork must be a successful JPEG response with a matching header and signature.
    #[test]
    fn checks_jpeg_response() {
        let response = |status, mime: &str, body: &[u8]| Response {
            status,
            content_type: Some(mime.into()),
            body: body.to_vec(),
        };
        let jpeg = &[0xff, 0xd8, 0xff, 0xd9];
        assert_eq!(
            jpeg_thumbnail(response(200, "image/jpeg", jpeg)),
            Some(jpeg.to_vec())
        );
        assert!(jpeg_thumbnail(response(302, "image/jpeg", jpeg)).is_none());
        assert!(jpeg_thumbnail(response(200, "text/html", jpeg)).is_none());
        assert!(jpeg_thumbnail(response(200, "image/jpeg", b"not a JPEG")).is_none());
    }

    /// A malformed identity cannot alter the watch URL's query.
    #[test]
    #[expect(
        clippy::panic_in_result_fn,
        reason = "test assertions report failed fixtures"
    )]
    fn rejects_invalid_id() -> Result<(), serde_json::Error> {
        let response: VideoPageResponse =
            serde_json::from_str(r#"{"items":[{"id":"x&v=y","snippet":{"title":"Invalid"}}]}"#)?;
        assert_eq!(
            VideoPage::try_from(response),
            Err(SourceError::InvalidResponse)
        );
        Ok(())
    }
}
