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

mod feeds;

/// Base of the TV client endpoints.
const INNERTUBE_URL: &str = "https://www.youtube.com/youtubei/v1/";
/// TV client name the endpoints answer with tile layouts.
const TV_CLIENT_NAME: &str = "TVHTML5";
/// TV client version pinned from `SmartTube`'s `CLIENTS.TV` at `MediaServiceCore` 04c8dff.
const TV_CLIENT_VERSION: &str = "7.20260901.15.00";
/// TV user agent pinned from `SmartTube`'s `USER_AGENT_TV` at `MediaServiceCore` 04c8dff.
const TV_USER_AGENT: &str = "Mozilla/5.0 (Linux armeabi-v7a; Android 7.1.2; Fire OS 6.0) Cobalt/22.lts.3.306369-gold (unlike Gecko) v8/8.8.278.8-jit gles Starboard/13, Amazon_ATV_mediatek8695_2019/NS6294 (Amazon, AFTMM, Wireless) com.amazon.firetv.youtube/22.3.r2.v66.0";
/// TV browse and player responses carry layout and format data well beyond the Data API.
const INNERTUBE_LIMIT: usize = 4 * 1024 * 1024;
/// Account Watch later playlist.
const WATCH_LATER_PLAYLIST: &str = "WL";
/// Identifier of the watch-next comments panel.
const COMMENTS_PANEL: &str = "comment-item-section";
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

/// A provider comment identifier.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct CommentId(String);

impl CommentId {
    /// The provider's opaque identifier.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// One top-level comment on a video.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Comment {
    /// Provider identifier, stable across pages.
    pub id: CommentId,
    /// Author's display name, when the provider supplies one.
    pub author: Option<String>,
    /// Comment text as the provider renders it.
    pub text: String,
    /// Provider-localised age label, such as "2 days ago".
    pub published: Option<String>,
}

/// One page of comments in provider order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommentPage {
    /// Comments on this page.
    pub comments: Vec<Comment>,
    /// Opaque token for the next page, if one exists.
    pub next_page_token: Option<String>,
}

/// First comments request: disabled comments are distinct from a failed request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Comments {
    /// The video has no comments panel.
    Disabled,
    /// The first page of top comments.
    Page(CommentPage),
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
            watch_later_edit(video, saved),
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

    /// Request the first page of top comments, or learn that comments are disabled.
    /// Makes two requests: watch-next for the comments panel, then its first page.
    ///
    /// # Errors
    /// Returns an error for authorization, transport or malformed responses.
    // spec: docs/specs/youtube-source.spec.md#comments
    pub fn comments(&self, token: &AccessToken, video: &VideoId) -> Result<Comments, SourceError> {
        let response = innertube(token, "next", json!({ "videoId": video.as_str() }))?;
        let Some(continuation) = comments_token(&response) else {
            return Ok(Comments::Disabled);
        };
        self.more_comments(token, &continuation).map(Comments::Page)
    }

    /// Request the comments page after `page_token`.
    ///
    /// # Errors
    /// Returns an error for authorization, transport or malformed responses.
    // spec: docs/specs/youtube-source.spec.md#comments
    pub fn more_comments(
        &self,
        token: &AccessToken,
        page_token: &str,
    ) -> Result<CommentPage, SourceError> {
        let response = innertube(token, "next", json!({ "continuation": page_token }))?;
        Ok(comment_page(&response))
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

    /// Prepare an account history update after public recording playback begins.
    /// No account data is sent until the reporting call.
    /// spec: docs/specs/youtube-source.spec.md#playback-history
    ///
    /// # Errors
    /// Rejects unavailable recordings and unexpected tracking metadata.
    pub fn recording_history(
        video: &VideoId,
        nonce: PlaybackNonce,
    ) -> Result<PlaybackSession, SourceError> {
        let response = crate::streams::player_response(video.as_str())
            .map_err(|_| SourceError::InvalidResponse)?;
        recording_session(video, nonce, &response)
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
    let body =
        serde_json::to_vec(&request_body(payload)).map_err(|_| SourceError::InvalidResponse)?;
    let endpoint = format!("{INNERTUBE_URL}{path}?prettyPrint=false");
    let response = perform(&Request {
        endpoint: &endpoint,
        body: Some(Body::Json(&body)),
        bearer: Some(&token.bearer),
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

/// Playlist edit that adds or removes the video from Watch later.
fn watch_later_edit(video: &VideoId, saved: bool) -> Value {
    let action = if saved {
        json!({ "addedVideoId": video.as_str(), "action": "ACTION_ADD_VIDEO" })
    } else {
        json!({ "removedVideoId": video.as_str(), "action": "ACTION_REMOVE_VIDEO_BY_VIDEO_ID" })
    };
    json!({ "playlistId": WATCH_LATER_PLAYLIST, "actions": [action] })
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

/// Read only the TV Home surface and its top-level continuation. Shelf menus, promotions
/// and horizontal pagination may also contain valid video IDs and browse tokens.
fn home_page(response: &Value) -> VideoPage {
    let surface = response
        .pointer("/contents/tvBrowseRenderer/content/tvSurfaceContentRenderer/content")
        .or_else(|| response.pointer("/continuationContents/tvSurfaceContentContinuation/content"));
    let sections = surface
        .and_then(|value| value.get("sectionListRenderer"))
        .or_else(|| response.pointer("/continuationContents/sectionListContinuation"));
    let grid = surface
        .and_then(|value| value.get("gridRenderer"))
        .or_else(|| response.pointer("/continuationContents/gridContinuation"));
    let mut videos = Vec::new();
    let mut append = |items: Option<&Value>| {
        videos.extend(
            items
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|item| item.get("tileRenderer"))
                .filter_map(tile_video),
        );
    };
    if let Some(sections) = sections {
        for shelf in sections
            .get("contents")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            if let Some(content) = shelf.pointer("/shelfRenderer/content") {
                append(
                    content
                        .pointer("/horizontalListRenderer/items")
                        .or_else(|| content.pointer("/expandedShelfContentsRenderer/items"))
                        .or_else(|| content.pointer("/gridRenderer/items")),
                );
            }
        }
    } else {
        append(grid.and_then(|grid| grid.get("items")));
    }
    let next_page_token = sections
        .or(grid)
        .and_then(|list| list.get("continuations"))
        .and_then(shallowest_continuation);
    VideoPage {
        videos,
        next_page_token,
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
    let title = text(renderer.pointer("/metadata/tileMetadataRenderer/title"))?;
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
    Some(Video::new(id, title, thumbnail_url))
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
    match option.get("containsSelectedVideos").and_then(Value::as_str) {
        Some("ALL") => Ok(true),
        Some("NONE") => Ok(false),
        Some(_) | None => Err(SourceError::InvalidResponse),
    }
}

/// The top-comments continuation, or `None` when the video has no comments panel.
fn comments_token(response: &Value) -> Option<String> {
    let panel = renderers(response, "engagementPanelSectionListRenderer")
        .into_iter()
        .find(|panel| {
            panel.get("panelIdentifier").and_then(Value::as_str) == Some(COMMENTS_PANEL)
        })?;
    let sorted = panel
        .pointer("/header/engagementPanelTitleHeaderRenderer/menu/sortFilterSubMenuRenderer/subMenuItems/0/continuation")
        .and_then(|continuation| {
            continuation
                .pointer("/reloadContinuationData/continuation")
                .or_else(|| continuation.pointer("/nextContinuationData/continuation"))
        })
        .and_then(Value::as_str)
        .filter(|token| !token.is_empty())
        .map(str::to_owned);
    sorted.or_else(|| panel.get("content").and_then(shallowest_continuation))
}

/// Map a comments continuation response to its top-level comments and next token.
fn comment_page(response: &Value) -> CommentPage {
    let threads = without(response, &["replies"]);
    let comments = renderers(&threads, "commentRenderer")
        .into_iter()
        .filter_map(comment)
        .collect();
    let next_page_token = shallowest_continuation(&without(
        response,
        &["commentThreadRenderer", "commentRenderer"],
    ));
    CommentPage {
        comments,
        next_page_token,
    }
}

/// One renderable comment; entries without an identifier or text are dropped.
fn comment(renderer: &Value) -> Option<Comment> {
    let id = renderer
        .get("commentId")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty())?;
    Some(Comment {
        id: CommentId(id.to_owned()),
        author: text(renderer.get("authorText")),
        text: text(renderer.get("contentText"))?,
        published: text(renderer.get("publishedTimeText")),
    })
}

/// Refuse a mismatched or ambiguous video before sending authorized statistics.
/// spec: docs/specs/youtube-source.spec.md#playback-history
fn recording_session(
    video: &VideoId,
    nonce: PlaybackNonce,
    response: &Value,
) -> Result<PlaybackSession, SourceError> {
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
        Collection, CommentId, Comments, PlaybackNonce, PlaybackSession, Rating, VIDEO_TILE,
        VideoId, collection_page, comment_page, comments_token, home_page, like_status,
        progress_reports, rating_endpoint, request_body, tracking_urls, watch_later_edit,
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
        let page = home_page(
            &json!({"continuationContents": {"sectionListContinuation": {
                "contents": [{"shelfRenderer": shelf("third")}],
                "continuations": [{"nextContinuationData": {"continuation": "more-rows"}}]
            }}}),
        );
        assert_eq!(page.videos[0].id.as_str(), "third");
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
            watch_later_edit(&id, true),
            json!({ "playlistId": "WL", "actions": [{ "addedVideoId": "abc", "action": "ACTION_ADD_VIDEO" }] })
        );
        assert_eq!(
            watch_later_edit(&id, false)["actions"][0]["action"],
            "ACTION_REMOVE_VIDEO_BY_VIDEO_ID"
        );
    }

    /// The comments panel gives the first token; its absence means disabled.
    #[test]
    fn finds_comments_panel() {
        let next = fixture(include_str!("../tests/fixtures/next.json"));
        assert_eq!(comments_token(&next).as_deref(), Some("top-comments"));
        assert_eq!(like_status(&next), Rating::Like);
        assert_eq!(comments_token(&json!({ "engagementPanels": [] })), None);
        assert_ne!(Comments::Disabled, Comments::Page(comment_page(&json!({}))));
    }

    /// Top-level comments keep order; replies and their tokens stay out of the page.
    #[test]
    fn maps_comment_page() {
        let page = comment_page(&fixture(include_str!("../tests/fixtures/comments.json")));
        let comments = page
            .comments
            .iter()
            .map(|comment| {
                (
                    comment.id.as_str(),
                    comment.author.as_deref(),
                    comment.text.as_str(),
                    comment.published.as_deref(),
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(
            comments,
            vec![
                ("c1", Some("Ada"), "Hello there", Some("2 days ago")),
                ("c2", None, "Second", None),
            ]
        );
        assert_eq!(page.next_page_token.as_deref(), Some("comments-next"));
        assert_eq!(CommentId("c1".into()).as_str(), "c1");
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
    fn public_history_binds_both_addresses_to_the_playing_video() {
        let video = VideoId::try_from("abc").unwrap();
        let check = |query: &str| {
            super::recording_session(
                &video,
                PlaybackNonce::from_seed([1; 12]),
                &json!({
                    "playbackTracking":{
                        "videostatsPlaybackUrl":{"baseUrl":"https://s.youtube.com/api/stats/playback?docid=abc"},
                        "videostatsWatchtimeUrl":{"baseUrl":format!("https://s.youtube.com/api/stats/watchtime?{query}")}
                    }
                }),
            )
        };
        let session = check("ei=e&docid=abc&unused=extra").unwrap();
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
            assert!(check(bad).is_err());
        }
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
