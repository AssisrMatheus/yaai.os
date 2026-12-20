//! Account collections, ratings, Watch later, comments and playback history through the
//! authorized `YouTube` TV endpoints. Requests and parsers stay separate so fixtures cover
//! every provider shape without a network.

// spec: docs/specs/youtube-source.spec.md#authorized-tv-endpoints
use super::{
    AccessToken, Body, REQUEST_TIMEOUT, Request, SourceError, Video, VideoPage, approved_thumbnail,
    check_status, decode_success, perform,
};
use serde_json::{Map, Value, json};
use std::{fmt, time::Duration};

mod actions;
mod chat;
pub use chat::{LiveChatMessage, LiveChatPage};
mod comments;
mod feeds;
pub use feeds::SearchChannel;
mod home;
mod identities;
pub use home::{HomePage, HomeRow, ShelfFeed};
pub use identities::Identity;
pub(super) use identities::{channel_likes, valid_page};

pub use actions::{ChannelPage, PlaylistOption, RecordingLabels, VideoChannel};
pub use comments::{Comment, CommentId, CommentPage, Comments};

/// Base of the TV client endpoints.
const INNERTUBE_URL: &str = "https://www.youtube.com/youtubei/v1/";
/// TV client name the endpoints answer with tile layouts.
const TV_CLIENT_NAME: &str = "TVHTML5";
/// TV client version pinned from `SmartTube`'s `CLIENTS.TV` at `MediaServiceCore` 04c8dff.
const TV_CLIENT_VERSION: &str = "7.20260901.15.00";
/// TV user agent pinned from `SmartTube`'s `USER_AGENT_TV` at `MediaServiceCore` 04c8dff.
pub(crate) const TV_USER_AGENT: &str = "Mozilla/5.0 (Linux armeabi-v7a; Android 7.1.2; Fire OS 6.0) Cobalt/22.lts.3.306369-gold (unlike Gecko) v8/8.8.278.8-jit gles Starboard/13, Amazon_ATV_mediatek8695_2019/NS6294 (Amazon, AFTMM, Wireless) com.amazon.firetv.youtube/22.3.r2.v66.0";
/// TV browse and player responses carry layout and format data well beyond the Data API.
const INNERTUBE_LIMIT: usize = 4 * 1024 * 1024;
/// Account Watch later playlist.
const WATCH_LATER_PLAYLIST: &str = "WL";
/// Tile content type of a playable video.
const VIDEO_TILE: &str = "TILE_CONTENT_TYPE_VIDEO";
/// Bytes of nonce seed; twelve bytes encode to the provider's sixteen-character nonce.
const NONCE_SEED_BYTES: usize = 12;
/// Characters of the URL-safe nonce alphabet.
const NONCE_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// A validated `YouTube` video identifier, safe to place in a URL or request body.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct VideoId(String);

impl VideoId {
    /// The identifier as sent to the provider.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<&str> for VideoId {
    type Error = SourceError;

    /// Accept only non-empty identifiers made of letters, digits, `-` and `_`.
    fn try_from(value: &str) -> Result<Self, Self::Error> {
        if value.is_empty()
            || !value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
        {
            return Err(SourceError::InvalidVideoId);
        }
        Ok(Self(value.to_owned()))
    }
}

impl fmt::Display for VideoId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// An account collection browsed through the TV endpoints.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Collection {
    /// The signed-in account’s TV Home feed.
    Home,
    /// Videos the account watched, newest first.
    History,
    /// The account's Watch later playlist.
    WatchLater,
    /// The provider's Trending page, loaded only on explicit selection.
    Trending,
}

impl Collection {
    /// Browse target pinned from `SmartTube`'s `BrowseApiHelper` at `MediaServiceCore` 04c8dff.
    fn browse(self) -> Value {
        match self {
            Self::Home => json!({ "browseId": "default" }),
            Self::History => json!({ "browseId": "FEhistory" }),
            Self::WatchLater => json!({ "browseId": "FEmy_youtube", "params": "cAc%3D" }),
            Self::Trending => json!({ "browseId": "FEtrending", "params": "6gQJRkVleHBsb3Jl" }),
        }
    }
}

/// The account's rating of one video.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Rating {
    /// Neither liked nor disliked.
    #[default]
    Unrated,
    /// Liked by the account.
    Like,
    /// Disliked by the account.
    Dislike,
}

/// Client playback nonce that links watch-time reports to one viewing.
#[derive(Clone, PartialEq, Eq)]
pub struct PlaybackNonce(String);

impl PlaybackNonce {
    /// Encode caller-supplied entropy as the provider's sixteen URL-safe characters.
    #[must_use]
    pub fn from_seed(seed: [u8; NONCE_SEED_BYTES]) -> Self {
        let mut bytes = [0_u8; 16];
        for (slot, byte) in bytes.iter_mut().skip(4).zip(seed) {
            *slot = byte;
        }
        let bits = u128::from_be_bytes(bytes);
        // Each character carries six of the 96 seed bits, most significant first.
        let nonce = (0..=90_u32)
            .rev()
            .step_by(6)
            .map(|shift| {
                let index = usize::try_from(bits >> shift & 0x3f).unwrap_or_default();
                char::from(NONCE_ALPHABET.get(index).copied().unwrap_or(b'A'))
            })
            .collect();
        Self(nonce)
    }
}

impl fmt::Debug for PlaybackNonce {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PlaybackNonce").finish_non_exhaustive()
    }
}

/// Watch-history reporting state for one viewing of one video.
#[derive(Clone)]
pub struct PlaybackSession {
    /// Video being watched.
    video: VideoId,
    /// Provider address that creates the watch record.
    playback_url: url::Url,
    /// Provider address that extends watch time.
    watchtime_url: url::Url,
    /// Nonce shared by every report of this viewing.
    nonce: PlaybackNonce,
    /// Whether the provider has confirmed the watch record.
    recorded: bool,
    /// Last position whose watch time the provider confirmed.
    reported: Option<Duration>,
}

impl PlaybackSession {
    /// The video this session reports.
    #[must_use]
    pub fn video(&self) -> &VideoId {
        &self.video
    }
}

impl fmt::Debug for PlaybackSession {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PlaybackSession")
            .field("video", &self.video)
            .finish_non_exhaustive()
    }
}

impl super::YouTubeClient {
    /// Request one page of an account collection, or the next page after `page_token`.
    ///
    /// # Errors
    /// Returns an error for authorization, transport or malformed responses.
    // spec: docs/specs/youtube-source.spec.md#collections
    pub fn collection(
        &self,
        token: &AccessToken,
        collection: Collection,
        page_token: Option<&str>,
    ) -> Result<VideoPage, SourceError> {
        if collection == Collection::Trending
            && let Some(cursor) = page_token.and_then(|v| v.strip_prefix("chart:"))
        {
            return Self::chart_page(token, Some(cursor));
        }
        let payload = page_token.map_or_else(
            || collection.browse(),
            |continuation| json!({ "continuation": continuation }),
        );
        let page = innertube(token, "browse", payload).map(|response| {
            if collection == Collection::Home {
                home_page(&response)
            } else {
                collection_page(&response)
            }
        });
        if collection == Collection::Trending
            && page_token.is_none()
            && (page.as_ref().is_ok_and(|page| page.videos.is_empty())
                || matches!(page, Err(SourceError::Http(400 | 404))))
        {
            return Self::chart_page(token, None);
        }
        page
    }

    /// Keep the public chart cursor distinct from a TV browse continuation.
    fn chart_page(token: &AccessToken, cursor: Option<&str>) -> Result<VideoPage, SourceError> {
        let mut page = Self::videos_page(token, cursor, ("chart", "mostPopular"))?;
        page.next_page_token = page.next_page_token.map(|value| format!("chart:{value}"));
        Ok(page)
    }

    /// Read whether the video is in the account's Watch later playlist.
    ///
    /// # Errors
    /// Returns an error when the request fails or the response omits Watch later.
    // spec: docs/specs/youtube-source.spec.md#watch-later-membership
    pub fn watch_later_contains(
        &self,
        token: &AccessToken,
        video: &VideoId,
    ) -> Result<bool, SourceError> {
        let payload = json!({ "videoIds": [video.as_str()] });
        watch_later_state(&innertube(token, "playlist/get_add_to_playlist", payload)?)
    }

    /// Add the video to Watch later when `saved`, otherwise remove it.
    ///
    /// # Errors
    /// Returns an error when the provider does not confirm the change.
    // spec: docs/specs/youtube-source.spec.md#watch-later-membership
    pub fn set_watch_later(
        &self,
        token: &AccessToken,
        video: &VideoId,
        saved: bool,
    ) -> Result<(), SourceError> {
        innertube(
            token,
            "browse/edit_playlist",
            playlist_edit(WATCH_LATER_PLAYLIST, video, saved),
        )
        .map(drop)
    }

    /// Read the account's rating of the video.
    ///
    /// # Errors
    /// Returns an error for authorization, transport or malformed responses.
    // spec: docs/specs/youtube-source.spec.md#ratings
    pub fn rating(&self, token: &AccessToken, video: &VideoId) -> Result<Rating, SourceError> {
        let response = innertube(token, "next", json!({ "videoId": video.as_str() }))?;
        Ok(like_status(&response))
    }

    /// Change the rating from the previously confirmed `previous` to `rating`.
    ///
    /// # Errors
    /// Returns an error when the provider does not confirm the change.
    // spec: docs/specs/youtube-source.spec.md#ratings
    pub fn set_rating(
        &self,
        token: &AccessToken,
        video: &VideoId,
        previous: Rating,
        rating: Rating,
    ) -> Result<(), SourceError> {
        let Some(endpoint) = rating_endpoint(previous, rating) else {
            return Ok(());
        };
        let payload = json!({ "target": { "videoId": video.as_str() } });
        innertube(token, endpoint, payload).map(drop)
    }

    /// Begin reporting watch history for one viewing of the video.
    ///
    /// # Errors
    /// Returns an error when the provider omits approved tracking addresses.
    // spec: docs/specs/youtube-source.spec.md#playback-history
    pub fn start_playback(
        &self,
        token: &AccessToken,
        video: &VideoId,
        nonce: PlaybackNonce,
    ) -> Result<PlaybackSession, SourceError> {
        let payload = json!({
            "videoId": video.as_str(),
            "contentCheckOk": true,
            "racyCheckOk": true,
        });
        let (playback_url, watchtime_url) = tracking_urls(&innertube(token, "player", payload)?)?;
        Ok(PlaybackSession {
            video: video.clone(),
            playback_url,
            watchtime_url,
            nonce,
            recorded: false,
            reported: None,
        })
    }

    /// Read the signed viewer’s recording session and optional resume point without reporting a view.
    /// Never pass authenticated media locations from this response to the player.
    /// spec: docs/specs/youtube-source.spec.md#playback-history
    ///
    /// # Errors
    /// Rejects unavailable recordings and unexpected tracking metadata.
    pub fn recording_history(
        token: &AccessToken,
        video: &VideoId,
        nonce: PlaybackNonce,
    ) -> Result<(PlaybackSession, Duration), SourceError> {
        let body = history_context(video, 20795).to_string();
        let response = perform(&Request {
            endpoint: &format!("{INNERTUBE_URL}player?prettyPrint=false"),
            body: Some(Body::Json(body.as_bytes())),
            bearer: Some(&token.bearer),
            page: token.page.as_deref(),
            user_agent: Some(HISTORY_AGENT),
            timeout: REQUEST_TIMEOUT,
            limit: INNERTUBE_LIMIT,
        })?;
        let player = decode_success(&response)?;
        let session = recording_session(video, nonce, &player)?;
        Ok((session, recording_start(&player).unwrap_or_default()))
    }

    /// Report the current position; the first report also creates the watch record.
    ///
    /// # Errors
    /// Returns an error when a report fails; the next report retries the unconfirmed span.
    // spec: docs/specs/youtube-source.spec.md#playback-history
    pub fn report_progress(
        &self,
        token: &AccessToken,
        session: &mut PlaybackSession,
        position: Duration,
        length: Duration,
    ) -> Result<(), SourceError> {
        let reports = progress_reports(session, position, length);
        let send = |address: &url::Url| {
            check_status(&perform(&Request {
                endpoint: address.as_str(),
                body: None,
                bearer: Some(&token.bearer),
                page: token.page.as_deref(),
                user_agent: Some(TV_USER_AGENT),
                timeout: REQUEST_TIMEOUT,
                limit: INNERTUBE_LIMIT,
            })?)
        };
        if let Some(record) = &reports.record {
            send(record)?;
            // A confirmed record is never created twice, even if watch time then fails.
            session.recorded = true;
        }
        send(&reports.watch_time)?;
        session.reported = Some(position.min(length));
        Ok(())
    }
}

/// POST one TV endpoint with the pinned client context and decode its JSON.
fn innertube(token: &AccessToken, path: &str, payload: Value) -> Result<Value, SourceError> {
    post_tv(token, path, &request_body(payload))
}

/// Send a TV request whose client context has already been assembled by the adapter.
fn post_tv(token: &AccessToken, path: &str, request: &Value) -> Result<Value, SourceError> {
    let body = serde_json::to_vec(request).map_err(|_| SourceError::InvalidResponse)?;
    let endpoint = format!("{INNERTUBE_URL}{path}?prettyPrint=false");
    let response = perform(&Request {
        endpoint: &endpoint,
        body: Some(Body::Json(&body)),
        bearer: Some(&token.bearer),
        page: token.page.as_deref(),
        user_agent: Some(TV_USER_AGENT),
        timeout: REQUEST_TIMEOUT,
        limit: INNERTUBE_LIMIT,
    })?;
    decode_success(&response)
}

/// Merge the endpoint payload with the TV client context.
fn request_body(payload: Value) -> Value {
    let mut body = match payload {
        Value::Object(fields) => fields,
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) | Value::Array(_) => {
            Map::new()
        }
    };
    let _ = body.insert(
        "context".into(),
        json!({ "client": { "clientName": TV_CLIENT_NAME, "clientVersion": TV_CLIENT_VERSION } }),
    ); // A payload never carries its own context.
    Value::Object(body)
}

/// Add or remove one video by ID, including on Watch later.
// spec: docs/specs/youtube-source.spec.md#playlist-and-channel-controls
fn playlist_edit(playlist: &str, video: &VideoId, saved: bool) -> Value {
    json!({ "playlistId": playlist, "actions": [playlist_action(video, saved)] })
}

/// Action fields shared by playlist requests and picker target checks.
// spec: docs/specs/youtube-source.spec.md#playlist-and-channel-controls
fn playlist_action(video: &VideoId, saved: bool) -> Value {
    if saved {
        json!({ "addedVideoId": video.as_str(), "action": "ACTION_ADD_VIDEO" })
    } else {
        json!({ "removedVideoId": video.as_str(), "action": "ACTION_REMOVE_VIDEO_BY_VIDEO_ID" })
    }
}

/// Endpoint that moves the rating from `previous` to `rating`, if any request is needed.
fn rating_endpoint(previous: Rating, rating: Rating) -> Option<&'static str> {
    match (previous, rating) {
        (Rating::Like, Rating::Like)
        | (Rating::Dislike, Rating::Dislike)
        | (Rating::Unrated, Rating::Unrated) => None,
        (Rating::Unrated | Rating::Dislike, Rating::Like) => Some("like/like"),
        (Rating::Unrated | Rating::Like, Rating::Dislike) => Some("like/dislike"),
        (Rating::Like, Rating::Unrated) => Some("like/removelike"),
        (Rating::Dislike, Rating::Unrated) => Some("like/removedislike"),
    }
}

/// Visit every object in document order; `visit` returns whether to descend into it.
fn walk<'a>(
    value: &'a Value,
    depth: usize,
    visit: &mut impl FnMut(&'a Map<String, Value>, usize) -> bool,
) {
    match value {
        Value::Object(fields) => {
            if visit(fields, depth) {
                for child in fields.values() {
                    walk(child, depth.saturating_add(1), visit);
                }
            }
        }
        Value::Array(items) => {
            for child in items {
                walk(child, depth.saturating_add(1), visit);
            }
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => {}
    }
}

/// Provider text from `simpleText`, `content` or joined `runs`.
fn text(value: Option<&Value>) -> Option<String> {
    let value = value?;
    if let Some(simple) = value
        .get("simpleText")
        .or_else(|| value.get("content"))
        .and_then(Value::as_str)
    {
        return Some(simple.to_owned()).filter(|text| !text.trim().is_empty());
    }
    let runs = value.get("runs")?.as_array()?;
    let joined = runs
        .iter()
        .filter_map(|run| run.get("text").and_then(Value::as_str))
        .collect::<String>();
    Some(joined).filter(|text| !text.trim().is_empty())
}

/// A page continuation held directly by one object.
fn own_continuation(fields: &Map<String, Value>) -> Option<String> {
    fields
        .get("nextContinuationData")
        .and_then(|data| data.get("continuation"))
        .or_else(|| {
            fields
                .get("continuationCommand")
                .and_then(|command| command.get("token"))
        })
        .and_then(Value::as_str)
        .filter(|token| !token.is_empty())
        .map(str::to_owned)
}

/// The continuation nearest the root; callers remove renderer-owned subtrees first.
fn shallowest_continuation(value: &Value) -> Option<String> {
    let mut best: Option<(usize, String)> = None;
    walk(value, 0, &mut |fields, depth| {
        if let Some(token) = own_continuation(fields)
            && best.as_ref().is_none_or(|(found, _)| depth < *found)
        {
            best = Some((depth, token));
        }
        true
    });
    best.map(|(_, token)| token)
}

/// Copy `value` without the subtrees under `skipped` keys.
fn without(value: &Value, skipped: &[&str]) -> Value {
    match value {
        Value::Object(fields) => Value::Object(
            fields
                .iter()
                .filter(|(key, _)| !skipped.contains(&key.as_str()))
                .map(|(key, child)| (key.clone(), without(child, skipped)))
                .collect(),
        ),
        Value::Array(items) => {
            Value::Array(items.iter().map(|item| without(item, skipped)).collect())
        }
        Value::Null | Value::Bool(_) | Value::Number(_) | Value::String(_) => value.clone(),
    }
}

/// Every object stored under `key`, in document order, without descending into matches.
fn renderers<'a>(value: &'a Value, key: &str) -> Vec<&'a Value> {
    let mut found = Vec::new();
    walk(value, 0, &mut |fields, _| match fields.get(key) {
        Some(renderer) => {
            found.push(renderer);
            false
        }
        None => true,
    });
    found
}

impl VideoPage {
    /// Remove previously displayed Home tiles while retaining the upstream cursor.
    // spec: docs/specs/youtube-source.spec.md#collections
    pub fn exclude_displayed(&mut self, displayed: &[Video]) {
        let ids: std::collections::HashSet<_> = displayed.iter().map(|video| &video.id).collect();
        self.videos.retain(|video| !ids.contains(&video.id));
    }
}

/// Read only the TV Home surface and its top-level continuation. Shelf menus, promotions
/// and horizontal pagination may also contain valid video IDs and browse tokens.
fn home_page(response: &Value) -> VideoPage {
    let page = home::parse(response);
    VideoPage {
        videos: page.rows.into_iter().flat_map(|row| row.videos).collect(),
        next_page_token: page.next_page_token,
    }
}

/// Map a browse or continuation response to the videos it lists.
fn collection_page(response: &Value) -> VideoPage {
    let videos = renderers(response, "tileRenderer")
        .into_iter()
        .filter_map(tile_video)
        .collect();
    let next_page_token = shallowest_continuation(&without(response, &["tileRenderer"]));
    VideoPage {
        videos,
        next_page_token,
    }
}

/// A playable video tile; channels, playlists and promotions yield `None`.
// spec: docs/specs/youtube-source.spec.md#video-tile-labels
fn tile_video(renderer: &Value) -> Option<Video> {
    let selected = renderer
        .pointer("/onSelectCommand/watchEndpoint/videoId")
        .and_then(Value::as_str);
    let raw_id = match renderer.get("contentType").and_then(Value::as_str) {
        Some(VIDEO_TILE) => selected.or_else(|| renderer.get("contentId").and_then(Value::as_str)),
        Some(_) => None,
        None => selected,
    }?;
    let id = VideoId::try_from(raw_id).ok()?;
    let metadata = renderer.pointer("/metadata/tileMetadataRenderer")?;
    let title = text(metadata.get("title"))?;
    let thumbnail_url = renderer
        .pointer("/header/tileHeaderRenderer/thumbnail/thumbnails")
        .and_then(Value::as_array)
        .and_then(|thumbnails| {
            thumbnails
                .iter()
                .rev()
                .filter_map(|thumbnail| thumbnail.get("url").and_then(Value::as_str))
                .map(absolute_url)
                .find(|url| approved_thumbnail(url))
        });
    let mut video = Video::new(id, title, thumbnail_url);
    let status = unique_overlay(renderer, "thumbnailOverlayTimeStatusRenderer");
    video.live = status
        .and_then(|value| value.get("style"))
        .and_then(Value::as_str)
        == Some("LIVE");
    if !video.live {
        video.duration = status.and_then(tile_duration);
        video.watched_percent = unique_overlay(renderer, "thumbnailOverlayResumePlaybackRenderer")
            .and_then(|value| value.get("percentDurationWatched"))
            .and_then(Value::as_u64)
            .and_then(|percent| u8::try_from(percent).ok())
            .filter(|percent| *percent <= 100);
    }
    if let Some((byline, details)) = tile_lines(metadata) {
        video.channel = tile_label(byline);
        if video.live {
            if let [audience] = details {
                video.views = line_text(audience).and_then(audience_label);
            }
        } else if let Some((views, published)) = recording_labels(details) {
            video.views = Some(views);
            video.published = published;
        }
    } else if !video.live {
        compact_labels(metadata, &mut video);
    }
    Some(video)
}

/// A compact TV recording puts all labels on one line, separated by spaces.
// spec: docs/specs/youtube-source.spec.md#video-tile-labels
fn compact_labels(metadata: &Value, video: &mut Video) {
    let Some([line]) = metadata
        .get("lines")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
    else {
        return;
    };
    let Some([owner, gap, icon, views, rest @ ..]) = line
        .pointer("/lineRenderer/items")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
    else {
        return;
    };
    let spacer = |item: &Value| {
        line_text(item)
            .and_then(|text| text.get("simpleText"))
            .and_then(Value::as_str)
            .is_some_and(|s| !s.is_empty() && s.chars().all(|c| matches!(c, ' ' | '\u{a0}')))
    };
    if !spacer(gap)
        || icon
            .pointer("/lineItemRenderer/icon/iconType")
            .and_then(Value::as_str)
            != Some("PLAY_ARROW_OUTLINED")
    {
        return;
    }
    video.channel = line_text(owner).and_then(tile_label);
    let age = match rest {
        [] => None,
        [space, age] if spacer(space) => line_text(age).and_then(accessible_number),
        _ => return,
    };
    if let Some(count) = line_text(views).and_then(accessible_number) {
        video.views = Some(count);
        video.published = age;
    }
}

/// Longest display label accepted from the provider.
const MAX_LABEL_BYTES: usize = 256;

/// Keep display labels bounded and single-line without rewriting the provider's locale.
// spec: docs/specs/youtube-source.spec.md#video-tile-labels
fn tile_label(value: &Value) -> Option<String> {
    let mut joined = String::new();
    let raw = match (value.get("simpleText"), value.get("runs")) {
        (Some(simple), None) => simple.as_str()?,
        (None, Some(runs)) => {
            for run in runs.as_array()? {
                let part = run.get("text")?.as_str()?;
                if joined.len().checked_add(part.len())? > MAX_LABEL_BYTES {
                    return None;
                }
                joined.push_str(part);
            }
            joined.as_str()
        }
        _ => return None,
    };
    plain_label(raw)
}

/// The label bounds shared by tile text and lockup rows.
// spec: docs/specs/youtube-source.spec.md#video-tile-labels
fn plain_label(raw: &str) -> Option<String> {
    let label = raw.trim();
    if label.is_empty()
        || raw.len() > MAX_LABEL_BYTES
        || raw.chars().any(|c| {
            c.is_control() || matches!(c, '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
    {
        return None;
    }
    Some(label.to_owned())
}

/// Isolate the channel and the detail slots shared by recordings and broadcasts.
// spec: docs/specs/youtube-source.spec.md#accepted-couplings
fn tile_lines(metadata: &Value) -> Option<(&Value, &[Value])> {
    let [owner, rest @ ..] = metadata.get("lines")?.as_array()?.as_slice() else {
        return None;
    };
    let [byline] = owner.pointer("/lineRenderer/items")?.as_array()?.as_slice() else {
        return None;
    };
    let mut items = match rest {
        [details] => details
            .pointer("/lineRenderer/items")
            .and_then(Value::as_array)
            .map_or(&[][..], Vec::as_slice),
        _ => &[],
    };
    while let [first, rest @ ..] = items
        && first.pointer("/lineItemRenderer/badge").is_some()
    {
        items = rest;
    }
    Some((line_text(byline)?, items))
}

/// Accessibility marks the numeric slot, but only display text belongs on the card.
fn accessible_number(count: &Value) -> Option<String> {
    if count
        .pointer("/accessibility/accessibilityData/label")?
        .as_str()?
        .trim()
        .is_empty()
    {
        return None;
    }
    numeric_label(count)
}

/// Require an accessible view count before assigning recording metadata.
// spec: docs/specs/youtube-source.spec.md#accepted-couplings
fn recording_labels(items: &[Value]) -> Option<(String, Option<String>)> {
    let (count, rest) = items.split_first()?;
    let views = accessible_number(line_text(count)?)?;
    let published = match rest {
        [] => None,
        [separator, age]
            if tile_label(line_text(separator)?)?.as_str() == "•"
                && line_text(age)?.get("accessibility").is_none() =>
        {
            numeric_label(line_text(age)?)
        }
        _ => return None,
    };
    Some((views, published))
}

/// A badge cannot double as a display label.
// spec: docs/specs/youtube-source.spec.md#video-tile-labels
fn line_text(item: &Value) -> Option<&Value> {
    let renderer = item.get("lineItemRenderer")?;
    if renderer.get("badge").is_some() {
        return None;
    }
    renderer.get("text")
}

/// Preserve localised counts split across runs on confirmed broadcasts.
// spec: docs/specs/youtube-source.spec.md#accepted-couplings
fn audience_label(value: &Value) -> Option<String> {
    tile_label(value).filter(|label| label.contains(char::is_numeric))
}

/// Exclude audience counters in runs and nonnumeric status messages.
// spec: docs/specs/youtube-source.spec.md#accepted-couplings
fn numeric_label(value: &Value) -> Option<String> {
    tile_label(value)
        .filter(|label| value.get("simpleText").is_some() && label.contains(char::is_numeric))
}

/// Accept independent clock and history markers, never conflicting duplicates.
// spec: docs/specs/youtube-source.spec.md#accepted-couplings
fn unique_overlay<'a>(renderer: &'a Value, name: &str) -> Option<&'a Value> {
    let mut statuses = renderer
        .pointer("/header/tileHeaderRenderer/thumbnailOverlays")?
        .as_array()?
        .iter()
        .filter_map(|overlay| overlay.get(name));
    let status = statuses.next()?;
    statuses.next().is_none().then_some(status)
}

/// Only the ordinary time overlay carries a recording clock.
// spec: docs/specs/youtube-source.spec.md#accepted-couplings
fn tile_duration(status: &Value) -> Option<String> {
    if status.get("style")? != "DEFAULT" {
        return None;
    }
    tile_label(status.get("text")?).filter(|clock| is_clock(clock))
}

/// A display clock: minutes and seconds with optional leading hours.
// spec: docs/specs/youtube-source.spec.md#accepted-couplings
fn is_clock(clock: &str) -> bool {
    let pair = |field: &str| matches!(field.as_bytes(), [b'0'..=b'5', b'0'..=b'9']);
    let Some((prefix, seconds)) = clock.rsplit_once(':') else {
        return false;
    };
    let leading = match prefix.split_once(':') {
        Some((hours, minutes)) if pair(minutes) => hours,
        Some(_) => return false,
        None => prefix,
    };
    pair(seconds) && !leading.is_empty() && leading.bytes().all(|b| b.is_ascii_digit())
}

/// Resolve the provider's scheme-relative asset addresses to HTTPS.
fn absolute_url(url: &str) -> String {
    url.strip_prefix("//")
        .map_or_else(|| url.to_owned(), |rest| format!("https://{rest}"))
}

/// The video's rating from the shallowest `likeStatus`; unknown values are unrated.
fn like_status(response: &Value) -> Rating {
    let mut best: Option<(usize, &str)> = None;
    walk(response, 0, &mut |fields, depth| {
        if let Some(status) = fields.get("likeStatus").and_then(Value::as_str)
            && best.is_none_or(|(found, _)| depth < found)
        {
            best = Some((depth, status));
        }
        true
    });
    match best.map(|(_, status)| status) {
        Some("LIKE") => Rating::Like,
        Some("DISLIKE") => Rating::Dislike,
        Some(_) | None => Rating::Unrated,
    }
}

/// Watch later's selected state among the account's add-to-playlist options.
fn watch_later_state(response: &Value) -> Result<bool, SourceError> {
    let option = renderers(response, "playlistAddToOptionRenderer")
        .into_iter()
        .find(|option| {
            option.get("playlistId").and_then(Value::as_str) == Some(WATCH_LATER_PLAYLIST)
        })
        .ok_or(SourceError::InvalidResponse)?;
    membership(option)
}

/// A single video has no partial membership.
// spec: docs/specs/youtube-source.spec.md#playlist-and-channel-controls
fn membership(option: &Value) -> Result<bool, SourceError> {
    match option.get("containsSelectedVideos").and_then(Value::as_str) {
        Some("ALL") => Ok(true),
        Some("NONE") => Ok(false),
        Some(_) | None => Err(SourceError::InvalidResponse),
    }
}

/// The signed living-room history client has a separate player contract from browse.
/// spec: docs/specs/youtube-source.spec.md#playback-history
pub(crate) const HISTORY_AGENT: &str =
    "Mozilla/5.0 (DirectFB; Linux x86_64) Cobalt/4.13031-qa (unlike Gecko) Starboard/1";

/// Pin the timestamp with the player version. No script execution is needed.
/// spec: docs/specs/youtube-source.spec.md#playback-history
pub(crate) fn history_context(video: &VideoId, timestamp: u32) -> Value {
    json!({
        "context":{"client":{"clientName":TV_CLIENT_NAME,"clientVersion":"5.20260901"}},
        "videoId":video.as_str(),
        "playbackContext":{
            "devicePlaybackCapabilities":{"supportsVp9Encoding":true,"supportXhr":false},
            "contentPlaybackContext":{"html5Preference":"HTML5_PREF_WANTS","signatureTimestamp":timestamp}
        }
    })
}

/// The provider supplies a rewind margin. Do not subtract a second one.
/// spec: docs/specs/youtube-source.spec.md#playback-history
pub(crate) fn recording_start(player: &Value) -> Option<Duration> {
    let duration = player
        .pointer("/videoDetails/lengthSeconds")?
        .as_str()?
        .parse::<u32>()
        .ok()?;
    let start = player
        .pointer("/playerConfig/playbackStartConfig/startSeconds")?
        .as_u64()?;
    (start < u64::from(duration)).then_some(Duration::from_secs(start))
}

/// Refuse a mismatched or ambiguous video before sending authorized statistics.
/// spec: docs/specs/youtube-source.spec.md#playback-history
pub(crate) fn recording_session(
    video: &VideoId,
    nonce: PlaybackNonce,
    response: &Value,
) -> Result<PlaybackSession, SourceError> {
    if response
        .pointer("/videoDetails/videoId")
        .and_then(Value::as_str)
        != Some(video.as_str())
        || response
            .pointer("/playabilityStatus/status")
            .and_then(Value::as_str)
            != Some("OK")
        || !crate::streams::allowed(response)
    {
        return Err(SourceError::InvalidResponse);
    }
    let (mut playback_url, mut watchtime_url) = tracking_urls(response)?;
    for url in [&mut playback_url, &mut watchtime_url] {
        if !url
            .query_pairs()
            .filter(|(key, _)| key == "docid")
            .map(|(_, value)| value)
            .eq([video.as_str()])
        {
            return Err(SourceError::InvalidResponse);
        }
        let fields = url
            .query_pairs()
            .filter(|(key, _)| matches!(key.as_ref(), "ei" | "vm" | "of"))
            .map(|(key, value)| (key.into_owned(), value.into_owned()))
            .collect::<Vec<_>>();
        url.set_host(Some("www.youtube.com"))
            .map_err(|_| SourceError::InvalidResponse)?;
        let _ = url
            .query_pairs_mut()
            .clear()
            .append_pair("ns", "yt")
            .extend_pairs(fields);
    }
    Ok(PlaybackSession {
        video: video.clone(),
        playback_url,
        watchtime_url,
        nonce,
        recorded: false,
        reported: None,
    })
}

/// Approved watch-record and watch-time addresses from a player response.
fn tracking_urls(response: &Value) -> Result<(url::Url, url::Url), SourceError> {
    let address = |pointer: &str, path: &str| {
        response
            .pointer(pointer)
            .and_then(Value::as_str)
            .and_then(|value| url::Url::parse(&absolute_url(value)).ok())
            .filter(|url| approved_tracking(url, path))
            .ok_or(SourceError::InvalidResponse)
    };
    Ok((
        address(
            "/playbackTracking/videostatsPlaybackUrl/baseUrl",
            "/api/stats/playback",
        )?,
        address(
            "/playbackTracking/videostatsWatchtimeUrl/baseUrl",
            "/api/stats/watchtime",
        )?,
    ))
}

/// Accept only the provider's statistics hosts and the expected path.
fn approved_tracking(url: &url::Url, path: &str) -> bool {
    url.scheme() == "https"
        && matches!(url.host_str(), Some("www.youtube.com" | "s.youtube.com"))
        && url.port().is_none()
        && url.username().is_empty()
        && url.password().is_none()
        && url.fragment().is_none()
        && url.path() == path
}

/// Build one progress report: the watch record until confirmed, then the watch-time span.
fn progress_reports(
    session: &PlaybackSession,
    position: Duration,
    length: Duration,
) -> ProgressReports {
    let position = position.min(length);
    let start = session.reported.unwrap_or(position);
    let length = seconds(length);
    let current = seconds(position);
    let record = (!session.recorded).then(|| {
        with_params(
            &session.playback_url,
            &[
                ("ver", "2"),
                ("cpn", &session.nonce.0),
                ("docid", session.video.as_str()),
                ("cmt", &current),
                ("len", &length),
            ],
        )
    });
    let watch_time = with_params(
        &session.watchtime_url,
        &[
            ("ver", "2"),
            ("cpn", &session.nonce.0),
            ("docid", session.video.as_str()),
            ("st", &seconds(start)),
            ("et", &current),
            ("cmt", &current),
            ("len", &length),
        ],
    );
    ProgressReports { record, watch_time }
}

/// Addresses for one progress report.
struct ProgressReports {
    /// Creates the watch record; present until the provider confirms one.
    record: Option<url::Url>,
    /// Extends watch time from the last confirmed position.
    watch_time: url::Url,
}

/// Seconds with millisecond precision, as the provider's statistics expect.
fn seconds(duration: Duration) -> String {
    format!("{}.{:03}", duration.as_secs(), duration.subsec_millis())
}

/// Replace the given query parameters, keeping the provider's other parameters.
fn with_params(base: &url::Url, params: &[(&str, &str)]) -> url::Url {
    let mut url = base.clone();
    let kept = base
        .query_pairs()
        .filter(|(key, _)| params.iter().all(|(replaced, _)| key != replaced))
        .map(|(key, value)| (key.into_owned(), value.into_owned()))
        .collect::<Vec<_>>();
    {
        let mut query = url.query_pairs_mut();
        let _ = query.clear().extend_pairs(kept).extend_pairs(params); // Pairs are written in place.
    }
    url
}

#[cfg(test)]
mod tests {
    //! Provider fixtures follow the shapes `SmartTube` parses at `MediaServiceCore` 04c8dff.
    use super::{
        Collection, CommentPage, Comments, PlaybackNonce, PlaybackSession, Rating, VIDEO_TILE,
        VideoId, WATCH_LATER_PLAYLIST, collection_page, comments, home_page, like_status,
        playlist_edit, progress_reports, rating_endpoint, request_body, tracking_urls,
        watch_later_state,
    };
    use crate::{SourceError, bearer_host};
    use serde_json::{Value, json};
    use std::time::Duration;

    /// Parse a fixture, failing loudly when it is malformed.
    fn fixture(source: &str) -> Value {
        serde_json::from_str(source).unwrap_or_else(|error| panic!("invalid fixture: {error}"))
    }

    /// An identifier must be a bare `YouTube` id before it reaches a URL or body.
    #[test]
    fn accepts_only_bare_video_ids() {
        assert_eq!(
            VideoId::try_from("dQw4w9WgXcQ").map(|id| id.to_string()),
            Ok("dQw4w9WgXcQ".into())
        );
        for invalid in ["", "x&v=y", "a b", "id\"}"] {
            assert_eq!(VideoId::try_from(invalid), Err(SourceError::InvalidVideoId));
        }
    }

    /// Each collection browses its pinned target, and requests carry the TV context.
    #[test]
    fn builds_collection_requests() {
        assert_eq!(Collection::Home.browse(), json!({"browseId": "default"}));
        let body = request_body(Collection::WatchLater.browse());
        assert_eq!(body["browseId"], "FEmy_youtube");
        assert_eq!(body["params"], "cAc%3D");
        assert_eq!(body["context"]["client"]["clientName"], "TVHTML5");
        assert_eq!(
            request_body(Collection::History.browse())["browseId"],
            "FEhistory"
        );
        assert_eq!(
            request_body(Collection::Trending.browse())["browseId"],
            "FEtrending"
        );
    }

    /// Video tiles keep provider order; other tiles and invalid ids are dropped.
    #[test]
    fn maps_collection_tiles() {
        let page = collection_page(&fixture(include_str!("../tests/fixtures/history.json")));
        let videos = page
            .videos
            .iter()
            .map(|video| {
                (
                    video.id.as_str(),
                    video.title.as_str(),
                    video.thumbnail_url.as_deref(),
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(
            videos,
            vec![
                (
                    "first_id",
                    "First",
                    Some("https://i.ytimg.com/vi/first_id/hqdefault.jpg")
                ),
                ("second-id", "Second part", None),
            ]
        );
        assert_eq!(page.next_page_token.as_deref(), Some("grid-next"));
        for video in page.videos {
            assert_eq!(video.channel, None);
            assert_eq!(video.views, None);
            assert_eq!(video.published, None);
            assert_eq!(video.duration, None);
        }
    }

    /// Keep localized labels separate from badges, accessible prose and resume status.
    // spec: docs/specs/youtube-source.spec.md#video-tile-labels
    #[test]
    fn maps_tile_labels_in_provider_locale() {
        let mut tile = fixture(include_str!("../tests/fixtures/tile.json"));
        let page = collection_page(&tile);
        let [video] = page.videos.as_slice() else {
            panic!("one fixture video")
        };
        assert_eq!(video.channel.as_deref(), Some("Les pêches 🍑"));
        assert_eq!(video.views.as_deref(), Some("18\u{a0}k vues"));
        assert_eq!(video.published.as_deref(), Some("il y a 3 jours"));
        assert_eq!(video.duration.as_deref(), Some("1:04:23"));
        assert_eq!(video.watched_percent, Some(48));
        assert!(!video.live);

        let details = &mut tile["tileRenderer"]["metadata"]["tileMetadataRenderer"]["lines"][1]["lineRenderer"]
            ["items"];
        *details = json!([details[1]]);
        tile["tileRenderer"]["header"]["tileHeaderRenderer"]["thumbnailOverlays"][1]["thumbnailOverlayTimeStatusRenderer"]
            ["text"] = json!({"simpleText":"4:23"});
        let page = collection_page(&tile);
        let [video] = page.videos.as_slice() else {
            panic!("one history video")
        };
        assert_eq!(video.views.as_deref(), Some("18\u{a0}k vues"));
        assert_eq!(video.published, None);
        assert_eq!(video.duration.as_deref(), Some("4:23"));
    }

    /// Display history never overrides the broadcast state or accepts bad percentages.
    #[test]
    fn distinguishes_live_tiles_from_recording_progress() {
        let mut tile = fixture(include_str!("../tests/fixtures/tile.json"));
        for value in [json!(-1), json!(101), json!("48"), json!(4.5)] {
            tile["tileRenderer"]["header"]["tileHeaderRenderer"]["thumbnailOverlays"][0]["thumbnailOverlayResumePlaybackRenderer"]
                ["percentDurationWatched"] = value;
            let page = collection_page(&tile);
            assert_eq!(
                page.videos.first().and_then(|video| video.watched_percent),
                None
            );
        }
        let mut live = fixture(include_str!("../tests/fixtures/tile.json"));
        live["tileRenderer"]["header"]["tileHeaderRenderer"]["thumbnailOverlays"][1]["thumbnailOverlayTimeStatusRenderer"]
            ["style"] = json!("LIVE");
        let page = collection_page(&live);
        let [video] = page.videos.as_slice() else {
            panic!("one live fixture")
        };
        assert!(video.live);
        assert_eq!(video.views, None);
        assert_eq!(video.watched_percent, None);
        assert_eq!(video.duration, None);
    }

    /// Only confirmed live tiles accept the provider's split audience label.
    // spec: docs/specs/youtube-source.spec.md#accepted-couplings
    #[test]
    fn live_audience_preserves_runs_and_rejects_unsafe_labels() {
        let mut tile = fixture(include_str!("../tests/fixtures/tile.json"));
        let renderer = &mut tile["tileRenderer"];
        renderer["header"]["tileHeaderRenderer"]["thumbnailOverlays"][1]["thumbnailOverlayTimeStatusRenderer"]
            ["style"] = json!("LIVE");
        for (label, expected) in [
            (
                json!({"runs":[{"text":"31"},{"text":" watching"}]}),
                Some("31 watching"),
            ),
            (
                json!({"simpleText":"1,2 k spectateurs"}),
                Some("1,2 k spectateurs"),
            ),
            (json!({"runs":[{"text":"31\nwatching"}]}), None),
            (json!({"simpleText":"Live"}), None),
        ] {
            tile["tileRenderer"]["metadata"]["tileMetadataRenderer"]["lines"][1]["lineRenderer"]
                ["items"] = json!([{"lineItemRenderer":{"text":label}}]);
            let page = collection_page(&tile);
            let [video] = page.videos.as_slice() else {
                panic!("one live tile")
            };
            assert_eq!(video.channel.as_deref(), Some("Les pêches 🍑"));
            assert_eq!(video.views.as_deref(), expected);
            assert_eq!(video.published, None);
        }
    }

    /// Signed TV recommendations and History can use one compact recording line.
    // spec: docs/specs/youtube-source.spec.md#video-tile-labels
    #[test]
    fn compact_recordings_supply_credits_without_watch_requests() {
        let mut tile = fixture(include_str!("../tests/fixtures/tile.json"));
        let label = |value: &str| {
            json!({"lineItemRenderer":{"text":{"simpleText":value,
            "accessibility":{"accessibilityData":{"label":"spoken"}}}}})
        };
        let gap = json!({"lineItemRenderer":{"text":{"simpleText":"   "}}});
        let icon = json!({"lineItemRenderer":{"icon":{"iconType":"PLAY_ARROW_OUTLINED"}}});
        let owner = json!({"lineItemRenderer":{"text":{"simpleText":"Studio"}}});
        for (items, channel, views, age) in [
            (
                json!([owner, gap, icon, label("1M"), gap, label("3mo ago")]),
                Some("Studio"),
                Some("1M"),
                Some("3mo ago"),
            ),
            (
                json!([owner, gap, icon, label("1M")]),
                Some("Studio"),
                Some("1M"),
                None,
            ),
            (
                json!([owner, gap, icon, label("unknown"), gap, label("3mo ago")]),
                Some("Studio"),
                None,
                None,
            ),
            (json!([owner, gap, gap, label("1M")]), None, None, None),
        ] {
            tile["tileRenderer"]["metadata"]["tileMetadataRenderer"]["lines"] =
                json!([{"lineRenderer":{"items":items}}]);
            let video = &collection_page(&tile).videos[0];
            assert_eq!(video.channel.as_deref(), channel);
            assert_eq!(video.views.as_deref(), views);
            assert_eq!(video.published.as_deref(), age);
        }
    }

    /// Search may prefix the count with several badges. History may omit details.
    // spec: docs/specs/youtube-source.spec.md#video-tile-labels
    #[test]
    fn recording_channel_is_independent_of_the_count() {
        let mut tile = fixture(include_str!("../tests/fixtures/tile.json"));
        let lines = &mut tile["tileRenderer"]["metadata"]["tileMetadataRenderer"]["lines"];
        let items = lines[1]["lineRenderer"]["items"]
            .as_array_mut()
            .expect("items");
        items.insert(0, items[0].clone());
        let video = &collection_page(&tile).videos[0];
        assert_eq!(video.published.as_deref(), Some("il y a 3 jours"));
        let lines = &mut tile["tileRenderer"]["metadata"]["tileMetadataRenderer"]["lines"];
        *lines = json!([lines[0]]);
        let video = &collection_page(&tile).videos[0];
        assert_eq!(video.channel.as_deref(), Some("Les pêches 🍑"));
        assert_eq!(video.views, None);
        assert_eq!(video.published, None);
    }

    /// Unknown layouts must not shift a badge or audience count into a display field.
    // spec: docs/specs/youtube-source.spec.md#video-tile-labels
    #[test]
    fn keeps_video_without_ambiguous_or_unsafe_tile_labels() {
        for (style, clock) in [
            ("DEFAULT", "1:60"),
            ("DEFAULT", "LIVE"),
            ("DEFAULT", "1:7:12"),
        ] {
            let mut tile = fixture(include_str!("../tests/fixtures/tile.json"));
            let renderer = &mut tile["tileRenderer"];
            renderer["header"]["tileHeaderRenderer"]["thumbnailOverlays"][1]["thumbnailOverlayTimeStatusRenderer"] =
                json!({"style":style,"text":{"simpleText":clock}});
            renderer["metadata"]["tileMetadataRenderer"]["lines"][1]["lineRenderer"]["items"] = json!([
                {"lineItemRenderer":{"text":{"runs":[{"text":"13 watching"}],"accessibility":{"accessibilityData":{"label":"13 watching"}}}}}
            ]);
            let page = collection_page(&tile);
            let [video] = page.videos.as_slice() else {
                panic!("one live video")
            };
            assert_eq!(video.channel.as_deref(), Some("Les pêches 🍑"));
            assert_eq!(video.views, None);
            assert_eq!(video.published, None);
            assert_eq!(video.duration, None);
        }
        for label in [
            " ".into(),
            "a\nb".into(),
            "X\u{202e}abc".into(),
            "a".repeat(257),
        ] {
            let mut tile = fixture(include_str!("../tests/fixtures/tile.json"));
            tile["tileRenderer"]["metadata"]["tileMetadataRenderer"]["lines"][0]["lineRenderer"]
                ["items"][0]["lineItemRenderer"]["text"] = json!({"simpleText":label});
            let page = collection_page(&tile);
            let [video] = page.videos.as_slice() else {
                panic!("one video")
            };
            assert_eq!(video.channel, None);
            assert_eq!(video.views.as_deref(), Some("18\u{a0}k vues"));
        }
    }

    /// Home exposes ordinary shelf videos and follows only the feed's own continuation.
    #[test]
    fn home_ignores_promo_shelves_and_shelf_cursors() {
        let video = |id| {
            json!({ "tileRenderer": {
            "contentType": VIDEO_TILE, "contentId": id,
            "metadata": { "tileMetadataRenderer": { "title": { "simpleText": id } } }
        } })
        };
        let shelf = |id| {
            json!({"content": {"horizontalListRenderer": {
                "items": [video(id)],
                "continuations": [{"nextContinuationData": {"continuation": "shelf-only"}}]
            }}})
        };
        let rows = json!({"contents": [
            {"shelfRenderer": shelf("first")},
            {"promoShelfRenderer": shelf("sponsored")},
            {"shelfRenderer": shelf("first")},
            {"shelfRenderer": shelf("second")}
        ]});
        let page = home_page(&json!({"contents": {"tvBrowseRenderer": {"content": {
            "tvSurfaceContentRenderer": {"content": {"sectionListRenderer": rows}}
        }}}}));
        assert_eq!(
            page.videos
                .iter()
                .map(|v| v.id.as_str())
                .collect::<Vec<_>>(),
            ["first", "second"]
        );
        assert_eq!(page.next_page_token, None);
        let previous = page.videos;
        let mut page = home_page(
            &json!({"continuationContents": {"sectionListContinuation": {
                "contents": [{"shelfRenderer": shelf("second")}, {"shelfRenderer": shelf("third")}],
                "continuations": [{"nextContinuationData": {"continuation": "more-rows"}}]
            }}}),
        );
        page.videos[1].title.clone_from(&previous[0].title);
        page.exclude_displayed(&previous);
        assert_eq!(page.videos.len(), 1);
        assert_eq!(page.videos[0].id.as_str(), "third");
        page.exclude_displayed(&page.videos.clone());
        assert_eq!(page.videos.len(), 0);
        assert_eq!(page.next_page_token.as_deref(), Some("more-rows"));
    }

    /// A continuation page reads its grid continuation and ends without one.
    #[test]
    fn maps_collection_continuation() {
        let page = collection_page(&fixture(include_str!(
            "../tests/fixtures/history-continuation.json"
        )));
        assert_eq!(page.videos.len(), 1);
        assert_eq!(page.next_page_token, None);
    }

    /// The selected rating is read from likeStatus; unknown values are unrated.
    #[test]
    fn reads_like_status() {
        let next = |status: &str| json!({ "contents": { "videoMetadataRenderer": { "likeStatus": status } } });
        assert_eq!(like_status(&next("LIKE")), Rating::Like);
        assert_eq!(like_status(&next("DISLIKE")), Rating::Dislike);
        assert_eq!(like_status(&next("INDIFFERENT")), Rating::Unrated);
        assert_eq!(like_status(&next("SOMETHING_NEW")), Rating::Unrated);
        assert_eq!(like_status(&json!({})), Rating::Unrated);
    }

    /// Clearing uses the endpoint that matches the previous rating; no change sends nothing.
    #[test]
    fn chooses_rating_endpoint() {
        assert_eq!(
            rating_endpoint(Rating::Unrated, Rating::Like),
            Some("like/like")
        );
        assert_eq!(
            rating_endpoint(Rating::Like, Rating::Dislike),
            Some("like/dislike")
        );
        assert_eq!(
            rating_endpoint(Rating::Like, Rating::Unrated),
            Some("like/removelike")
        );
        assert_eq!(
            rating_endpoint(Rating::Dislike, Rating::Unrated),
            Some("like/removedislike")
        );
        assert_eq!(rating_endpoint(Rating::Unrated, Rating::Unrated), None);
        assert_eq!(rating_endpoint(Rating::Like, Rating::Like), None);
    }

    /// Watch later membership comes from the WL option; edits target WL.
    #[test]
    fn reads_and_edits_watch_later() {
        let options = |state: &str| {
            json!({ "contents": [{ "addToPlaylistRenderer": { "playlists": [
                { "playlistAddToOptionRenderer": { "playlistId": "PLother", "containsSelectedVideos": "ALL" } },
                { "playlistAddToOptionRenderer": { "playlistId": "WL", "containsSelectedVideos": state } }
            ] } }] })
        };
        assert_eq!(watch_later_state(&options("ALL")), Ok(true));
        assert_eq!(watch_later_state(&options("NONE")), Ok(false));
        assert_eq!(
            watch_later_state(&options("SOME")),
            Err(SourceError::InvalidResponse)
        );
        assert_eq!(
            watch_later_state(&json!({})),
            Err(SourceError::InvalidResponse)
        );
        let id = VideoId::try_from("abc").unwrap_or_else(|_| panic!("valid id"));
        assert_eq!(
            playlist_edit(WATCH_LATER_PLAYLIST, &id, true),
            json!({ "playlistId": "WL", "actions": [{ "addedVideoId": "abc", "action": "ACTION_ADD_VIDEO" }] })
        );
        assert_eq!(
            playlist_edit(WATCH_LATER_PLAYLIST, &id, false)["actions"][0]["action"],
            "ACTION_REMOVE_VIDEO_BY_VIDEO_ID"
        );
    }

    /// The comments panel gives the first token; its absence means disabled.
    #[test]
    fn finds_comments_panel() {
        let next = fixture(include_str!("../tests/fixtures/next.json"));
        assert_eq!(
            comments::comments_token(&next),
            Ok(Some("top-comments".into()))
        );
        assert_eq!(like_status(&next), Rating::Like);
        assert_eq!(
            comments::comments_token(&json!({ "engagementPanels": [] })),
            Ok(None)
        );
        assert_ne!(
            Comments::Disabled,
            Comments::Page(CommentPage {
                comments: Vec::new(),
                next_page_token: None,
            })
        );
    }

    /// Tracking addresses must be the provider's statistics endpoints.
    #[test]
    fn approves_tracking_urls() {
        let player = |playback: &str, watchtime: &str| {
            json!({ "playbackTracking": {
                "videostatsPlaybackUrl": { "baseUrl": playback },
                "videostatsWatchtimeUrl": { "baseUrl": watchtime }
            } })
        };
        assert!(
            tracking_urls(&player(
                "https://s.youtube.com/api/stats/playback?ei=e&of=o",
                "https://s.youtube.com/api/stats/watchtime?ei=e&of=o"
            ))
            .is_ok()
        );
        for (playback, watchtime) in [
            (
                "http://s.youtube.com/api/stats/playback",
                "https://s.youtube.com/api/stats/watchtime",
            ),
            (
                "https://evil.invalid/api/stats/playback",
                "https://s.youtube.com/api/stats/watchtime",
            ),
            (
                "https://s.youtube.com/api/stats/watchtime",
                "https://s.youtube.com/api/stats/watchtime",
            ),
            (
                "https://s.youtube.com@evil.invalid/api/stats/playback",
                "https://s.youtube.com/api/stats/watchtime",
            ),
        ] {
            assert_eq!(
                tracking_urls(&player(playback, watchtime)),
                Err(SourceError::InvalidResponse)
            );
        }
        assert_eq!(tracking_urls(&json!({})), Err(SourceError::InvalidResponse));
    }

    /// spec: docs/specs/youtube-source.spec.md#playback-history
    #[test]
    fn signed_history_binds_both_addresses_to_the_playing_video() {
        let video = VideoId::try_from("abc").unwrap();
        let context = super::history_context(&video, 20795);
        assert_eq!(context["videoId"], "abc");
        assert_eq!(
            context["playbackContext"]["contentPlaybackContext"]["signatureTimestamp"],
            20795
        );
        let check = |query: &str, id: &str, status: &str, ads: Value| {
            super::recording_session(
                &video,
                PlaybackNonce::from_seed([1; 12]),
                &json!({
                    "videoDetails":{"videoId":id},
                    "playabilityStatus":{"status":status},
                    "adPlacements":ads,
                    "playbackTracking":{
                        "videostatsPlaybackUrl":{"baseUrl":"https://s.youtube.com/api/stats/playback?docid=abc"},
                        "videostatsWatchtimeUrl":{"baseUrl":format!("https://s.youtube.com/api/stats/watchtime?{query}")}
                    }
                }),
            )
        };
        let query = "ei=e&docid=abc&unused=extra";
        let session = check(query, "abc", "OK", Value::Null).unwrap();
        assert!(check(query, "other", "OK", Value::Null).is_err());
        assert!(check(query, "abc", "UNPLAYABLE", Value::Null).is_err());
        assert!(check(query, "abc", "OK", json!([{}])).is_err());
        assert_eq!(
            session.watchtime_url.as_str(),
            "https://www.youtube.com/api/stats/watchtime?ns=yt&ei=e"
        );
        for bad in [
            "docid=wrong",
            "docid=abc&docid=abc",
            "other=abc",
            "docid=abc#junk",
        ] {
            assert!(check(bad, "abc", "OK", Value::Null).is_err());
        }
    }

    /// Provider resume points are seconds, never percentages or an unchecked end seek.
    #[test]
    fn recording_resume() {
        let read = |start: Value| {
            super::recording_start(&json!({
                "videoDetails":{"lengthSeconds":"2901"},
                "playerConfig":{"playbackStartConfig":{"startSeconds":start}}
            }))
        };
        assert_eq!(read(json!(908)), Some(Duration::from_secs(908)));
        for invalid in [
            json!(-1),
            json!(2901),
            json!(u64::MAX),
            json!(2.3),
            Value::Null,
        ] {
            assert_eq!(read(invalid), None);
        }
        assert_eq!(super::recording_start(&json!({})), None);
    }

    /// The first report creates the record; later reports span from the previous position.
    #[test]
    fn builds_progress_reports() {
        let (playback_url, watchtime_url) = tracking_urls(&json!({ "playbackTracking": {
            "videostatsPlaybackUrl": { "baseUrl": "https://s.youtube.com/api/stats/playback?ei=e&cpn=stale" },
            "videostatsWatchtimeUrl": { "baseUrl": "https://s.youtube.com/api/stats/watchtime?ei=e" }
        } }))
        .unwrap_or_else(|error| panic!("approved fixture: {error}"));
        let mut session = PlaybackSession {
            video: VideoId::try_from("abc").unwrap_or_else(|_| panic!("valid id")),
            playback_url,
            watchtime_url,
            nonce: PlaybackNonce::from_seed([0; 12]),
            recorded: false,
            reported: None,
        };
        let length = Duration::from_secs(600);
        let first = progress_reports(&session, Duration::from_millis(1500), length);
        assert_eq!(
            first.record.as_ref().map(url::Url::as_str),
            Some(
                "https://s.youtube.com/api/stats/playback?ei=e&ver=2&cpn=AAAAAAAAAAAAAAAA&docid=abc&cmt=1.500&len=600.000"
            )
        );
        session.recorded = true;
        let retried = progress_reports(&session, Duration::from_millis(1500), length);
        assert!(
            retried.record.is_none(),
            "progress: a confirmed record must not be recreated"
        );
        session.reported = Some(Duration::from_millis(1500));
        let later = progress_reports(&session, Duration::from_secs(700), length);
        assert!(later.record.is_none());
        assert_eq!(
            later.watch_time.as_str(),
            "https://s.youtube.com/api/stats/watchtime?ei=e&ver=2&cpn=AAAAAAAAAAAAAAAA&docid=abc&st=1.500&et=600.000&cmt=600.000&len=600.000"
        );
        assert!(!format!("{session:?}").contains("ei=e"));
    }

    /// The nonce is sixteen URL-safe characters derived only from the seed.
    #[test]
    fn encodes_playback_nonce() {
        assert_eq!(PlaybackNonce::from_seed([0xff; 12]).0, "________________");
        assert_eq!(
            PlaybackNonce::from_seed(*b"yaai.os-seed").0,
            "eWFhaS5vcy1zZWVk"
        );
        assert!(!format!("{:?}", PlaybackNonce::from_seed([1; 12])).contains("AQEB"));
    }

    /// The bearer token never leaves the account hosts.
    #[test]
    fn restricts_bearer_hosts() {
        for allowed in [
            "https://www.googleapis.com/youtube/v3/videos",
            "https://www.youtube.com/youtubei/v1/browse",
            "https://s.youtube.com/api/stats/watchtime",
        ] {
            assert!(bearer_host(allowed), "{allowed}");
        }
        for refused in [
            "https://i.ytimg.com/vi/x/hqdefault.jpg",
            "https://www.youtube.com.evil.invalid/",
            "https://user@www.youtube.com/",
            "https://www.youtube.com:8443/",
            "http://www.youtube.com/",
        ] {
            assert!(!bearer_host(refused), "{refused}");
        }
    }
}
