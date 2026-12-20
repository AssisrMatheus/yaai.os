//! Runtime retrieval and in-memory caching of `YouTube` TV OAuth client credentials.
//!
//! Follows `SmartTube`'s `MediaServiceCore` (`AppApi`, `AppInfo`, `AppServiceCore`,
//! `ClientData` at `04c8dff`): fetch the TV web app shell, extract the `base-js` / `m=base`
//! script path (with legacy `m=main` fallback), and parse the first Google OAuth client pair.
//! Never logs credentials or exposes them in diagnostics.
//!
//! spec: docs/specs/youtube-source.spec.md#device-authorization

use std::{
    fmt,
    time::{Duration, Instant},
};

use super::{
    REQUEST_TIMEOUT, Request, SourceError, YouTubeClient, check_status, perform, tv::TV_USER_AGENT,
};

/// `YouTube` TV web application shell queried for the `base-js` script path.
const TV_APP_URL: &str = "https://www.youtube.com/tv";
/// Approved origin for relative TV script URLs.
const SCRIPTS_ORIGIN: &str = "https://www.youtube.com";
/// Maximum accepted byte length for the `/tv` HTML shell.
const TV_PAGE_LIMIT: usize = 2 * 1024 * 1024;
/// Maximum accepted byte length for the TV client script bundle (`m=base` / `m=main`).
const TV_SCRIPT_LIMIT: usize = 4 * 1024 * 1024;
/// Maximum accepted byte length for an extracted OAuth credential field.
const MAX_CREDENTIAL_BYTES: usize = 4096;
/// Required host suffix for Google OAuth client identifiers.
const GOOGLE_CLIENT_SUFFIX: &str = ".apps.googleusercontent.com";
/// Lifetime of cached `YouTube` TV OAuth credentials, matching `SmartTube`'s ten-hour window.
pub const TV_CLIENT_CACHE_TTL: Duration = Duration::from_hours(10);

/// Persisted snapshot of `YouTube` TV's OAuth credentials and the script URL they came from,
/// matching `SmartTube`'s `ClientDataCached`.
// spec: docs/specs/youtube-source.spec.md#device-authorization
#[derive(Clone, PartialEq, Eq)]
pub struct CachedTvRegistration {
    /// OAuth client identifier.
    client_id: String,
    /// OAuth client secret (never exposed in `Debug`).
    client_secret: String,
    /// Validated `https://www.youtube.com/s/...` script URL that supplied these credentials.
    script_url: String,
}

impl fmt::Debug for CachedTvRegistration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CachedTvRegistration")
            .finish_non_exhaustive()
    }
}

impl CachedTvRegistration {
    /// Validate and construct a cached `YouTube` TV OAuth registration.
    ///
    /// # Errors
    /// Returns [`SourceError::InvalidResponse`] if any field is blank or the script URL is unapproved.
    pub fn new(
        client_id: String,
        client_secret: String,
        script_url: &str,
    ) -> Result<Self, SourceError> {
        if !valid_client_id(&client_id) || !valid_client_secret(&client_secret) {
            return Err(SourceError::InvalidResponse);
        }
        let script_url = resolve_script_url(script_url).ok_or(SourceError::InvalidResponse)?;
        Ok(Self {
            client_id,
            client_secret,
            script_url,
        })
    }

    /// The OAuth client identifier.
    #[must_use]
    pub fn client_id(&self) -> &str {
        &self.client_id
    }

    /// The OAuth client secret, for persistence in the owner-only local SQLite store.
    #[must_use]
    pub fn client_secret(&self) -> &str {
        &self.client_secret
    }

    /// The validated TV `base-js` script URL that produced these credentials.
    #[must_use]
    pub fn script_url(&self) -> &str {
        &self.script_url
    }

    /// Build a [`YouTubeClient`] from this registration.
    ///
    /// # Errors
    /// Returns [`SourceError::MissingConfiguration`] if either credential is blank.
    pub fn to_client(&self) -> Result<YouTubeClient, SourceError> {
        YouTubeClient::new(self.client_id.clone(), self.client_secret.clone())
    }
}

/// Single-entry in-memory cache for runtime-discovered `YouTube` TV OAuth credentials.
///
/// Owner: the process or worker holding this cache.
/// Lifetime: [`TV_CLIENT_CACHE_TTL`] (10 hours).
/// Invalidation: expiry or [`Self::refresh_after_rejection`] when Google rejects client credentials.
/// Budget: at most one cached [`YouTubeClient`] and one process-scoped rejected marker.
/// Callers may persist discovered registrations in the owner-only local SQLite store; this
/// cache never exposes secrets in diagnostics.
// spec: docs/specs/youtube-source.spec.md#device-authorization
#[derive(Default)]
pub struct TvOAuthCache {
    /// Last successfully retrieved client and the monotonic instant it was fetched.
    entry: Option<(YouTubeClient, Instant)>,
    /// Client pair explicitly rejected by Google during this process lifetime, skipped on retry.
    rejected: Option<YouTubeClient>,
}

impl fmt::Debug for TvOAuthCache {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TvOAuthCache").finish_non_exhaustive()
    }
}

impl TvOAuthCache {
    /// Create an empty cache with no stored credentials.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            entry: None,
            rejected: None,
        }
    }

    /// Return whether an OAuth exchange error indicates rejected client credentials
    /// rather than a revoked user grant or transient outage.
    #[must_use]
    pub const fn is_client_rejection(error: SourceError) -> bool {
        matches!(
            error,
            SourceError::Unauthorized | SourceError::Http(400 | 401)
        )
    }

    /// Return whether a discovery error represents a temporary network or provider outage
    /// rather than permanently unavailable `YouTube` TV OAuth credentials.
    #[must_use]
    pub const fn is_transient_outage(error: SourceError) -> bool {
        matches!(
            error,
            SourceError::Transport | SourceError::Http(408 | 429 | 500..=599)
        )
    }

    /// Record a `YouTube` TV credential pair as rejected for this process and drop it if cached.
    pub fn mark_rejected(&mut self, client: &YouTubeClient) {
        if self
            .entry
            .as_ref()
            .is_some_and(|(cached, _)| cached.same_credentials(client))
        {
            self.entry = None;
        }
        self.rejected = Some(client.clone());
    }

    /// Return whether `client` matches a TV pair already rejected by Google in this process.
    #[must_use]
    pub fn is_rejected(&self, client: &YouTubeClient) -> bool {
        self.rejected
            .as_ref()
            .is_some_and(|rejected| rejected.same_credentials(client))
    }

    /// Return whether a TV pair was rejected in this process without a newer replacement yet.
    #[must_use]
    pub const fn has_rejected(&self) -> bool {
        self.rejected.is_some()
    }

    /// Return cached credentials when fresh, otherwise retrieve them from `YouTube` TV.
    ///
    /// Keeps the last healthy credentials if a refresh fails after expiry, never caches
    /// a cold-start failure, and refuses to serve a pair already marked rejected.
    ///
    /// # Errors
    /// Returns the discovery error when no healthy credentials are cached, or
    /// [`SourceError::Unauthorized`] if discovery yields a previously rejected pair.
    pub fn get(&mut self, now: Instant) -> Result<YouTubeClient, SourceError> {
        self.get_with(now, discover_tv)
    }

    /// Testable core of [`Self::get`] using a caller-supplied fetcher.
    ///
    /// # Errors
    /// Returns the fetcher error when no healthy credentials are cached, or
    /// [`SourceError::Unauthorized`] if discovery yields a previously rejected pair.
    pub fn get_with<F>(&mut self, now: Instant, fetch: F) -> Result<YouTubeClient, SourceError>
    where
        F: FnOnce() -> Result<YouTubeClient, SourceError>,
    {
        if let Some((client, fetched_at)) = &self.entry
            && !self.is_rejected(client)
            && now.saturating_duration_since(*fetched_at) < TV_CLIENT_CACHE_TTL
        {
            return Ok(client.clone());
        }
        match fetch() {
            Ok(fresh) => {
                if self.is_rejected(&fresh) {
                    return Err(SourceError::Unauthorized);
                }
                self.entry = Some((fresh.clone(), now));
                self.rejected = None;
                Ok(fresh)
            }
            Err(error) => {
                if let Some((stale, _)) = &self.entry
                    && !self.is_rejected(stale)
                {
                    Ok(stale.clone())
                } else {
                    Err(error)
                }
            }
        }
    }

    /// Clear any cached in-memory credentials without fetching immediately.
    pub fn clear(&mut self) {
        self.entry = None;
    }

    /// Seed the in-memory cache with credentials loaded from local storage unless rejected.
    pub fn seed(&mut self, client: YouTubeClient, fetched_at: Instant) {
        if !self.is_rejected(&client) {
            self.entry = Some((client, fetched_at));
        }
    }

    /// Clear rejected credentials and retrieve a fresh pair from `YouTube` TV.
    ///
    /// # Errors
    /// Returns the discovery error when fresh credentials cannot be fetched, or
    /// [`SourceError::Unauthorized`] if `YouTube` TV still serves the identical rejected pair.
    pub fn refresh_after_rejection(
        &mut self,
        now: Instant,
        rejected: &YouTubeClient,
    ) -> Result<YouTubeClient, SourceError> {
        self.refresh_after_rejection_with(now, rejected, discover_tv)
    }

    /// Testable core of [`Self::refresh_after_rejection`] using a caller-supplied fetcher.
    ///
    /// # Errors
    /// Returns the fetcher error when fresh credentials cannot be fetched, or
    /// [`SourceError::Unauthorized`] if the fetcher returns the identical rejected pair.
    pub fn refresh_after_rejection_with<F>(
        &mut self,
        now: Instant,
        rejected: &YouTubeClient,
        fetch: F,
    ) -> Result<YouTubeClient, SourceError>
    where
        F: FnOnce() -> Result<YouTubeClient, SourceError>,
    {
        self.mark_rejected(rejected);
        self.entry = None;
        let fresh = fetch()?;
        if fresh.same_credentials(rejected) {
            return Err(SourceError::Unauthorized);
        }
        self.entry = Some((fresh.clone(), now));
        self.rejected = None;
        Ok(fresh)
    }
}

/// Retrieve `YouTube` TV's OAuth credentials without caching, mirroring `SmartTube`.
///
/// # Errors
/// Returns transport, HTTP or response errors if the TV shell or script cannot be read
/// or does not contain a valid Google OAuth client pair.
// spec: docs/specs/youtube-source.spec.md#device-authorization
pub(crate) fn discover_tv() -> Result<YouTubeClient, SourceError> {
    discover_tv_cached(None)?.to_client()
}

/// Retrieve `YouTube` TV's OAuth credentials, reusing a previously persisted pair when `/tv`
/// still points to the exact same `base-js` script URL (mirroring `SmartTube`'s `AppServiceCoreCached`).
///
/// # Errors
/// Returns transport, HTTP or response errors if the TV shell or script cannot be read
/// or does not contain a valid Google OAuth client pair.
// spec: docs/specs/youtube-source.spec.md#device-authorization
pub(crate) fn discover_tv_cached(
    cached: Option<&CachedTvRegistration>,
) -> Result<CachedTvRegistration, SourceError> {
    let page = fetch_text(TV_APP_URL, TV_PAGE_LIMIT)?;
    let script_url = parse_script_url(&page).ok_or(SourceError::InvalidResponse)?;
    if let Some(previous) = cached
        && previous.script_url == script_url
    {
        return Ok(previous.clone());
    }
    let (client_id, client_secret) = match fetch_credentials(&script_url) {
        Ok(pair) => pair,
        Err(error @ (SourceError::InvalidResponse | SourceError::Http(404))) => {
            if let Some(legacy_url) = legacy_script_url(&script_url) {
                fetch_credentials(&legacy_url)?
            } else {
                return Err(error);
            }
        }
        Err(error) => return Err(error),
    };
    CachedTvRegistration::new(client_id, client_secret, &script_url)
}

/// Fetch one validated script URL and extract its first Google OAuth pair.
fn fetch_credentials(script_url: &str) -> Result<(String, String), SourceError> {
    let script = fetch_text(script_url, TV_SCRIPT_LIMIT)?;
    extract_client_credentials(&script).ok_or(SourceError::InvalidResponse)
}

/// Fetch a bounded credential-free HTTPS document with the pinned TV user agent.
fn fetch_text(endpoint: &str, limit: usize) -> Result<String, SourceError> {
    let response = perform(&Request {
        endpoint,
        body: None,
        bearer: None,
        page: None,
        user_agent: Some(TV_USER_AGENT),
        timeout: REQUEST_TIMEOUT,
        limit,
    })?;
    check_status(&response)?;
    String::from_utf8(response.body).map_err(|_| SourceError::InvalidResponse)
}

/// Extract and validate the `base-js` / `m=base` script URL from `/tv` HTML.
///
/// Mirrors `MediaServiceCore`'s `AppInfo` patterns in priority order:
/// 1. `id="base-js" src="..."`
/// 2. `.src = '...m=base'` (Cobalt path)
/// 3. `.src = '...'; X.id = 'base-js'` (new Cobalt path)
// spec: docs/specs/youtube-source.spec.md#accepted-couplings
fn parse_script_url(html: &str) -> Option<String> {
    let mut rest = html;
    while let Some((_, after)) = rest.split_once("id=\"base-js\" src=\"") {
        let Some((candidate, tail)) = after.split_once('"') else {
            break;
        };
        if let Some(url) = resolve_script_url(candidate) {
            return Some(url);
        }
        rest = tail;
    }

    rest = html;
    while let Some((_, after)) = rest.split_once(".src = '") {
        let Some((candidate, tail)) = after.split_once('\'') else {
            break;
        };
        let unescaped = unescape_script_url(candidate);
        if unescaped.ends_with("m=base")
            && let Some(url) = resolve_unescaped_script_url(&unescaped)
        {
            return Some(url);
        }
        rest = tail;
    }

    rest = html;
    while let Some((_, after)) = rest.split_once(".src = '") {
        let Some((candidate, tail)) = after.split_once('\'') else {
            break;
        };
        if let Some(after_semi) = tail.strip_prefix("; ") {
            let mut chars = after_semi.chars();
            if chars.next().is_some()
                && chars.as_str().starts_with(".id = 'base-js'")
                && let Some(url) = resolve_script_url(candidate)
            {
                return Some(url);
            }
        }
        rest = tail;
    }

    None
}

/// Derive the legacy Cobalt script path (`m=main`) from a `m=base` URL.
// spec: docs/specs/youtube-source.spec.md#accepted-couplings
fn legacy_script_url(script_url: &str) -> Option<String> {
    let candidate = script_url
        .replace("/dg=0/", "/exm=base/ed=1/")
        .replace("/m=base", "/m=main");
    if candidate == script_url {
        return None;
    }
    resolve_unescaped_script_url(&candidate)
}

/// Unescape JS string escapes used in `/tv` script tags (`ServiceHelper.tidyUrl`).
fn unescape_script_url(raw: &str) -> String {
    raw.replace("\\/", "/")
        .replace("\\x3d", "=")
        .replace("\\u003d", "=")
}

/// Unescape and validate a script reference against `https://www.youtube.com/s/...`.
fn resolve_script_url(raw: &str) -> Option<String> {
    resolve_unescaped_script_url(&unescape_script_url(raw))
}

/// Validate an already-unescaped script reference without permitting redirects or traversal.
fn resolve_unescaped_script_url(raw: &str) -> Option<String> {
    if raw.is_empty()
        || raw.len() > MAX_CREDENTIAL_BYTES
        || raw.bytes().any(|byte| !matches!(byte, b'!'..=b'~'))
        || raw.contains("..")
        || raw.contains('\\')
    {
        return None;
    }
    let absolute = if raw.starts_with('/') {
        if raw.starts_with("//") {
            return None;
        }
        format!("{SCRIPTS_ORIGIN}{raw}")
    } else {
        raw.to_owned()
    };
    let parsed = url::Url::parse(&absolute).ok()?;
    if parsed.scheme() != "https"
        || parsed.host_str() != Some("www.youtube.com")
        || parsed.port().is_some()
        || !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.fragment().is_some()
        || !parsed.path().starts_with("/s/")
    {
        return None;
    }
    let has_dot_segment = parsed
        .path_segments()
        .is_none_or(|mut segments| segments.any(|segment| segment == "." || segment == ".."));
    if has_dot_segment {
        return None;
    }
    Some(parsed.into())
}

/// Extract the first Google OAuth `clientId` and client secret pair from TV `base-js`.
///
/// Matches `SmartTube`'s `ClientData`: the script can contain multiple client definitions,
/// and only the first matching pair corresponds to the TV OAuth client.
// spec: docs/specs/youtube-source.spec.md#accepted-couplings
fn extract_client_credentials(script: &str) -> Option<(String, String)> {
    let mut rest = script;
    while let Some((_, after_key)) = rest.split_once("clientId:\"") {
        let (client_id, after_id) = after_key.split_once('"')?;
        rest = after_id;
        let Some(after_comma) = after_id.strip_prefix(',') else {
            continue;
        };
        let after_newline = after_comma
            .strip_prefix("\r\n")
            .or_else(|| after_comma.strip_prefix('\n'))
            .unwrap_or(after_comma);
        let Some((property, after_colon)) = after_newline.split_once(":\"") else {
            continue;
        };
        if property.is_empty()
            || !property
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'$'))
        {
            continue;
        }
        let (client_secret, _) = after_colon.split_once('"')?;
        if valid_client_id(client_id) && valid_client_secret(client_secret) {
            return Some((client_id.to_owned(), client_secret.to_owned()));
        }
    }
    None
}

/// Accept only bounded Google OAuth client identifiers.
fn valid_client_id(value: &str) -> bool {
    if value.len() > MAX_CREDENTIAL_BYTES {
        return false;
    }
    let Some(prefix) = value.strip_suffix(GOOGLE_CLIENT_SUFFIX) else {
        return false;
    };
    !prefix.is_empty()
        && prefix
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

/// Accept only bounded ASCII token-like client secrets.
fn valid_client_secret(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_CREDENTIAL_BYTES
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

#[cfg(test)]
mod tests {
    //! Offline fixture tests for TV OAuth script extraction, validation and caching.
    use super::{
        TV_CLIENT_CACHE_TTL, TvOAuthCache, extract_client_credentials, legacy_script_url,
        parse_script_url, resolve_script_url,
    };
    use crate::{SourceError, YouTubeClient};
    use std::time::{Duration, Instant};

    /// Parse all three `SmartTube` `AppInfo` script patterns and unescape paths.
    /// spec: docs/specs/youtube-source.spec.md#device-authorization
    #[test]
    fn parses_tv_script_url_patterns_and_unescapes() {
        let modern = r#"<html><script id="base-js" src="\/s\/_\/kabuki\/_\/js\/k\x3dkabuki.base\/m\x3dbase"></script></html>"#;
        assert_eq!(
            parse_script_url(modern).as_deref(),
            Some("https://www.youtube.com/s/_/kabuki/_/js/k=kabuki.base/m=base")
        );

        let cobalt = r"<script>a.src = '/s/_/kabuki/_/js/k=kabuki.base_cr.en_US.abc.O/am=x/d=1/dg=0/m=base';</script>";
        assert_eq!(
            parse_script_url(cobalt).as_deref(),
            Some(
                "https://www.youtube.com/s/_/kabuki/_/js/k=kabuki.base_cr.en_US.abc.O/am=x/d=1/dg=0/m=base"
            )
        );

        let new_cobalt = r"<script>s.src = '/s/_/kabuki/_/js/k=kabuki.base.en_US.xyz.O/rs=abc'; s.id = 'base-js';</script>";
        assert_eq!(
            parse_script_url(new_cobalt).as_deref(),
            Some("https://www.youtube.com/s/_/kabuki/_/js/k=kabuki.base.en_US.xyz.O/rs=abc")
        );

        let fallback_after_unclosed = r#"<script>var x='id="base-js" src=unclosed'; a.src = '/s/_/kabuki/_/js/k=ok/m=base';</script>"#;
        assert_eq!(
            parse_script_url(fallback_after_unclosed).as_deref(),
            Some("https://www.youtube.com/s/_/kabuki/_/js/k=ok/m=base")
        );
    }

    /// Reject unapproved origins, schemes, ports, credentials and traversal paths.
    /// spec: docs/specs/youtube-source.spec.md#device-authorization
    #[test]
    fn rejects_unapproved_script_urls() {
        for bad in [
            "",
            "http://www.youtube.com/s/base.js",
            "https://attacker.invalid/s/base.js",
            "https://www.youtube.com.attacker.invalid/s/base.js",
            "https://www.youtube.com:8443/s/base.js",
            "https://user@www.youtube.com/s/base.js",
            "//attacker.invalid/s/base.js",
            "/watch?v=abc",
            "/s/../api/secret",
            "/s/base.js#frag",
            "/s/base.js with space",
        ] {
            assert_eq!(resolve_script_url(bad), None, "unexpectedly accepted {bad}");
        }
    }

    /// Derive the legacy Cobalt `m=main` fallback path when `m=base` lacks credentials.
    /// spec: docs/specs/youtube-source.spec.md#accepted-couplings
    #[test]
    fn derives_legacy_script_fallback_url() {
        let modern = "https://www.youtube.com/s/_/kabuki/_/js/k=x/dg=0/rs=y/m=base";
        assert_eq!(
            legacy_script_url(modern).as_deref(),
            Some("https://www.youtube.com/s/_/kabuki/_/js/k=x/exm=base/ed=1/rs=y/m=main")
        );
        assert_eq!(
            legacy_script_url("https://www.youtube.com/s/_/kabuki/_/js/k=x/rs=y"),
            None
        );
    }

    /// Extract the first matching TV client pair and ignore later secondary pairs.
    /// spec: docs/specs/youtube-source.spec.md#device-authorization
    #[test]
    fn extracts_first_valid_client_pair() {
        let script = concat!(
            r#"var ignored={clientId:"not-google.example",secret:"nope"};"#,
            r#"_.MA={clientId:"111111-first_tv.apps.googleusercontent.com","#,
            "\n",
            r#"$secret:"FirstSecret_123"};"#,
            r#"js={clientId:"222222-second.apps.googleusercontent.com",Ab:"SecondSecret_456"};"#
        );
        assert_eq!(
            extract_client_credentials(script),
            Some((
                "111111-first_tv.apps.googleusercontent.com".to_owned(),
                "FirstSecret_123".to_owned()
            ))
        );

        let hyphen_secret =
            r#"x={clientId:"123-abc.apps.googleusercontent.com",p:"GOCSPX-abc_123-xyz"}"#;
        assert_eq!(
            extract_client_credentials(hyphen_secret),
            Some((
                "123-abc.apps.googleusercontent.com".to_owned(),
                "GOCSPX-abc_123-xyz".to_owned()
            ))
        );

        assert_eq!(
            extract_client_credentials(
                r#"x={clientId:"123.apps.googleusercontent.com",other:1,p:"ok"}"#
            ),
            None
        );
        assert_eq!(
            extract_client_credentials(r#"x={clientId:"123.apps.googleusercontent.com",p:""}"#),
            None
        );
    }

    /// Cache holds valid credentials for ten hours, keeps stale values on refresh outage,
    /// never caches cold failures, and clears on explicit rejection.
    /// spec: docs/specs/youtube-source.spec.md#device-authorization
    #[test]
    fn caches_credentials_with_ttl_stale_fallback_and_invalidation() {
        #[expect(
            clippy::disallowed_methods,
            reason = "test creates a deterministic monotonic baseline"
        )]
        let start = Instant::now();
        let mut cache = TvOAuthCache::new();

        // Cold failure is never cached.
        assert_eq!(
            cache.get_with(start, || Err(SourceError::Transport)).err(),
            Some(SourceError::Transport)
        );
        let mut calls = 0_u32;
        let first = cache
            .get_with(start, || {
                calls = calls.saturating_add(1);
                YouTubeClient::new("first.apps.googleusercontent.com".into(), "sec1".into())
            })
            .unwrap();
        assert_eq!(first.client_id(), "first.apps.googleusercontent.com");
        assert_eq!(calls, 1);

        // Fresh hit makes no source call and redacts secrets in Debug.
        let before_expiry = start
            .checked_add(TV_CLIENT_CACHE_TTL.saturating_sub(Duration::from_secs(1)))
            .unwrap();
        let hit = cache
            .get_with(before_expiry, || {
                calls = calls.saturating_add(1);
                Err(SourceError::InvalidResponse)
            })
            .unwrap();
        assert_eq!(hit.client_id(), "first.apps.googleusercontent.com");
        assert_eq!(calls, 1);
        assert!(!format!("{cache:?}").contains("sec1"));

        // Failed refresh after expiry keeps the last healthy credentials.
        let after_expiry = start.checked_add(TV_CLIENT_CACHE_TTL).unwrap();
        let kept = cache
            .get_with(after_expiry, || {
                calls = calls.saturating_add(1);
                Err(SourceError::Transport)
            })
            .unwrap();
        assert_eq!(kept.client_id(), "first.apps.googleusercontent.com");
        assert_eq!(calls, 2);

        // Successful refresh replaces the cached entry.
        let refreshed = cache
            .get_with(after_expiry, || {
                calls = calls.saturating_add(1);
                YouTubeClient::new("second.apps.googleusercontent.com".into(), "sec2".into())
            })
            .unwrap();
        assert_eq!(refreshed.client_id(), "second.apps.googleusercontent.com");
        assert_eq!(calls, 3);
    }

    /// Re-discovering an identical rejected pair fails immediately, while a rotated secret
    /// clears the rejection; transient outages stay distinct from permanent unavailability.
    /// spec: docs/specs/youtube-source.spec.md#device-authorization
    #[test]
    fn rejects_identical_rediscovered_pair_and_classifies_outages() {
        #[expect(
            clippy::disallowed_methods,
            reason = "test creates a deterministic monotonic baseline"
        )]
        let now = Instant::now();
        let mut cache = TvOAuthCache::new();
        let rejected =
            YouTubeClient::new("second.apps.googleusercontent.com".into(), "sec2".into()).unwrap();
        cache.seed(rejected.clone(), now);

        assert!(TvOAuthCache::is_client_rejection(SourceError::Unauthorized));
        assert!(TvOAuthCache::is_client_rejection(SourceError::Http(401)));
        assert!(TvOAuthCache::is_client_rejection(SourceError::Http(400)));
        assert!(!TvOAuthCache::is_client_rejection(SourceError::Revoked));
        assert!(!TvOAuthCache::is_client_rejection(SourceError::Transport));

        for outage in [
            SourceError::Transport,
            SourceError::Http(408),
            SourceError::Http(429),
            SourceError::Http(500),
            SourceError::Http(503),
        ] {
            assert!(TvOAuthCache::is_transient_outage(outage));
        }
        for unavailable in [
            SourceError::InvalidResponse,
            SourceError::Http(400),
            SourceError::Http(401),
            SourceError::Http(403),
            SourceError::Http(404),
        ] {
            assert!(!TvOAuthCache::is_transient_outage(unavailable));
        }

        // Re-discovering the identical rejected pair fails immediately and stays rejected.
        assert_eq!(
            cache
                .refresh_after_rejection_with(now, &rejected, || {
                    YouTubeClient::new("second.apps.googleusercontent.com".into(), "sec2".into())
                })
                .err(),
            Some(SourceError::Unauthorized)
        );
        assert!(cache.is_rejected(&rejected));
        assert!(cache.has_rejected());
        assert_eq!(
            cache
                .get_with(now, || {
                    YouTubeClient::new("second.apps.googleusercontent.com".into(), "sec2".into())
                })
                .err(),
            Some(SourceError::Unauthorized)
        );

        // A genuinely rotated secret replaces the rejected pair.
        let rotated = cache
            .refresh_after_rejection_with(now, &rejected, || {
                YouTubeClient::new(
                    "second.apps.googleusercontent.com".into(),
                    "sec2-new".into(),
                )
            })
            .unwrap();
        assert_eq!(rotated.client_id(), "second.apps.googleusercontent.com");
        assert!(!cache.is_rejected(&rotated));
        assert!(!cache.has_rejected());

        // A failed refresh after rejection does not resurrect rejected credentials,
        // and a subsequent reopen retry after a transient outage still succeeds once
        // YouTube serves a replacement pair.
        assert_eq!(
            cache
                .refresh_after_rejection_with(now, &rotated, || Err(SourceError::Http(503)))
                .err(),
            Some(SourceError::Http(503))
        );
        assert!(cache.has_rejected());
        assert_eq!(
            cache.get_with(now, || Err(SourceError::Transport)).err(),
            Some(SourceError::Transport)
        );
        let recovered = cache
            .get_with(now, || {
                YouTubeClient::new("third.apps.googleusercontent.com".into(), "sec3".into())
            })
            .unwrap();
        assert_eq!(recovered.client_id(), "third.apps.googleusercontent.com");
        assert!(!cache.has_rejected());
    }

    /// Live smoke test proving runtime TV credential discovery and device-code exchange.
    /// spec: docs/specs/youtube-source.spec.md#device-authorization
    #[test]
    #[ignore = "contacts live YouTube TV and Google OAuth endpoints"]
    fn live_discovers_tv_credentials_and_starts_device_sign_in() {
        let client = YouTubeClient::discover_tv().expect("discover YouTube TV OAuth client");
        assert!(client.client_id().ends_with(".apps.googleusercontent.com"));
        let code = client
            .start_sign_in()
            .expect("start device sign-in with discovered TV client");
        assert_ne!(code.user_code, "");
        assert!(code.verification_url.starts_with("https://"));
        let poll = client
            .poll_sign_in(&code)
            .expect("poll device sign-in validates discovered TV client secret");
        assert!(matches!(poll, crate::PollOutcome::Pending));
    }
}
