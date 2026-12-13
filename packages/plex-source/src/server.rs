//! One chosen Plex Media Server: libraries, pages, search, resume points and direct playback metadata.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

use url::Url;

use crate::account::{Connection, PlexServer};
use crate::transport::{Method, REQUEST_TIMEOUT, Request, Transport, TransportFailure};
use crate::wire::{
    self, Container, Envelope, Hub, IdentityEnvelope, Media, Metadata, Section, Stream,
};
use crate::{ClientIdentity, ItemKey, LibraryKey, PlexError, ServerToken};

mod alternative;
mod lyrics;
mod versions;

pub use alternative::Delivery;

/// Rows requested per page.
// spec: docs/specs/plex-source.spec.md#library-pages
const PAGE_SIZE: u32 = 50;
/// Limit for one reachability probe.
// spec: docs/specs/plex-source.spec.md#server-choice
const PROBE_TIMEOUT: Duration = Duration::from_secs(4);
/// Longest accepted search query, in characters.
const MAX_QUERY_CHARS: usize = 200;
/// Plex `streamType` of a video track.
const VIDEO_STREAM: u8 = 1;
/// Plex `streamType` of an audio track.
const AUDIO_STREAM: u8 = 2;
/// Plex `streamType` of a subtitle track.
const SUBTITLE_STREAM: u8 = 3;
/// Subtitle codecs the native player renders as text (INV-PLAYBACK-001).
const TEXT_SUBTITLE_CODECS: [&str; 9] = [
    "srt", "subrip", "ass", "ssa", "vtt", "webvtt", "mov_text", "tx3g", "ttml",
];

/// What a library holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryKind {
    /// Films.
    Movie,
    /// TV shows.
    Show,
    /// Music by artist.
    Artist,
    /// Photos.
    Photo,
    /// A type the adapter does not know.
    Other,
}

/// One library section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Library {
    /// Section key.
    pub key: LibraryKey,
    /// Title.
    pub title: String,
    /// What it holds.
    pub kind: LibraryKind,
}

/// What an item is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ItemKind {
    /// A film.
    Movie,
    /// A TV show.
    Show,
    /// A season of a show.
    Season,
    /// An episode.
    Episode,
    /// A music artist.
    Artist,
    /// An album.
    Album,
    /// A music track.
    Track,
    /// A type the adapter does not know.
    Other,
}

/// Preserve new server kinds as generic navigable entries.
fn item_kind(raw: &str) -> ItemKind {
    match raw {
        "movie" => ItemKind::Movie,
        "show" => ItemKind::Show,
        "season" => ItemKind::Season,
        "episode" => ItemKind::Episode,
        "artist" => ItemKind::Artist,
        "album" => ItemKind::Album,
        "track" => ItemKind::Track,
        _ => ItemKind::Other,
    }
}

/// One catalogue row in provider order.
// spec: docs/specs/plex-source.spec.md#library-pages
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// Picture height of the first listed version, when supplied.
    pub height: Option<u32>,
    /// A collection uses its own children endpoint.
    pub collection: bool,
    /// Season or album that owns this episode or track.
    pub playback_parent: Option<ItemKey>,
    /// Rating key.
    pub key: ItemKey,
    /// Title.
    pub title: String,
    /// What it is.
    pub kind: ItemKind,
    /// Release year.
    pub year: Option<u16>,
    /// Item `IMDb` ID as supplied. Conflicting IDs become an invalid empty string.
    pub imdb: Option<String>,
    /// Item `TMDb` ID with the same conflict rule.
    pub tmdb: Option<String>,
    /// Item TVDB ID with the same conflict rule.
    pub tvdb: Option<String>,
    /// Exact edition label, including blank labels.
    pub edition: Option<String>,
    /// Comparable release label, currently unavailable from Plex.
    pub version: Option<String>,
    /// Summary.
    pub summary: Option<String>,
    /// Running time.
    pub duration: Option<Duration>,
    /// Resume position.
    pub resume: Option<Duration>,
    /// Watched at least once.
    pub watched: bool,
    /// Season or album title.
    pub parent_title: Option<String>,
    /// Show or artist title.
    pub grandparent_title: Option<String>,
    /// Series key for an episode or unique collection tag ID for a movie.
    pub playback_group: Option<ItemKey>,
    /// Episode, season or track number.
    pub index: Option<u32>,
    /// Inclusive final episode number when supplied.
    pub index_end: Option<u32>,
    /// Season or disc number.
    pub parent_index: Option<u32>,
    /// Poster on the chosen server; fetch with the server token header.
    pub thumb: Option<Url>,
    /// Background on the chosen server; fetch with the server token header.
    pub art: Option<Url>,
    /// Verified title artwork for this movie or show.
    pub logo: Option<Url>,
}

/// One page of rows.
// spec: docs/specs/plex-source.spec.md#library-pages
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    /// Valid rows in provider order.
    pub items: Vec<Item>,
    /// Offset of the next page, or `None` on the last page.
    pub next_offset: Option<u32>,
    /// Total rows the server reported.
    pub total: Option<u32>,
}

/// Playback state for a resume report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackState {
    /// Playing.
    Playing,
    /// Paused.
    Paused,
    /// Stopped; the last report of a session.
    Stopped,
}

impl PlaybackState {
    /// The timeline `state` value.
    fn as_str(self) -> &'static str {
        match self {
            Self::Playing => "playing",
            Self::Paused => "paused",
            Self::Stopped => "stopped",
        }
    }
}

/// Dynamic range of the video track.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DynamicRange {
    /// Standard dynamic range.
    Sdr,
    /// HDR10 (PQ transfer).
    Hdr10,
    /// Hybrid log-gamma.
    Hlg,
    /// Dolby Vision metadata present.
    DolbyVision,
}

/// One audio track.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AudioTrack {
    /// Stream identifier.
    pub id: u64,
    /// Codec.
    pub codec: Option<String>,
    /// ISO language code.
    pub language: Option<String>,
    /// Description.
    pub title: Option<String>,
    /// Channel count.
    pub channels: Option<u8>,
    /// Selected by default.
    pub default: bool,
}

/// One text subtitle track.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubtitleTrack {
    /// Stream identifier.
    pub id: u64,
    /// Text codec.
    pub codec: String,
    /// ISO language code.
    pub language: Option<String>,
    /// Description.
    pub title: Option<String>,
    /// Forced subtitle.
    pub forced: bool,
    /// Selected by default.
    pub default: bool,
    /// Sidecar file on the chosen server, or `None` when embedded.
    pub external: Option<Url>,
}

/// What the player needs to play one item directly.
// spec: docs/specs/plex-source.spec.md#direct-playback
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DirectPlay {
    /// Latest resume point from the item request, independent of listing age.
    pub resume: Option<Duration>,
    /// The file on the chosen server, without a token; send the server token header.
    pub url: Url,
    /// Container format.
    pub container: Option<String>,
    /// File size in bytes.
    pub size: Option<u64>,
    /// Running time.
    pub duration: Option<Duration>,
    /// Video codec, absent for audio.
    pub video_codec: Option<String>,
    /// Dynamic range, absent without a video track.
    pub dynamic_range: Option<DynamicRange>,
    /// Audio tracks in provider order.
    pub audio: Vec<AudioTrack>,
    /// Text subtitle tracks in provider order.
    pub subtitles: Vec<SubtitleTrack>,
}

/// One token-free identity check on a candidate address.
/// spec: docs/specs/plex-source.spec.md#server-choice
fn verify(
    identity: &ClientIdentity,
    transport: &(impl Transport + ?Sized),
    connection: &Connection,
    machine: &str,
) -> bool {
    let Ok(url) = connection.uri.join("/identity") else {
        return false;
    };
    let request = Request {
        method: Method::Get,
        url,
        headers: identity.headers(),
        timeout: PROBE_TIMEOUT,
    };
    wire::send_json::<_, IdentityEnvelope>(transport, &request)
        .is_ok_and(|reply| reply.container.machine_identifier == machine)
}

/// Lower-priority probes use no account token. Their results cannot change a chosen server.
/// A dropped client joins unfinished requests, each bounded by `PROBE_TIMEOUT`.
/// spec: docs/specs/plex-source.spec.md#server-choice
#[derive(Debug, Default)]
struct Probes(VecDeque<Option<std::thread::JoinHandle<bool>>>);

impl Drop for Probes {
    fn drop(&mut self) {
        for handle in self.0.drain(..).flatten() {
            // * A completed or panicked lower-priority identity check has no consumer.
            let _ = handle.join();
        }
    }
}

/// Join in priority order only until the first verified machine, keeping each tier isolated.
/// spec: docs/specs/plex-source.spec.md#server-choice
fn select_shared<'a>(
    identity: &ClientIdentity,
    transport: &Arc<dyn Transport + Send + Sync>,
    server: &'a PlexServer,
) -> Option<(&'a Connection, Probes)> {
    const PROBES: usize = 6;
    for tier in server
        .connections
        .chunk_by(|a, b| (a.relay, a.local) == (b.relay, b.local))
    {
        for batch in tier.chunks(PROBES) {
            let race = batch.len() > 1 && batch.first().is_some_and(|c| c.local && !c.relay);
            let quick = if race { transport.local_race() } else { None };
            for pool in quick.iter().chain(std::iter::once(transport)) {
                let mut jobs = Probes::default();
                for address in batch {
                    let client = Arc::clone(pool);
                    let connection = address.clone();
                    let machine = server.machine_id.clone();
                    let identity = identity.clone();
                    let job = std::thread::Builder::new()
                        .spawn(move || verify(&identity, client.as_ref(), &connection, &machine));
                    jobs.0.push_back(job.ok());
                }
                for connection in batch {
                    let matched = match jobs.0.pop_front().flatten() {
                        Some(handle) => handle.join().unwrap_or(false),
                        None => verify(identity, pool.as_ref(), connection, &server.machine_id),
                    };
                    if matched {
                        return Some((connection, jobs));
                    }
                }
            }
        }
    }
    None
}

/// One metadata answer: the row when valid, its resume point and its media versions in provider order.
type Fetched = (Option<Item>, Option<Duration>, Vec<Media>);

/// A client for one chosen server connection.
#[derive(Debug)]
pub struct PlexServerClient<T> {
    /// Owned until this worker releases the connection.
    _probes: Probes,
    /// This device's identity.
    identity: ClientIdentity,
    /// The HTTP port.
    transport: T,
    /// The chosen HTTPS origin.
    base: Url,
    /// The server's access token.
    token: ServerToken,
}

impl<T: Transport> PlexServerClient<T> {
    /// Probes `server`'s connections in order and keeps the first that answers as that server.
    ///
    /// # Errors
    ///
    /// Returns [`PlexError::NoReachableConnection`] when none does.
    // spec: docs/specs/plex-source.spec.md#server-choice
    pub fn select(
        identity: ClientIdentity,
        transport: T,
        server: &PlexServer,
    ) -> Result<Self, PlexError> {
        let reachable = match transport.shared() {
            Some(client) => select_shared(&identity, &client, server),
            None => server
                .connections
                .iter()
                .find(|connection| verify(&identity, &transport, connection, &server.machine_id))
                .map(|connection| (connection, Probes::default())),
        };
        let Some((connection, probes)) = reachable else {
            return Err(PlexError::NoReachableConnection);
        };
        Ok(Self {
            identity,
            transport,
            base: connection.uri.clone(),
            _probes: probes,
            token: server.token.clone(),
        })
    }

    /// The chosen origin.
    #[must_use]
    pub fn connection(&self) -> &Url {
        &self.base
    }

    /// The server token, for the player's and artwork loader's header.
    #[must_use]
    pub fn token(&self) -> &ServerToken {
        &self.token
    }

    /// Lists the libraries.
    ///
    /// # Errors
    ///
    /// Returns [`PlexError`] when the server fails or answers malformed.
    // spec: docs/specs/plex-source.spec.md#library-pages
    pub fn libraries(&self) -> Result<Vec<Library>, PlexError> {
        let container = self.container(&self.request("/library/sections")?)?;
        Ok(wire::rows::<Section>(container.directory)
            .filter_map(|section| {
                let key = LibraryKey::parse(&section.key)?;
                let title = nonblank(Some(section.title))?;
                let kind = match section.kind.as_str() {
                    "movie" => LibraryKind::Movie,
                    "show" => LibraryKind::Show,
                    "artist" => LibraryKind::Artist,
                    "photo" => LibraryKind::Photo,
                    _ => LibraryKind::Other,
                };
                Some(Library { key, title, kind })
            })
            .collect())
    }

    /// One page of a library's top-level items starting at `offset`.
    ///
    /// # Errors
    ///
    /// Returns [`PlexError::Malformed`] when the server answers another offset, or another [`PlexError`].
    // spec: docs/specs/plex-source.spec.md#library-pages
    pub fn library_page(&self, library: &LibraryKey, offset: u32) -> Result<Page, PlexError> {
        self.page(
            &format!("/library/sections/{}/all", library.as_str()),
            offset,
        )
    }

    /// One page of an item's children, such as a show's seasons or a season's episodes.
    ///
    /// # Errors
    ///
    /// Returns [`PlexError::Malformed`] when the server answers another offset, or another [`PlexError`].
    // spec: docs/specs/plex-source.spec.md#library-pages
    pub fn children(&self, parent: &ItemKey, offset: u32) -> Result<Page, PlexError> {
        self.page(
            &format!("/library/metadata/{}/children", parent.as_str()),
            offset,
        )
    }

    /// List the current viewer's collections across libraries.
    ///
    /// # Errors
    /// Returns [`PlexError`] on request failure or an invalid page.
    // spec: docs/specs/plex-source.spec.md#library-pages
    pub fn collections(&self, offset: u32) -> Result<Page, PlexError> {
        let mut page = self.page("/library/all?type=18", offset)?;
        page.items.retain(|item| item.collection);
        Ok(page)
    }

    /// Browse one verified collection on this server.
    ///
    /// # Errors
    /// Returns [`PlexError`] on request failure or an invalid page.
    // spec: docs/specs/plex-source.spec.md#library-pages
    pub fn collection_members(&self, key: &ItemKey, offset: u32) -> Result<Page, PlexError> {
        self.page(
            &format!("/library/collections/{}/children", key.as_str()),
            offset,
        )
    }

    /// Playable siblings spanning the whole show or movie collection of `item`, in numbered order.
    ///
    /// Episodes follow the verified series' leaves across every season ordered by season then
    /// episode number; movies follow their verified collection in server order. The returned line
    /// never wraps and always contains `item` when non-empty. Returns an empty list for an item
    /// with no verified group or one absent from its own group.
    ///
    /// # Errors
    ///
    /// Returns [`PlexError`] on request failure or a malformed page.
    // spec: docs/specs/plex-source.spec.md#playback-order
    pub fn playback_order(&self, item: &Item) -> Result<Vec<Item>, PlexError> {
        match item.kind {
            ItemKind::Episode => {
                let Some(series) = item.playback_group.clone() else {
                    return Ok(Vec::new());
                };
                let episodes = self.series_episodes(&series)?;
                Ok(verified_line(episodes, &item.key))
            }
            ItemKind::Movie => {
                let Some(collection) = item.playback_group.clone() else {
                    return Ok(Vec::new());
                };
                // A Plex tag is a collection index, distinct from its rating key.
                let path = format!("/library/all?type=18&index={}", collection.as_str());
                let candidates = self.page(&path, 0)?;
                if candidates.next_offset.is_some() || candidates.items.len() > 8 {
                    return Ok(Vec::new());
                }
                for group in candidates.items.iter().filter(|row| row.collection) {
                    let movies = self
                        .all_members(&group.key)?
                        .into_iter()
                        .filter(|row| row.kind == ItemKind::Movie)
                        .collect();
                    let line = verified_line(movies, &item.key);
                    if !line.is_empty() {
                        return Ok(line);
                    }
                }
                Ok(Vec::new())
            }
            ItemKind::Show
            | ItemKind::Season
            | ItemKind::Artist
            | ItemKind::Album
            | ItemKind::Track
            | ItemKind::Other => Ok(Vec::new()),
        }
    }

    /// Numbered episodes of a verified show, excluding foreign leaves.
    /// # Errors
    /// Returns a server or pagination error for an incomplete listing.
    // spec: docs/specs/plex-source.spec.md#playback-order
    pub fn series_episodes(&self, series: &ItemKey) -> Result<Vec<Item>, PlexError> {
        let mut episodes: Vec<Item> = self
            .all_leaves(series)?
            .into_iter()
            .filter(|row| {
                row.kind == ItemKind::Episode
                    && row.parent_index.is_some()
                    && row.index.is_some()
                    && row
                        .playback_group
                        .as_ref()
                        .is_none_or(|group| group == series)
            })
            .collect();
        episodes.sort_by_key(|row| (row.parent_index, row.index));
        Ok(episodes)
    }

    /// Every episode of a series across its seasons, from one bounded `allLeaves` listing.
    ///
    /// # Errors
    ///
    /// Returns [`PlexError`] on request failure or a malformed page.
    // spec: docs/specs/plex-source.spec.md#playback-order
    fn all_leaves(&self, series: &ItemKey) -> Result<Vec<Item>, PlexError> {
        collect_pages(|offset| {
            self.page(
                &format!("/library/metadata/{}/allLeaves", series.as_str()),
                offset,
            )
        })
    }

    /// Every member of one collection, following `next_offset` through to the last page.
    fn all_members(&self, key: &ItemKey) -> Result<Vec<Item>, PlexError> {
        collect_pages(|offset| self.collection_members(key, offset))
    }

    /// Movies and episodes across libraries, newest additions first.
    ///
    /// # Errors
    ///
    /// Returns [`PlexError`] on request failure or a malformed page.
    // spec: docs/specs/plex-source.spec.md#recent-watched-and-music
    pub fn recent(&self, offset: u32) -> Result<Page, PlexError> {
        let mut page = self.page("/library/all?type=1,4&sort=addedAt:desc", offset)?;
        page.items
            .retain(|item| matches!(item.kind, ItemKind::Movie | ItemKind::Episode));
        Ok(page)
    }

    /// Watched movies and episodes across libraries, most recently viewed first.
    ///
    /// # Errors
    ///
    /// Returns [`PlexError`] on request failure or a malformed page.
    // spec: docs/specs/plex-source.spec.md#recent-watched-and-music
    pub fn watched(&self, offset: u32) -> Result<Page, PlexError> {
        let mut page = self.page(
            "/library/all?type=1,4&sort=lastViewedAt:desc&unwatched=0",
            offset,
        )?;
        page.items.retain(|item| {
            item.watched && matches!(item.kind, ItemKind::Movie | ItemKind::Episode)
        });
        Ok(page)
    }

    /// Music tracks across libraries, newest additions first.
    ///
    /// # Errors
    ///
    /// Returns [`PlexError`] on request failure or a malformed page.
    // spec: docs/specs/plex-source.spec.md#recent-watched-and-music
    pub fn music(&self, offset: u32) -> Result<Page, PlexError> {
        let mut page = self.page("/library/all?type=10&sort=addedAt:desc", offset)?;
        page.items.retain(|item| item.kind == ItemKind::Track);
        Ok(page)
    }

    /// Searches every library for `query`, up to `limit` rows per hub.
    ///
    /// # Errors
    ///
    /// Returns [`PlexError::InvalidInput`] for a blank or overlong query or a limit outside 1 to 50.
    // spec: docs/specs/plex-source.spec.md#library-pages
    pub fn search(&self, query: &str, limit: u32) -> Result<Vec<Item>, PlexError> {
        let query = query.trim();
        if query.is_empty() || query.chars().count() > MAX_QUERY_CHARS {
            return Err(PlexError::InvalidInput("search query"));
        }
        if !(1..=PAGE_SIZE).contains(&limit) {
            return Err(PlexError::InvalidInput("search limit"));
        }
        let mut request = self.listing_request("/hubs/search")?;
        let _ = request
            .url
            .query_pairs_mut()
            .append_pair("query", query)
            .append_pair("limit", &limit.to_string());
        let container = self.discovery_container(&request)?;
        Ok(wire::rows::<Hub>(container.hub)
            .flat_map(|hub| wire::rows::<Metadata>(hub.metadata))
            .filter(|row| row.reason.is_none())
            .filter_map(|row| self.item(row))
            .collect())
    }

    /// Allow one fresh connection for interrupted, read-only discovery requests.
    // spec: docs/specs/plex-source.spec.md#library-pages
    fn discovery_container(&self, request: &Request) -> Result<Container, PlexError> {
        match self.container(request) {
            Err(PlexError::Transport(error))
                if matches!(
                    error.kind,
                    TransportFailure::Other | TransportFailure::Connect
                ) =>
            {
                // * Spread retries across devices without passing query data to a scheduler.
                const MIN_MS: u64 = 40;
                const SPREAD_MS: u64 = 81;
                let seed = self.identity.client_identifier.bytes().fold(0_u64, |h, b| {
                    h.wrapping_mul(31).wrapping_add(u64::from(b)) % SPREAD_MS
                });
                std::thread::sleep(Duration::from_millis(MIN_MS.saturating_add(seed)));
                self.container(request)
            }
            result => result,
        }
    }

    /// The user's resume list.
    ///
    /// # Errors
    ///
    /// Returns [`PlexError`] when the server fails or answers malformed.
    // spec: docs/specs/plex-source.spec.md#library-pages
    pub fn continue_watching(&self) -> Result<Vec<Item>, PlexError> {
        let container =
            self.discovery_container(&self.listing_request("/hubs/continueWatching/items")?)?;
        Ok(wire::rows::<Metadata>(container.metadata)
            .filter_map(|row| self.item(row))
            .collect())
    }

    /// Reports the playback position of `item` so Plex keeps its resume point.
    ///
    /// # Errors
    ///
    /// Returns [`PlexError::InvalidInput`] for a blank session or one that is not visible ASCII, or another
    /// [`PlexError`] when the server rejects the report.
    // spec: docs/specs/plex-source.spec.md#resume-points
    pub fn report_progress(
        &self,
        item: &ItemKey,
        state: PlaybackState,
        position: Duration,
        duration: Duration,
        session: &str,
    ) -> Result<(), PlexError> {
        let session = crate::header_value(session, "session")?;
        let duration = millis(duration);
        let time = millis(position).min(duration);
        let mut request = self.request("/:/timeline")?;
        let _ = request
            .url
            .query_pairs_mut()
            .append_pair("ratingKey", item.as_str())
            .append_pair("key", &format!("/library/metadata/{}", item.as_str()))
            .append_pair("state", state.as_str())
            .append_pair("time", &time.to_string())
            .append_pair("duration", &duration.to_string());
        request.headers.push(("X-Plex-Session-Identifier", session));
        let _ = wire::send(&self.transport, &request)?;
        Ok(())
    }

    /// Marks `item` watched or unwatched. A season key covers its whole season.
    ///
    /// # Errors
    ///
    /// Returns [`PlexError::InvalidInput`] for a kind other than movie, episode or season, or
    /// another [`PlexError`] when the server rejects the scrobble.
    // spec: docs/specs/plex-source.spec.md#watched-state
    pub fn set_watched(&self, item: &Item, watched: bool) -> Result<(), PlexError> {
        if !matches!(
            item.kind,
            ItemKind::Movie | ItemKind::Episode | ItemKind::Season
        ) {
            return Err(PlexError::InvalidInput("watched kind"));
        }
        let path = if watched {
            "/:/scrobble"
        } else {
            "/:/unscrobble"
        };
        let mut request = self.request(path)?;
        let _ = request
            .url
            .query_pairs_mut()
            .append_pair("key", item.key.as_str())
            .append_pair("identifier", "com.plexapp.plugins.library");
        let _ = wire::send(&self.transport, &request)?;
        Ok(())
    }

    /// Direct playback metadata for `item`'s first playable part.
    ///
    /// # Errors
    ///
    /// Returns [`PlexError::NoDirectPlay`] when no media version has a valid part, or another [`PlexError`].
    // spec: docs/specs/plex-source.spec.md#direct-playback
    pub fn direct_play(&self, item: &ItemKey) -> Result<DirectPlay, PlexError> {
        self.resolve(item).map(|(_, play)| play)
    }

    /// Direct playback for `item` with the fresh catalogue row it belongs to, for opening by key alone.
    ///
    /// # Errors
    ///
    /// Returns [`PlexError::Malformed`] when the response lacks a valid row or answers for another key,
    /// [`PlexError::NoDirectPlay`] when no media version has a valid part, or another [`PlexError`].
    // spec: docs/specs/plex-source.spec.md#direct-playback
    pub fn play_item(&self, item: &ItemKey) -> Result<(Item, DirectPlay), PlexError> {
        match self.resolve(item)? {
            (Some(fresh), play) if fresh.key == *item => Ok((fresh, play)),
            _ => Err(PlexError::Malformed("metadata item")),
        }
    }

    /// The item's metadata row, when valid, and its direct playback, from one request.
    fn resolve(&self, item: &ItemKey) -> Result<(Option<Item>, DirectPlay), PlexError> {
        let (fresh, resume, media) = self.fetch(item)?;
        let play = media
            .into_iter()
            .find_map(|media| self.plan(media, resume))
            .ok_or(PlexError::NoDirectPlay)?;
        Ok((fresh, play))
    }

    /// One fresh metadata request: the row when valid, its resume point and its media versions in provider order.
    fn fetch(&self, item: &ItemKey) -> Result<Fetched, PlexError> {
        let container =
            self.container(&self.request(&format!("/library/metadata/{}", item.as_str()))?)?;
        let Some(row) = container.metadata.into_iter().next() else {
            return Err(PlexError::NotFound);
        };
        let mut row: Metadata =
            serde_json::from_value(row).map_err(|_| PlexError::Malformed("metadata"))?;
        let resume = positive(row.view_offset);
        let media = std::mem::take(&mut row.media);
        Ok((self.item(row), resume, media))
    }

    /// The direct plan for one media version's first part, or `None` when that part has no safe path.
    // spec: docs/specs/plex-source.spec.md#direct-playback
    fn plan(&self, media: Media, resume: Option<Duration>) -> Option<DirectPlay> {
        let part = media.parts.into_iter().next()?;
        let url = self.on_server(part.key.as_deref()?, "/library/parts/")?;
        let streams: Vec<Stream> = wire::rows(part.streams).collect();
        let dynamic_range = streams
            .iter()
            .find(|s| s.kind == VIDEO_STREAM)
            .map(|video| {
                if video.dovi_present {
                    DynamicRange::DolbyVision
                } else {
                    match video.color_trc.as_deref() {
                        Some("smpte2084") => DynamicRange::Hdr10,
                        Some("arib-std-b67") => DynamicRange::Hlg,
                        _ => DynamicRange::Sdr,
                    }
                }
            });
        let audio = streams
            .iter()
            .filter(|s| s.kind == AUDIO_STREAM)
            .map(|s| AudioTrack {
                id: s.id,
                codec: s.codec.clone(),
                language: s.language_code.clone(),
                title: s.display_title.clone().or_else(|| s.title.clone()),
                channels: s.channels,
                default: s.default,
            })
            .collect();
        let subtitles = streams
            .iter()
            .filter(|s| s.kind == SUBTITLE_STREAM && s.embedded_in_video.is_none())
            .filter_map(|s| self.subtitle(s))
            .collect();
        Some(DirectPlay {
            resume,
            url,
            container: part.container.or(media.container),
            size: part.size,
            duration: positive(part.duration.or(media.duration)),
            video_codec: media.video_codec,
            dynamic_range,
            audio,
            subtitles,
        })
    }

    /// A text subtitle, or `None` for bitmap, unknown or unsafe external tracks.
    fn subtitle(&self, stream: &Stream) -> Option<SubtitleTrack> {
        let codec = stream.codec.as_deref()?.to_ascii_lowercase();
        if !TEXT_SUBTITLE_CODECS.contains(&codec.as_str()) {
            return None;
        }
        let external = match stream.key.as_deref() {
            Some(key) => Some(self.on_server(key, "/library/streams/")?),
            None => None,
        };
        Some(SubtitleTrack {
            id: stream.id,
            codec,
            language: stream.language_code.clone(),
            title: stream
                .display_title
                .clone()
                .or_else(|| stream.title.clone()),
            forced: stream.forced,
            default: stream.default,
            external,
        })
    }

    /// Ask for item-level GUIDs on every listing in the original request.
    // spec: docs/specs/plex-source.spec.md#library-pages
    fn listing_request(&self, path: &str) -> Result<Request, PlexError> {
        let mut request = self.request(path)?;
        let _ = request
            .url
            .query_pairs_mut()
            .append_pair("includeGuids", "1");
        Ok(request)
    }

    /// One page of `path` starting at `offset`.
    fn page(&self, path: &str, offset: u32) -> Result<Page, PlexError> {
        let mut request = self.listing_request(path)?;
        request
            .headers
            .push(("X-Plex-Container-Start", offset.to_string()));
        request
            .headers
            .push(("X-Plex-Container-Size", PAGE_SIZE.to_string()));
        let container = self.container(&request)?;
        if container
            .offset
            .is_some_and(|reported| reported != u64::from(offset))
        {
            return Err(PlexError::Malformed("page offset"));
        }
        let total = container.total_size.and_then(|t| u32::try_from(t).ok());
        let received = u32::try_from(container.metadata.len())
            .map_err(|_| PlexError::Malformed("page size"))?;
        let next = offset
            .checked_add(received)
            .ok_or(PlexError::Malformed("page offset"))?;
        let last = received == 0 || total.is_some_and(|total| next >= total);
        let items = wire::rows::<Metadata>(container.metadata)
            .filter_map(|row| self.item(row))
            .collect();
        Ok(Page {
            items,
            next_offset: (!last).then_some(next),
            total,
        })
    }

    /// Require the exact title's image route, never an inherited series image.
    // spec: docs/specs/plex-source.spec.md#library-pages
    fn title_logo(&self, key: &ItemKey, images: &serde_json::Value) -> Option<Url> {
        let prefix = format!("/library/metadata/{}/clearLogo", key.as_str());
        images.as_array()?.iter().find_map(|image| {
            if image.get("type")?.as_str()? != "clearLogo" {
                return None;
            }
            let path = image.get("url")?.as_str()?;
            let tail = path.strip_prefix(&prefix)?;
            if !tail.is_empty() {
                let revision = tail.strip_prefix('/')?;
                if revision.is_empty() || !revision.bytes().all(|b| b.is_ascii_digit()) {
                    return None;
                }
            }
            self.on_server(path, &prefix)
        })
    }

    /// A domain item, or `None` when the row lacks a valid key or title.
    fn item(&self, row: Metadata) -> Option<Item> {
        let key = ItemKey::parse(&row.rating_key)?;
        let kind = item_kind(&row.kind);
        let playback_group = playback_group(kind, &key, &row);
        let title = nonblank(Some(row.title))?;
        let edition = row
            .edition_title
            .as_ref()
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned);
        let index_end = row
            .index_end
            .as_ref()
            .and_then(serde_json::Value::as_u64)
            .and_then(|n| u32::try_from(n).ok());
        let ids = if matches!(kind, ItemKind::Movie | ItemKind::Show | ItemKind::Episode)
            && (row.edition_title.is_none() || edition.is_some())
            && (row.index_end.is_none() || index_end.is_some())
        {
            row.guids
                .as_ref()
                .and_then(ExternalIds::parse)
                .unwrap_or_default()
        } else {
            ExternalIds::default()
        };
        let logo = row
            .images
            .as_ref()
            .filter(|_| matches!(kind, ItemKind::Movie | ItemKind::Show))
            .and_then(|images| self.title_logo(&key, images));
        Some(Item {
            height: row
                .media
                .first()
                .and_then(|media| media.height.as_ref())
                .and_then(serde_json::Value::as_u64)
                .and_then(|value| u32::try_from(value).ok())
                .filter(|height| *height > 0),
            collection: row.kind == "collection",
            playback_group,
            playback_parent: match kind {
                ItemKind::Episode | ItemKind::Track => row
                    .parent_rating_key
                    .as_ref()
                    .and_then(|value| value.as_str())
                    .and_then(ItemKey::parse)
                    .filter(|parent| *parent != key),
                ItemKind::Movie
                | ItemKind::Show
                | ItemKind::Season
                | ItemKind::Artist
                | ItemKind::Album
                | ItemKind::Other => None,
            },
            logo,
            key,
            title,
            kind,
            year: row.year.filter(|y| *y > 0),
            imdb: ids.imdb,
            tmdb: ids.tmdb,
            tvdb: ids.tvdb,
            edition,
            version: None,
            summary: nonblank(row.summary),
            duration: positive(row.duration),
            resume: positive(row.view_offset),
            watched: row.view_count.is_some_and(|n| n > 0),
            parent_title: nonblank(row.parent_title),
            grandparent_title: nonblank(row.grandparent_title),
            index: row.index,
            index_end,
            parent_index: row.parent_index,
            thumb: row
                .thumb
                .as_deref()
                .and_then(|p| self.on_server(p, "/library/"))
                .or_else(|| {
                    if kind != ItemKind::Track {
                        return None;
                    }
                    row.parent_thumb
                        .as_ref()
                        .and_then(serde_json::Value::as_str)
                        .and_then(|path| self.on_server(path, "/library/"))
                        .or_else(|| {
                            let album = ItemKey::parse(row.parent_rating_key.as_ref()?.as_str()?)?;
                            self.on_server(
                                &format!("/library/metadata/{}/thumb", album.as_str()),
                                "/library/metadata/",
                            )
                        })
                }),
            art: row
                .art
                .as_deref()
                .and_then(|p| self.on_server(p, "/library/")),
        })
    }

    /// `path` on the chosen origin when it starts with `prefix` and holds no traversal, query or fragment.
    fn on_server(&self, path: &str, prefix: &str) -> Option<Url> {
        let safe = path.starts_with(prefix)
            && !path.chars().any(char::is_control)
            && !path.contains(['?', '#', '\\', '%'])
            && path
                .split('/')
                .all(|segment| segment != ".." && segment != ".");
        let url = safe.then(|| self.base.join(path).ok()).flatten()?;
        (url.origin() == self.base.origin() && url.path().starts_with(prefix)).then_some(url)
    }

    /// An authorized GET of `path` on the chosen origin.
    fn request(&self, path: &str) -> Result<Request, PlexError> {
        let url = self
            .base
            .join(path)
            .map_err(|_| PlexError::InvalidInput("path"))?;
        let mut headers = self.identity.headers();
        let (name, value) = self.token.header();
        headers.push((name, value.to_owned()));
        Ok(Request {
            method: Method::Get,
            url,
            headers,
            timeout: REQUEST_TIMEOUT,
        })
    }

    /// Sends `request` and unwraps its `MediaContainer`.
    fn container(&self, request: &Request) -> Result<Container, PlexError> {
        wire::send_json::<_, Envelope>(&self.transport, request).map(|e| e.container)
    }
}

/// Accumulate rows from `fetch` until it reports no continuation.
/// spec: docs/specs/plex-source.spec.md#playback-order
fn collect_pages(fetch: impl Fn(u32) -> Result<Page, PlexError>) -> Result<Vec<Item>, PlexError> {
    let mut rows = Vec::new();
    let mut offset = 0;
    for _ in 0..64 {
        let page = fetch(offset)?;
        rows.extend(page.items);
        match page.next_offset {
            Some(next) if next > offset => offset = next,
            Some(_) => break,
            None => return Ok(rows),
        }
    }
    Err(PlexError::Malformed("playback order pagination"))
}

/// Keep the ordered line only when it still contains the playing key, so a missing or
/// renumbered item yields no neighbours instead of a foreign succession.
/// spec: docs/specs/plex-source.spec.md#playback-order
fn verified_line(items: Vec<Item>, current: &ItemKey) -> Vec<Item> {
    if items.iter().any(|row| row.key == *current) {
        items
    } else {
        Vec::new()
    }
}

/// A second tag makes the movie grouping ambiguous.
/// spec: docs/specs/plex-source.spec.md#library-pages
fn playback_group(kind: ItemKind, key: &ItemKey, row: &Metadata) -> Option<ItemKey> {
    match kind {
        ItemKind::Episode => ItemKey::parse(row.grandparent_rating_key.as_ref()?.as_str()?)
            .filter(|parent| parent != key),
        ItemKind::Movie => {
            let [tag] = row.collections.as_ref()?.as_array()?.as_slice() else {
                return None;
            };
            let id = tag.get("id")?;
            let number = id
                .as_u64()
                .or_else(|| ItemKey::parse(id.as_str()?)?.as_str().parse().ok())?;
            (number > 0).then(|| ItemKey(number.to_string()))
        }
        ItemKind::Show
        | ItemKind::Season
        | ItemKind::Artist
        | ItemKind::Album
        | ItemKind::Track
        | ItemKind::Other => None,
    }
}

/// Item-level GUID suffixes for validation by the catalogue identity service.
// spec: docs/specs/plex-source.spec.md#library-pages
#[derive(Debug, Default)]
struct ExternalIds {
    /// `IMDb` title ID.
    imdb: Option<String>,
    /// `TMDb` ID.
    tmdb: Option<String>,
    /// TVDB ID.
    tvdb: Option<String>,
}

impl ExternalIds {
    /// Withhold the whole set when an entry cannot be assigned to a namespace.
    fn parse(guids: &serde_json::Value) -> Option<Self> {
        let mut ids = Self::default();
        for guid in guids.as_array()? {
            let (scheme, value) = guid.get("id")?.as_str()?.split_once("://")?;
            if !scheme.starts_with(|c: char| c.is_ascii_alphabetic())
                || !scheme
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'-' | b'.'))
            {
                return None;
            }
            let slot = match scheme.to_ascii_lowercase().as_str() {
                "imdb" => &mut ids.imdb,
                "tmdb" | "themoviedb" => &mut ids.tmdb,
                "tvdb" | "thetvdb" => &mut ids.tvdb,
                _ => continue,
            };
            match slot {
                Some(previous) if previous != value => previous.clear(),
                Some(_) => {}
                None => *slot = Some(value.to_owned()),
            }
        }
        Some(ids)
    }
}

/// A trimmed nonblank string, or `None`.
fn nonblank(value: Option<String>) -> Option<String> {
    let value = value?;
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

/// Positive milliseconds as a duration; zero and absent are absence.
fn positive(millis: Option<u64>) -> Option<Duration> {
    millis.filter(|m| *m > 0).map(Duration::from_millis)
}

/// A duration in whole milliseconds, saturating.
fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests;
