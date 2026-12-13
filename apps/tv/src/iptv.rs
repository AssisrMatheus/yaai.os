//! Blocking provider adapter for the TV worker pool. No provider URLs cross the logging boundary.
//! spec: docs/specs/live-tv.spec.md#sources

use std::collections::HashMap;
use std::fmt::{self, Debug};
use std::io::{BufRead, BufReader, Read};
use std::sync::OnceLock;
use std::time::Duration;

use flate2::read::MultiGzDecoder;
use reqwest::{StatusCode, Url, blocking::Client};
use serde::{Deserialize, Serialize};

mod lineup;
#[cfg(test)]
mod tests;
mod titles;
mod xmltv;
mod xtream;

/// Private profile settings. An empty username selects a playlist URL.
// spec: docs/specs/live-tv.spec.md#sources
#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Source {
    /// Playlist or server address.
    pub url: String,
    /// Xtream account.
    pub username: String,
    /// Xtream secret.
    pub password: String,
    /// Optional schedule override.
    pub epg: String,
}

impl Debug for Source {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Source").finish_non_exhaustive()
    }
}

/// A station or an on-demand title with ranked alternatives.
#[derive(Clone, Default)]
pub struct Channel {
    /// Stable preference key, independent of quality or list order.
    pub id: String,
    /// Station or title, preserving the provider's spelling.
    pub name: String,
    /// Provider category.
    pub group: String,
    /// Provider region code or label, empty when unknown.
    pub region: String,
    /// Explicit language metadata, independent of location.
    pub language: String,
    /// Most specific provider heading available for filtering.
    pub category: String,
    /// HTTP artwork address.
    pub logo: String,
    /// Highest advertised resolution first.
    pub variants: Vec<Variant>,
    /// XMLTV identifiers associated with this station.
    pub guide_ids: Vec<String>,
    /// Optional playlist-level guide, held once on the first station.
    pub guide_url: Option<String>,
}

impl Debug for Channel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Channel")
            .field("variants", &self.variants.len())
            .finish_non_exhaustive()
    }
}

/// An individual stream within a station.
#[derive(Clone, Default)]
pub struct Variant {
    /// Provider label including quality.
    pub name: String,
    /// Private resource URL for the native player only.
    pub url: String,
}

impl Debug for Variant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Variant").finish_non_exhaustive()
    }
}

/// A half-open programme interval in UTC.
#[derive(Clone, Default, Debug)]
pub struct Programme {
    /// Guide title.
    pub title: String,
    /// Guide synopsis.
    pub description: String,
    /// Inclusive Unix start in seconds.
    pub start: i64,
    /// Exclusive Unix end in seconds.
    pub end: i64,
}

/// Non-overlapping chronological entries per station key.
pub type Schedule = HashMap<String, Vec<Programme>>;

/// Failure key used for invalid data or unreachable servers.
const FAILED: &str = "failed";
/// Failure key used for rejected or expired accounts.
const EXPIRED: &str = "expired";
/// Bound decompressed input even for large multi-region listings.
const BYTE_LIMIT: u64 = 512 * 1024 * 1024;
/// Fail promptly on offline providers.
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// Large XMLTV bodies may take longer than account responses.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(120);
/// Only three independent jobs can use the provider at a time.
const IDLE_PER_HOST: usize = 3;
/// Bound redirects even for a misconfigured provider.
const MAX_REDIRECTS: usize = 4;
/// Share idle connections across worker requests.
static HTTP: OnceLock<Result<Client, reqwest::Error>> = OnceLock::new();

/// Limit provider-controlled addresses to web transport.
fn web(value: &str) -> Option<Url> {
    Url::parse(value)
        .ok()
        .filter(|u| matches!(u.scheme(), "http" | "https") && u.has_host())
}

/// Map transport errors before a URL can escape into diagnostics.
fn fetch(url: Url) -> Result<impl BufRead, String> {
    let client = HTTP
        .get_or_init(|| {
            Client::builder()
                .connect_timeout(CONNECT_TIMEOUT)
                .timeout(REQUEST_TIMEOUT)
                .pool_max_idle_per_host(IDLE_PER_HOST)
                .redirect(reqwest::redirect::Policy::custom(|attempt| {
                    if attempt.previous().len() > MAX_REDIRECTS
                        || (attempt.url().scheme() != "https"
                            && attempt.previous().iter().any(|url| url.scheme() == "https"))
                    {
                        attempt.stop()
                    } else {
                        attempt.follow()
                    }
                }))
                .referer(false)
                .build()
        })
        .as_ref()
        .map_err(|_| FAILED)?;
    let response = client
        .get(url)
        .header(reqwest::header::CACHE_CONTROL, "no-store")
        .header(reqwest::header::ACCEPT_ENCODING, "gzip")
        .send()
        .map_err(|_| FAILED)?;
    match response.status() {
        StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN => return Err(EXPIRED.into()),
        status if !status.is_success() => return Err(FAILED.into()),
        _ => {}
    }
    decode_body(response)
}

/// A network read can end in the middle of the gzip signature. Replay the
/// signature after inspecting it so both signed files and HTTP gzip work.
fn decode_body(mut response: impl Read + 'static) -> Result<impl BufRead, String> {
    let mut signature = [0; 2];
    response.read_exact(&mut signature).map_err(|_| FAILED)?;
    let reader = std::io::Cursor::new(signature).chain(response);
    let body: Box<dyn Read> = if signature == [0x1f, 0x8b] {
        Box::new(MultiGzDecoder::new(reader))
    } else {
        Box::new(reader)
    };
    Ok(BufReader::new(body.take(BYTE_LIMIT)))
}

/// Select the provider collection before materialising entries.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Collection {
    /// Linear stations.
    Live,
    /// On-demand movies.
    Movies,
}

/// Perform one independently requested load on a worker.
fn load(source: &Source, collection: Collection) -> Result<Vec<Channel>, String> {
    let origin = web(source.url.trim()).ok_or(FAILED)?;
    let channels = if source.username.is_empty() {
        lineup::playlist(fetch(origin.clone())?, &origin, collection)?
    } else {
        xtream::load(source, &origin, collection)?
    };
    if channels.is_empty() && collection == Collection::Live {
        return Err(FAILED.into());
    }
    Ok(channels)
}

/// Load and group linear stations independently of listings and movies.
///
/// # Errors
/// Returns a localisable failure or expiry key for an unavailable lineup.
// spec: docs/specs/live-tv.spec.md#sources
pub fn live(source: &Source) -> Result<Vec<Channel>, String> {
    load(source, Collection::Live)
}

/// Load movies lazily when the viewer opens on-demand.
///
/// # Errors
/// Returns a localisable failure or expiry key on source failure.
// spec: docs/specs/live-tv.spec.md#sources
pub fn vod(source: &Source) -> Result<Vec<Channel>, String> {
    load(source, Collection::Movies)
}

/// Fetch XMLTV independently so missing listings never disable playback.
///
/// # Errors
/// Returns a localisable key if the selected schedule cannot be read.
// spec: docs/specs/live-tv.spec.md#sources
pub fn schedule(source: &Source, channels: &[Channel], now: i64) -> Result<Schedule, String> {
    let url = if !source.epg.trim().is_empty() {
        web(source.epg.trim()).ok_or(FAILED)?
    } else if source.username.is_empty() {
        let Some(url) = channels.first().and_then(|c| c.guide_url.as_deref()) else {
            return Ok(Schedule::new());
        };
        web(url).ok_or(FAILED)?
    } else {
        xtream::endpoint(source, "xmltv.php")?
    };
    xmltv::parse(fetch(url)?, channels, now)
}
