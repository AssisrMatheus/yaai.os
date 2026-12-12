//! Signed-in TV comment threads, reply pagination, modern comment view models and
//! provider-issued like and unlike actions.
//!
//! Requests and parsers stay separate so offline fixtures exercise every supported
//! provider shape, unsupported state and failure path without network access.
//!
//! spec: docs/specs/youtube-source.spec.md#comments

mod emoji;

use super::{AccessToken, SourceError, VideoId, innertube, renderers, text};
use crate::YouTubeClient;
use serde_json::{Map, Value, json};
use std::{collections::HashMap, fmt};

/// Identifier of the watch-next comments engagement panel.
const COMMENTS_PANEL: &str = "comment-item-section";
/// Slot value for the comments header section, which carries counts rather than items.
const HEADER_SLOT: &str = "RELOAD_CONTINUATION_SLOT_HEADER";
/// Maximum wrapper depth inspected when unwrapping provider command envelopes.
const MAX_COMMAND_DEPTH: usize = 8;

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

/// Provider-issued like and unlike capability carried privately by a [`Comment`].
#[derive(Clone, PartialEq, Eq, Default)]
enum CommentVote {
    /// Voting was omitted or explicitly disabled by the provider.
    #[default]
    Unsupported,
    /// Provider issued direct `performCommentActionEndpoint` tokens.
    Direct {
        /// Opaque token that likes the comment.
        like: Option<String>,
        /// Opaque token that removes a like from the comment.
        unlike: Option<String>,
    },
    /// Provider deferred vote actions to the comment's TV detail continuation.
    Deferred(String),
}

impl CommentVote {
    /// Whether this capability can perform a like action.
    fn can_like(&self) -> bool {
        matches!(self, Self::Direct { like: Some(_), .. } | Self::Deferred(_))
    }

    /// Whether this capability can perform an unlike action.
    fn can_unlike(&self) -> bool {
        matches!(
            self,
            Self::Direct {
                unlike: Some(_),
                ..
            } | Self::Deferred(_)
        )
    }

    /// Select the direct provider-issued token for `liked`, if present.
    fn direct_token(&self, liked: bool) -> Option<&str> {
        match self {
            Self::Direct { like, unlike } => {
                let token = if liked { like } else { unlike };
                token.as_deref().filter(|value| !value.trim().is_empty())
            }
            Self::Unsupported | Self::Deferred(_) => None,
        }
    }
}

/// One comment or reply on a video.
#[derive(Clone, PartialEq, Eq)]
pub struct Comment {
    /// Provider identifier, stable across pages.
    pub id: CommentId,
    /// Author's display name, when the provider supplies one.
    pub author: Option<String>,
    /// Comment text as the provider renders it.
    pub text: String,
    /// Ordered alternative representation for clients with inline image support.
    runs: Vec<emoji::Run>,
    /// Provider-localised age label, such as "2 days ago".
    pub published: Option<String>,
    /// Reported liked state for the signed-in account, when supplied.
    is_liked: Option<bool>,
    /// Opaque continuation cursor for loading replies, kept out of [`fmt::Debug`].
    reply_cursor: Option<String>,
    /// Provider-issued vote capability, kept out of [`fmt::Debug`].
    vote: CommentVote,
}

impl Comment {
    /// Text and image runs only when this comment has supported native artwork.
    #[must_use]
    pub fn runs(&self) -> Option<impl serde::Serialize + '_> {
        (!self.runs.is_empty()).then_some(&self.runs)
    }

    /// Opaque continuation cursor for loading replies to this comment, if available.
    #[must_use]
    pub fn reply_cursor(&self) -> Option<&str> {
        self.reply_cursor.as_deref()
    }

    /// Whether the signed-in account currently likes this comment, when reported.
    #[must_use]
    pub fn is_liked(&self) -> Option<bool> {
        self.is_liked
    }

    /// Whether the provider exposed a safe path to like this comment.
    #[must_use]
    pub fn can_like(&self) -> bool {
        self.vote.can_like()
    }

    /// Whether the provider exposed a safe path to remove a like from this comment.
    #[must_use]
    pub fn can_unlike(&self) -> bool {
        self.vote.can_unlike()
    }
}

impl fmt::Debug for Comment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Comment")
            .field("id", &self.id)
            .field("author", &self.author)
            .field("text", &self.text)
            .field("published", &self.published)
            .field("is_liked", &self.is_liked)
            .field("has_replies", &self.reply_cursor.is_some())
            .field("can_like", &self.can_like())
            .field("can_unlike", &self.can_unlike())
            .finish_non_exhaustive()
    }
}

/// One page of comments or replies in provider order.
#[derive(Clone, PartialEq, Eq)]
pub struct CommentPage {
    /// Comments or replies on this page.
    pub comments: Vec<Comment>,
    /// Opaque token for the next page, if one exists.
    pub next_page_token: Option<String>,
}

impl fmt::Debug for CommentPage {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CommentPage")
            .field("comments", &self.comments)
            .field("has_next_page", &self.next_page_token.is_some())
            .finish_non_exhaustive()
    }
}

/// First comments request: disabled comments are distinct from a failed request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Comments {
    /// The video has no comments panel.
    Disabled,
    /// The first page of top comments.
    Page(CommentPage),
}

impl YouTubeClient {
    /// Request the first page of top comments, or learn that comments are disabled.
    /// Makes two requests: watch-next for the comments panel, then its first page.
    ///
    /// # Errors
    /// Returns an error for authorization, transport or malformed responses.
    // spec: docs/specs/youtube-source.spec.md#comments
    pub fn comments(&self, token: &AccessToken, video: &VideoId) -> Result<Comments, SourceError> {
        load_comments(video, |path, payload| innertube(token, path, payload))
    }

    /// Request the comments page after `page_token`.
    ///
    /// # Errors
    /// Rejects blank cursors and returns errors for authorization, transport or malformed
    /// provider responses.
    // spec: docs/specs/youtube-source.spec.md#comments
    pub fn more_comments(
        &self,
        token: &AccessToken,
        page_token: &str,
    ) -> Result<CommentPage, SourceError> {
        load_comment_page(page_token, PageKind::TopLevel, |path, payload| {
            innertube(token, path, payload)
        })
    }

    /// Request one page of replies using a cursor from [`Comment::reply_cursor`] or a
    /// previous reply page's `next_page_token`.
    ///
    /// # Errors
    /// Rejects blank cursors and returns errors for authorization, transport or malformed
    /// provider responses.
    // spec: docs/specs/youtube-source.spec.md#comments
    pub fn comment_replies(
        &self,
        token: &AccessToken,
        reply_cursor: &str,
    ) -> Result<CommentPage, SourceError> {
        load_comment_page(reply_cursor, PageKind::Replies, |path, payload| {
            innertube(token, path, payload)
        })
    }

    /// Like `comment` when `liked` is `true`, or remove the like when `liked` is `false`,
    /// using only provider-issued `performCommentActionEndpoint` tokens.
    ///
    /// For TV comments without inline action buttons, this fetches the comment's detail
    /// continuation once, verifies that the active comment identifier matches, and then
    /// executes the resolved provider action.
    ///
    /// # Errors
    /// Returns [`SourceError::InvalidResponse`] without sending a mutation when the comment
    /// does not support the requested vote state, or when the provider does not confirm
    /// `STATUS_SUCCEEDED`. Propagates authorization, transport and HTTP errors unchanged.
    // spec: docs/specs/youtube-source.spec.md#comments
    pub fn set_comment_like(
        &self,
        token: &AccessToken,
        comment: &Comment,
        liked: bool,
    ) -> Result<(), SourceError> {
        apply_comment_like(comment, liked, |path, payload| {
            innertube(token, path, payload)
        })
    }
}

/// Whether a continuation response is being decoded as top-level comments or replies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PageKind {
    /// Top-level comment threads.
    TopLevel,
    /// Replies to one comment.
    Replies,
}

/// Decoded provider vote state for a single comment or reply.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProviderLikeState {
    /// Provider confirmed the comment is liked.
    Liked,
    /// Provider confirmed the comment is not liked.
    NotLiked,
    /// Provider omitted or sent an unrecognized state.
    Unknown,
}

impl ProviderLikeState {
    /// Parse a classic `voteStatus` string.
    fn from_vote_status(value: &str) -> Self {
        match value {
            "LIKE" => Self::Liked,
            "INDIFFERENT" | "DISLIKE" => Self::NotLiked,
            _ => Self::Unknown,
        }
    }

    /// Parse a modern `engagementToolbarStateEntityPayload.likeState` string.
    fn from_toolbar_state(value: &str) -> Self {
        match value {
            "TOOLBAR_LIKE_STATE_LIKED" => Self::Liked,
            "TOOLBAR_LIKE_STATE_INDIFFERENT" | "TOOLBAR_LIKE_STATE_DISLIKED" => Self::NotLiked,
            _ => Self::Unknown,
        }
    }

    /// Convert to `Option<bool>`, normalizing unknown to `None`.
    fn into_option(self) -> Option<bool> {
        match self {
            Self::Liked => Some(true),
            Self::NotLiked => Some(false),
            Self::Unknown => None,
        }
    }
}

/// Lookup index of `frameworkUpdates.entityBatchUpdate.mutations` payloads.
struct EntityStore<'a> {
    /// `commentEntityPayload` entries by entity key.
    comments: HashMap<&'a str, &'a Value>,
    /// `engagementToolbarStateEntityPayload` entries by entity key.
    toolbar_states: HashMap<&'a str, &'a Value>,
    /// `engagementToolbarSurfaceEntityPayload` and `commentSurfaceEntityPayload` by key.
    surfaces: HashMap<&'a str, &'a Value>,
}

impl<'a> EntityStore<'a> {
    /// Index entity mutations from a continuation response, ignoring unrelated payloads.
    fn from_response(response: &'a Value) -> Self {
        let mut store = Self {
            comments: HashMap::new(),
            toolbar_states: HashMap::new(),
            surfaces: HashMap::new(),
        };
        let Some(mutations) = response
            .pointer("/frameworkUpdates/entityBatchUpdate/mutations")
            .and_then(Value::as_array)
        else {
            return store;
        };
        for mutation in mutations {
            let entity_key = mutation.get("entityKey").and_then(non_blank_str);
            let Some(payload) = mutation.get("payload") else {
                continue;
            };
            if let Some(comment) = payload.get("commentEntityPayload") {
                Self::insert(&mut store.comments, entity_key, comment);
            }
            if let Some(state) = payload.get("engagementToolbarStateEntityPayload") {
                Self::insert(&mut store.toolbar_states, entity_key, state);
            }
            if let Some(surface) = payload
                .get("engagementToolbarSurfaceEntityPayload")
                .or_else(|| payload.get("commentSurfaceEntityPayload"))
            {
                Self::insert(&mut store.surfaces, entity_key, surface);
            }
        }
        store
    }

    /// Record `payload` under its outer `entityKey` and inner `key` when present.
    fn insert(
        map: &mut HashMap<&'a str, &'a Value>,
        entity_key: Option<&'a str>,
        payload: &'a Value,
    ) {
        if let Some(key) = entity_key {
            let _ = map.insert(key, payload); // Later mutations supersede earlier snapshots.
        }
        if let Some(key) = payload.get("key").and_then(non_blank_str) {
            let _ = map.insert(key, payload); // Index by inner payload key as well.
        }
    }
}

/// Fetch watch-next for `video` and load the first comments page when enabled.
// spec: docs/specs/youtube-source.spec.md#comments
fn load_comments(
    video: &VideoId,
    mut send: impl FnMut(&str, Value) -> Result<Value, SourceError>,
) -> Result<Comments, SourceError> {
    let response = send("next", json!({ "videoId": video.as_str() }))?;
    let Some(continuation) = comments_token(&response)? else {
        return Ok(Comments::Disabled);
    };
    load_comment_page(&continuation, PageKind::TopLevel, send).map(Comments::Page)
}

/// Reject blank cursors, fetch `next` and parse the validated comment or reply page.
// spec: docs/specs/youtube-source.spec.md#comments
fn load_comment_page(
    cursor: &str,
    kind: PageKind,
    mut send: impl FnMut(&str, Value) -> Result<Value, SourceError>,
) -> Result<CommentPage, SourceError> {
    if cursor.trim().is_empty() {
        return Err(SourceError::InvalidQuery);
    }
    let response = send("next", json!({ "continuation": cursor }))?;
    parse_page(&response, kind)
}

/// Execute a provider-issued like or unlike action for `comment`.
// spec: docs/specs/youtube-source.spec.md#comments
fn apply_comment_like(
    comment: &Comment,
    liked: bool,
    mut send: impl FnMut(&str, Value) -> Result<Value, SourceError>,
) -> Result<(), SourceError> {
    let resolved;
    let action = match &comment.vote {
        CommentVote::Unsupported => return Err(SourceError::InvalidResponse),
        CommentVote::Direct { .. } => comment
            .vote
            .direct_token(liked)
            .ok_or(SourceError::InvalidResponse)?,
        CommentVote::Deferred(detail_cursor) => {
            if detail_cursor.trim().is_empty() {
                return Err(SourceError::InvalidQuery);
            }
            let detail = send("next", json!({ "continuation": detail_cursor }))?;
            let active = active_comment(&detail, &comment.id)?;
            resolved = active
                .vote
                .direct_token(liked)
                .ok_or(SourceError::InvalidResponse)?
                .to_owned();
            resolved.as_str()
        }
    };
    let response = send(
        "comment/perform_comment_action",
        json!({ "actions": [action] }),
    )?;
    validate_comment_action(&response)
}

/// Require a JSON object without a top-level provider error payload.
fn validate_response_object(response: &Value) -> Result<(), SourceError> {
    if response.is_object() && response.get("error").is_none() {
        Ok(())
    } else {
        Err(SourceError::InvalidResponse)
    }
}

/// Confirm that `comment/perform_comment_action` returned `STATUS_SUCCEEDED` for every action.
// spec: docs/specs/youtube-source.spec.md#comments
fn validate_comment_action(response: &Value) -> Result<(), SourceError> {
    validate_response_object(response)?;
    let results = response
        .get("actionResults")
        .and_then(Value::as_array)
        .filter(|results| !results.is_empty())
        .ok_or(SourceError::InvalidResponse)?;
    let succeeded = results
        .iter()
        .all(|entry| entry.get("status").and_then(Value::as_str) == Some("STATUS_SUCCEEDED"));
    if succeeded {
        Ok(())
    } else {
        Err(SourceError::InvalidResponse)
    }
}

/// The top-comments continuation, or `None` when the video has no comments panel.
///
/// # Errors
/// Returns [`SourceError::InvalidResponse`] for non-object or error-bearing responses.
// spec: docs/specs/youtube-source.spec.md#comments
pub(super) fn comments_token(response: &Value) -> Result<Option<String>, SourceError> {
    validate_response_object(response)?;
    let Some(panel) = renderers(response, "engagementPanelSectionListRenderer")
        .into_iter()
        .find(|panel| is_comments_panel(panel))
    else {
        return Ok(None);
    };
    let sorted = panel
        .pointer("/header/engagementPanelTitleHeaderRenderer/menu/sortFilterSubMenuRenderer/subMenuItems/0")
        .and_then(|item| {
            item.get("continuation")
                .and_then(continuation_data_token)
                .or_else(|| {
                    item.get("serviceEndpoint")
                        .and_then(continuation_endpoint_token)
                })
        });
    Ok(sorted.or_else(|| panel.get("content").and_then(panel_content_continuation)))
}

/// Whether `panel` is the video's comments engagement panel.
fn is_comments_panel(panel: &Value) -> bool {
    panel
        .get("panelIdentifier")
        .or_else(|| panel.pointer("/identifier/tag"))
        .and_then(Value::as_str)
        == Some(COMMENTS_PANEL)
}

/// Extract the comments panel's initial continuation without leaving its content section.
fn panel_content_continuation(content: &Value) -> Option<String> {
    if let Some(sections) = content
        .pointer("/sectionListRenderer/contents")
        .and_then(Value::as_array)
    {
        for section in sections {
            if let Some(token) = section
                .get("itemSectionRenderer")
                .and_then(item_section_continuation)
            {
                return Some(token);
            }
            if let Some(token) = section
                .get("continuationItemRenderer")
                .and_then(continuation_item_token)
            {
                return Some(token);
            }
        }
    }
    content
        .get("itemSectionRenderer")
        .and_then(item_section_continuation)
        .or_else(|| continuation_data_token(content))
}

/// Continuation carried directly by an `itemSectionRenderer`.
fn item_section_continuation(section: &Value) -> Option<String> {
    section
        .get("continuations")
        .and_then(continuations_list_token)
        .or_else(|| {
            section
                .get("contents")
                .and_then(Value::as_array)
                .and_then(|items| {
                    items
                        .iter()
                        .filter_map(|item| item.get("continuationItemRenderer"))
                        .find_map(continuation_item_token)
                })
        })
}

/// Decode one top-level comments or replies continuation response.
// spec: docs/specs/youtube-source.spec.md#comments
fn parse_page(response: &Value, kind: PageKind) -> Result<CommentPage, SourceError> {
    validate_response_object(response)?;
    let store = EntityStore::from_response(response);

    if let Some(replies) = response.pointer("/continuationContents/commentRepliesContinuation") {
        return parse_section_object(replies, &store, true);
    }
    if let Some(section) = response.pointer("/continuationContents/itemSectionContinuation") {
        // In TV `itemSectionContinuation`, a bare `commentRenderer` at index 0 is the active
        // parent comment carrying action buttons, while actual list entries are wrapped in
        // `commentThreadRenderer`.
        return parse_section_object(section, &store, false);
    }
    if let Some(actions) = response
        .get("onResponseReceivedEndpoints")
        .or_else(|| response.get("onResponseReceivedActions"))
        .and_then(Value::as_array)
    {
        return parse_endpoint_actions(actions, &store, kind);
    }
    Err(SourceError::InvalidResponse)
}

/// Decode `itemSectionContinuation` or `commentRepliesContinuation`.
fn parse_section_object(
    section: &Value,
    store: &EntityStore<'_>,
    accept_bare: bool,
) -> Result<CommentPage, SourceError> {
    if !section.is_object() {
        return Err(SourceError::InvalidResponse);
    }
    let items = optional_array(section.get("contents"))?;
    let mut comments = Vec::new();
    let mut item_continuation = None;
    for item in items {
        if let Some(thread) = item.get("commentThreadRenderer") {
            if let Some(comment) = parse_thread(thread, store) {
                comments.push(comment);
            }
            continue;
        }
        if accept_bare && let Some(comment) = parse_bare_item(item, store) {
            comments.push(comment);
            continue;
        }
        if item_continuation.is_none()
            && let Some(token) = item
                .get("continuationItemRenderer")
                .and_then(continuation_item_token)
        {
            item_continuation = Some(token);
        }
    }
    let next_page_token = section
        .get("continuations")
        .and_then(continuations_list_token)
        .or(item_continuation);
    Ok(CommentPage {
        comments,
        next_page_token,
    })
}

/// Decode modern `onResponseReceivedEndpoints` or `onResponseReceivedActions` body commands.
fn parse_endpoint_actions(
    actions: &[Value],
    store: &EntityStore<'_>,
    kind: PageKind,
) -> Result<CommentPage, SourceError> {
    let mut found_body = false;
    let mut comments = Vec::new();
    let mut next_page_token = None;
    let accept_bare = kind == PageKind::Replies;

    for action in actions {
        let body = if let Some(reload) = action.get("reloadContinuationItemsCommand") {
            if reload.get("slot").and_then(Value::as_str) == Some(HEADER_SLOT) {
                continue;
            }
            reload
        } else if let Some(append) = action.get("appendContinuationItemsAction") {
            append
        } else {
            continue;
        };
        if !body.is_object() {
            return Err(SourceError::InvalidResponse);
        }
        found_body = true;
        for item in optional_array(body.get("continuationItems"))? {
            if let Some(thread) = item.get("commentThreadRenderer") {
                if let Some(comment) = parse_thread(thread, store) {
                    comments.push(comment);
                }
                continue;
            }
            if accept_bare && let Some(comment) = parse_bare_item(item, store) {
                comments.push(comment);
                continue;
            }
            if next_page_token.is_none()
                && let Some(token) = item
                    .get("continuationItemRenderer")
                    .and_then(continuation_item_token)
            {
                next_page_token = Some(token);
            }
        }
    }

    if !found_body {
        return Err(SourceError::InvalidResponse);
    }
    Ok(CommentPage {
        comments,
        next_page_token,
    })
}

/// Extract the leading active comment from a TV detail response and verify its identifier.
// spec: docs/specs/youtube-source.spec.md#comments
fn active_comment(response: &Value, expected_id: &CommentId) -> Result<Comment, SourceError> {
    validate_response_object(response)?;
    let store = EntityStore::from_response(response);

    let items: &[Value] =
        if let Some(section) = response.pointer("/continuationContents/itemSectionContinuation") {
            if !section.is_object() {
                return Err(SourceError::InvalidResponse);
            }
            optional_array(section.get("contents"))?
        } else if let Some(actions) = response
            .get("onResponseReceivedEndpoints")
            .or_else(|| response.get("onResponseReceivedActions"))
            .and_then(Value::as_array)
        {
            let body = actions
                .iter()
                .find_map(|action| {
                    action
                        .get("reloadContinuationItemsCommand")
                        .filter(|reload| {
                            reload.get("slot").and_then(Value::as_str) != Some(HEADER_SLOT)
                        })
                        .or_else(|| action.get("appendContinuationItemsAction"))
                })
                .filter(|body| body.is_object())
                .ok_or(SourceError::InvalidResponse)?;
            optional_array(body.get("continuationItems"))?
        } else {
            return Err(SourceError::InvalidResponse);
        };

    let active = items
        .iter()
        .find_map(|item| {
            parse_bare_item(item, &store).or_else(|| {
                item.get("commentThreadRenderer")
                    .and_then(|thread| parse_thread(thread, &store))
            })
        })
        .ok_or(SourceError::InvalidResponse)?;
    if active.id == *expected_id {
        Ok(active)
    } else {
        Err(SourceError::InvalidResponse)
    }
}

/// Accept a missing array field as empty, but reject a non-array value.
fn optional_array(value: Option<&Value>) -> Result<&[Value], SourceError> {
    match value {
        None => Ok(&[]),
        Some(value) => value
            .as_array()
            .map(Vec::as_slice)
            .ok_or(SourceError::InvalidResponse),
    }
}

/// Parse one `commentThreadRenderer` without flattening inline replies.
fn parse_thread(thread: &Value, store: &EntityStore<'_>) -> Option<Comment> {
    let replies_cursor = thread
        .get("replies")
        .and_then(replies_renderer_continuation);
    if let Some(renderer) = thread.pointer("/comment/commentRenderer") {
        return parse_comment_renderer(renderer, replies_cursor);
    }
    let view_model = thread
        .pointer("/comment/commentViewModel")
        .or_else(|| thread.get("commentViewModel"))?;
    parse_comment_view_model(view_model, store, replies_cursor)
}

/// Parse a direct `commentRenderer` or `commentViewModel` entry.
fn parse_bare_item(item: &Value, store: &EntityStore<'_>) -> Option<Comment> {
    if let Some(renderer) = item.get("commentRenderer") {
        return parse_comment_renderer(renderer, None);
    }
    item.get("commentViewModel")
        .and_then(|view_model| parse_comment_view_model(view_model, store, None))
}

/// Parse a classic or TV `commentRenderer`.
fn parse_comment_renderer(renderer: &Value, replies_cursor: Option<String>) -> Option<Comment> {
    let id = renderer.get("commentId").and_then(non_blank_str)?;
    let (body, runs) = emoji::body(renderer.get("contentText")?)?;
    let detail_token = renderer
        .get("detailViewEndpoint")
        .and_then(tv_detail_continuation);
    let reply_cursor = replies_cursor.or_else(|| {
        has_positive_reply_count(renderer, None)
            .then_some(detail_token.as_ref())
            .flatten()
            .cloned()
    });
    let (button_toggled, vote) = parse_action_buttons(
        renderer.pointer("/actionButtons/commentActionButtonsRenderer/likeButton"),
        detail_token,
    );
    let is_liked = renderer
        .get("isLiked")
        .and_then(Value::as_bool)
        .or(button_toggled)
        .or_else(|| {
            renderer
                .get("voteStatus")
                .and_then(Value::as_str)
                .and_then(|status| ProviderLikeState::from_vote_status(status).into_option())
        });
    Some(Comment {
        id: CommentId(id.to_owned()),
        author: text(renderer.get("authorText")),
        text: body,
        runs,
        published: text(renderer.get("publishedTimeText")),
        is_liked,
        reply_cursor,
        vote,
    })
}

/// Parse a modern `commentViewModel` joined with `frameworkUpdates.entityBatchUpdate`.
fn parse_comment_view_model(
    outer: &Value,
    store: &EntityStore<'_>,
    replies_cursor: Option<String>,
) -> Option<Comment> {
    let view_model = outer.get("commentViewModel").unwrap_or(outer);
    let comment_entity = view_model
        .get("commentKey")
        .and_then(non_blank_str)
        .and_then(|key| store.comments.get(key).copied());
    let id = view_model
        .get("commentId")
        .and_then(non_blank_str)
        .or_else(|| {
            comment_entity
                .and_then(|entity| entity.pointer("/properties/commentId"))
                .and_then(non_blank_str)
        })?;
    let (body, runs) = emoji::body(comment_entity?.pointer("/properties/content")?)?;
    let author = comment_entity
        .and_then(|entity| entity.pointer("/author/displayName"))
        .and_then(plain_or_rich_text);
    let published = comment_entity
        .and_then(|entity| entity.pointer("/properties/publishedTime"))
        .and_then(plain_or_rich_text);
    let detail_token = view_model
        .get("detailViewEndpoint")
        .and_then(tv_detail_continuation);
    let reply_cursor = replies_cursor.or_else(|| {
        has_positive_reply_count(view_model, comment_entity)
            .then_some(detail_token.as_ref())
            .flatten()
            .cloned()
    });
    let toolbar_state = view_model
        .get("toolbarStateKey")
        .and_then(non_blank_str)
        .and_then(|key| store.toolbar_states.get(key).copied());
    let surface = lookup_surface(view_model, store);
    let (surface_toggled, vote) = parse_modern_vote(view_model, surface, detail_token);
    let is_liked = toolbar_state
        .and_then(|state| state.get("likeState"))
        .and_then(Value::as_str)
        .and_then(|state| ProviderLikeState::from_toolbar_state(state).into_option())
        .or(surface_toggled);
    Some(Comment {
        id: CommentId(id.to_owned()),
        author,
        text: body,
        runs,
        published,
        is_liked,
        reply_cursor,
        vote,
    })
}

/// Find the toolbar or comment surface payload referenced by a `commentViewModel`.
fn lookup_surface<'a>(view_model: &'a Value, store: &EntityStore<'a>) -> Option<&'a Value> {
    if let Some(surface) = view_model
        .get("toolbarSurfaceKey")
        .and_then(non_blank_str)
        .and_then(|key| store.surfaces.get(key).copied())
    {
        return Some(surface);
    }
    let comment_surface = view_model
        .get("commentSurfaceKey")
        .and_then(non_blank_str)
        .and_then(|key| store.surfaces.get(key).copied())?;
    comment_surface
        .get("toolbarSurfaceKey")
        .and_then(non_blank_str)
        .and_then(|key| store.surfaces.get(key).copied())
        .or(Some(comment_surface))
}

/// Resolve like/unlike capability from a modern toolbar/comment surface or fallback button.
fn parse_modern_vote(
    view_model: &Value,
    surface: Option<&Value>,
    detail_token: Option<String>,
) -> (Option<bool>, CommentVote) {
    if let Some(surface) = surface {
        if surface.get("isLikeDisabled").and_then(Value::as_bool) == Some(true) {
            return (None, CommentVote::Unsupported);
        }
        let like = surface
            .get("likeCommand")
            .and_then(|cmd| comment_action_token(cmd, 0));
        let unlike = surface
            .get("unlikeCommand")
            .and_then(|cmd| comment_action_token(cmd, 0));
        if like.is_some() || unlike.is_some() {
            return (None, CommentVote::Direct { like, unlike });
        }
        if let Some(like_button) = surface.get("likeButton") {
            return parse_action_buttons(Some(like_button), detail_token);
        }
    }
    parse_action_buttons(
        view_model.pointer("/actionButtons/commentActionButtonsRenderer/likeButton"),
        detail_token,
    )
}

/// Resolve like/unlike capability from `likeButton` (`toggleButtonRenderer` or
/// `toggleButtonViewModel`), or fall back to TV `detail_token` when buttons are absent.
fn parse_action_buttons(
    like_button: Option<&Value>,
    detail_token: Option<String>,
) -> (Option<bool>, CommentVote) {
    if let Some(toggle) = like_button.and_then(|button| button.get("toggleButtonRenderer")) {
        let is_toggled = toggle.get("isToggled").and_then(Value::as_bool);
        if toggle.get("isDisabled").and_then(Value::as_bool) == Some(true) {
            return (is_toggled, CommentVote::Unsupported);
        }
        let like = toggle
            .get("defaultServiceEndpoint")
            .and_then(|endpoint| comment_action_token(endpoint, 0));
        let unlike = toggle
            .get("toggledServiceEndpoint")
            .and_then(|endpoint| comment_action_token(endpoint, 0));
        let vote = if like.is_some() || unlike.is_some() {
            CommentVote::Direct { like, unlike }
        } else {
            CommentVote::Unsupported
        };
        return (is_toggled, vote);
    }
    if let Some(outer_toggle) = like_button.and_then(|button| button.get("toggleButtonViewModel")) {
        let toggle = outer_toggle
            .get("toggleButtonViewModel")
            .unwrap_or(outer_toggle);
        let is_toggled = toggle.get("isToggled").and_then(Value::as_bool);
        if toggle.get("isDisabled").and_then(Value::as_bool) == Some(true) {
            return (is_toggled, CommentVote::Unsupported);
        }
        let like = toggle
            .pointer("/defaultButtonViewModel/buttonViewModel/onTap")
            .and_then(|cmd| comment_action_token(cmd, 0));
        let unlike = toggle
            .pointer("/toggledButtonViewModel/buttonViewModel/onTap")
            .and_then(|cmd| comment_action_token(cmd, 0));
        let vote = if like.is_some() || unlike.is_some() {
            CommentVote::Direct { like, unlike }
        } else {
            CommentVote::Unsupported
        };
        return (is_toggled, vote);
    }
    let vote = detail_token.map_or(CommentVote::Unsupported, CommentVote::Deferred);
    (None, vote)
}

/// Extract an explicit provider `performCommentActionEndpoint.action` token through known
/// command wrappers only, never walking unrelated UI subtrees.
fn comment_action_token(value: &Value, depth: usize) -> Option<String> {
    if depth >= MAX_COMMAND_DEPTH {
        return None;
    }
    let next = depth.saturating_add(1);
    if let Some(action) = value
        .pointer("/performCommentActionEndpoint/action")
        .and_then(non_blank_str)
    {
        return Some(action.to_owned());
    }
    for key in [
        "innertubeCommand",
        "authDeterminedCommand",
        "authenticatedCommand",
    ] {
        if let Some(child) = value.get(key)
            && let Some(action) = comment_action_token(child, next)
        {
            return Some(action);
        }
    }
    for container in ["commandExecutorCommand", "serialCommand"] {
        if let Some(commands) = value
            .get(container)
            .and_then(|inner| inner.get("commands"))
            .and_then(Value::as_array)
        {
            for command in commands {
                if let Some(action) = comment_action_token(command, next) {
                    return Some(action);
                }
            }
        }
    }
    None
}

/// Extract the replies continuation carried directly by `replies.commentRepliesRenderer`.
fn replies_renderer_continuation(replies: &Value) -> Option<String> {
    let renderer = replies.get("commentRepliesRenderer")?;
    renderer
        .get("continuations")
        .and_then(continuations_list_token)
        .or_else(|| {
            renderer
                .get("contents")
                .and_then(Value::as_array)
                .and_then(|items| {
                    items
                        .iter()
                        .filter_map(|item| item.get("continuationItemRenderer"))
                        .find_map(continuation_item_token)
                })
        })
}

/// Extract the TV comment detail continuation from `detailViewEndpoint` only along known
/// engagement-panel and overlay-panel paths.
fn tv_detail_continuation(endpoint: &Value) -> Option<String> {
    if let Some(sections) = endpoint
        .pointer("/showEngagementPanelEndpoint/engagementPanel/engagementPanelSectionListRenderer/content/sectionListRenderer/contents")
        .and_then(Value::as_array)
    {
        for section in sections {
            if let Some(token) = section
                .get("itemSectionRenderer")
                .and_then(item_section_continuation)
            {
                return Some(token);
            }
            if let Some(token) = section
                .get("continuationItemRenderer")
                .and_then(continuation_item_token)
            {
                return Some(token);
            }
        }
    }
    if let Some(token) = endpoint
        .pointer("/openPopupAction/popup/overlaySectionRenderer/overlay/overlayTwoPanelRenderer/actionPanel/overlayPanelRenderer/content/itemSectionRenderer")
        .and_then(item_section_continuation)
    {
        return Some(token);
    }
    continuation_endpoint_token(endpoint)
}

/// Whether the provider reported at least one reply on this comment.
///
/// On TV, zero-reply comments still carry `detailViewEndpoint` so the user can open the
/// comment detail panel to vote, while omitting `replyCount` and `repliesCount`.
fn has_positive_reply_count(renderer: &Value, comment_entity: Option<&Value>) -> bool {
    if let Some(count) = renderer.get("replyCount").and_then(Value::as_u64) {
        return count > 0;
    }
    let count_text = renderer
        .get("replyCount")
        .and_then(plain_or_rich_text)
        .or_else(|| text(renderer.get("repliesCount")))
        .or_else(|| {
            renderer
                .pointer("/repliesCount/accessibility/accessibilityData/label")
                .and_then(non_blank_str)
                .map(str::to_owned)
        })
        .or_else(|| {
            comment_entity
                .and_then(|entity| entity.pointer("/toolbar/replyCount"))
                .and_then(plain_or_rich_text)
        });
    count_text.is_some_and(|label| label.chars().any(|ch| ch.is_numeric() && ch != '0'))
}

/// Extract the first non-blank continuation token from a `continuations` array.
fn continuations_list_token(list: &Value) -> Option<String> {
    list.as_array()?.iter().find_map(continuation_data_token)
}

/// Extract a continuation token held directly by one continuation wrapper object.
fn continuation_data_token(value: &Value) -> Option<String> {
    let fields = value.as_object()?;
    own_continuation_with_reload(fields)
}

/// Read `nextContinuationData`, `reloadContinuationData` or `continuationCommand` on one object.
fn own_continuation_with_reload(fields: &Map<String, Value>) -> Option<String> {
    fields
        .get("nextContinuationData")
        .and_then(|data| data.get("continuation"))
        .or_else(|| {
            fields
                .get("reloadContinuationData")
                .and_then(|data| data.get("continuation"))
        })
        .or_else(|| {
            fields
                .get("continuationCommand")
                .and_then(|command| command.get("token"))
        })
        .and_then(non_blank_str)
        .map(str::to_owned)
}

/// Extract the continuation token from a `continuationItemRenderer`.
fn continuation_item_token(renderer: &Value) -> Option<String> {
    renderer
        .get("continuationEndpoint")
        .and_then(continuation_endpoint_token)
        .or_else(|| {
            renderer
                .pointer("/button/buttonRenderer/command")
                .and_then(continuation_endpoint_token)
        })
        .or_else(|| {
            renderer
                .pointer("/button/buttonRenderer/serviceEndpoint")
                .and_then(continuation_endpoint_token)
        })
        .or_else(|| {
            renderer
                .pointer("/button/buttonRenderer/navigationEndpoint")
                .and_then(continuation_endpoint_token)
        })
}

/// Extract a continuation token from an endpoint or command executor wrapper.
fn continuation_endpoint_token(endpoint: &Value) -> Option<String> {
    if let Some(token) = continuation_data_token(endpoint) {
        return Some(token);
    }
    if let Some(token) = endpoint
        .pointer("/innertubeCommand/continuationCommand/token")
        .and_then(non_blank_str)
    {
        return Some(token.to_owned());
    }
    endpoint
        .pointer("/commandExecutorCommand/commands")
        .and_then(Value::as_array)
        .and_then(|commands| {
            commands.iter().find_map(|command| {
                command
                    .pointer("/continuationCommand/token")
                    .or_else(|| command.pointer("/innertubeCommand/continuationCommand/token"))
                    .and_then(non_blank_str)
                    .map(str::to_owned)
            })
        })
}

/// Read either a plain JSON string or a `simpleText` / `content` / `runs` object.
fn plain_or_rich_text(value: &Value) -> Option<String> {
    if let Some(plain) = value.as_str() {
        return (!plain.trim().is_empty()).then(|| plain.to_owned());
    }
    text(Some(value))
}

/// Return a string value only when it contains at least one non-whitespace character.
fn non_blank_str(value: &Value) -> Option<&str> {
    value.as_str().filter(|text| !text.trim().is_empty())
}

#[cfg(test)]
mod tests {
    //! Offline provider fixtures cover classic TV comments, reply pagination, modern
    //! `commentViewModel` + `entityBatchUpdate` responses, vote execution and failures.
    use super::{
        Comment, CommentId, CommentPage, CommentVote, Comments, PageKind, apply_comment_like,
        comments_token, load_comment_page, load_comments, parse_page,
    };
    use crate::{SourceError, VideoId};
    use serde_json::{Value, json};
    use std::collections::VecDeque;

    /// Parse a fixture, failing loudly when malformed.
    fn fixture(source: &str) -> Value {
        serde_json::from_str(source).unwrap_or_else(|error| panic!("invalid fixture: {error}"))
    }

    /// Classic replies keep text around custom artwork and retain emoji-only messages.
    // spec: docs/specs/youtube-source.spec.md#comments
    #[test]
    fn retains_emoji_only_replies_and_accessible_fallbacks() {
        let reply = |id: &str, runs: Value| {
            json!({
                "commentRenderer":{"commentId":id,"contentText":{"runs":runs}}
            })
        };
        let contents = [
            reply(
                "one",
                json!([{"emoji":{"emojiId":"👩🏾‍💻","shortcuts":[":coder:"]}}]),
            ),
            reply(
                "two",
                json!([
                    {"text":"hi "},
                    {"emoji":{"isCustomEmoji":true,"shortcuts":[":猫:"],
                        "image":{"thumbnails":[{"url":"https://yt3.ggpht.com/cat"}]}}},
                    {"emoji":{"shortcuts":[":skip:"],"image":{"thumbnails":[
                        {"url":"https://yt3.ggpht.com.example/icon"}]}}},
                    {"text":"!"}
                ]),
            ),
        ];
        let data =
            json!({"continuationContents":{"commentRepliesContinuation":{"contents":contents}}});
        let page = parse_page(&data, PageKind::Replies).expect("valid replies");
        let [one, two] = page.comments.as_slice() else {
            panic!("missing emoji reply")
        };
        assert_eq!(one.text, "👩🏾‍💻");
        assert!(one.runs().is_none());
        assert_eq!(two.text, "hi :猫::skip:!");
        assert_eq!(
            json!(two.runs()),
            json!([
                {"text":"hi "},{"text":":猫:","image":"https://yt3.ggpht.com/cat"},{"text":":skip:!"}
            ])
        );
    }

    /// Modern image offsets use UTF-16. Overlaps and split surrogate pairs leave text intact.
    // spec: docs/specs/youtube-source.spec.md#comments
    #[test]
    fn validates_modern_attachment_ranges_after_emoji() {
        let attachment = |start: u64, length: u64| {
            json!({
                "startIndex":start,"length":length,"element":{"type":{"imageType":{
                    "image":{"sources":[{"url":"https://yt3.googleusercontent.com/star"}]}
                }}}
            })
        };
        let mut response = fixture(include_str!("../../tests/fixtures/comments-modern.json"));
        let content = response.pointer_mut(
            "/frameworkUpdates/entityBatchUpdate/mutations/0/payload/commentEntityPayload/properties/content"
        ).expect("modern content");
        *content = json!({"content":"🌔 :star: hi","attachmentRuns":[
            attachment(1, 1), attachment(3, 6), attachment(4, 2), attachment(u64::MAX, 4)
        ]});
        let page = parse_page(&response, PageKind::TopLevel).expect("valid modern page");
        let first = page.comments.first().expect("first comment");
        assert_eq!(first.text, "🌔 :star: hi");
        assert_eq!(
            json!(first.runs()),
            json!([
                {"text":"🌔 "},{"text":":star:","image":"https://yt3.googleusercontent.com/star"},{"text":" hi"}
            ])
        );
    }

    /// Classic TV top-level comments keep order, isolate replies and expose reply/vote cursors.
    // spec: docs/specs/youtube-source.spec.md#comments
    #[test]
    fn maps_classic_comment_page_and_preserves_existing_contract() {
        let page = parse_page(
            &fixture(include_str!("../../tests/fixtures/comments.json")),
            PageKind::TopLevel,
        )
        .unwrap_or_else(|error| panic!("valid fixture: {error}"));
        let summary = page
            .comments
            .iter()
            .map(|comment| {
                (
                    comment.id.as_str(),
                    comment.author.as_deref(),
                    comment.text.as_str(),
                    comment.published.as_deref(),
                    comment.reply_cursor(),
                    comment.can_like(),
                    comment.can_unlike(),
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(
            summary,
            vec![
                (
                    "c1",
                    Some("Ada"),
                    "Hello there",
                    Some("2 days ago"),
                    Some("reply-token"),
                    true,
                    true,
                ),
                ("c2", None, "Second", None, None, false, false),
            ]
        );
        assert_eq!(page.next_page_token.as_deref(), Some("comments-next"));
        assert_eq!(CommentId("c1".into()).as_str(), "c1");
    }

    /// TV comments distinguish zero-reply detail panels from threads with replies, and honor
    /// disabled vote buttons even when a detail continuation is present.
    // spec: docs/specs/youtube-source.spec.md#comments
    #[test]
    fn parses_tv_comments_reply_cursors_and_vote_capabilities() {
        let page = parse_page(
            &fixture(include_str!("../../tests/fixtures/comments-tv.json")),
            PageKind::TopLevel,
        )
        .unwrap_or_else(|error| panic!("valid TV fixture: {error}"));
        assert_eq!(page.comments.len(), 4);
        assert_eq!(page.next_page_token.as_deref(), Some("tv-next-page-opaque"));

        let pinned = page
            .comments
            .first()
            .unwrap_or_else(|| panic!("missing pinned comment"));
        assert_eq!(pinned.id.as_str(), "tv-pinned");
        assert_eq!(pinned.is_liked(), Some(false));
        assert_eq!(pinned.reply_cursor(), None);
        assert!(pinned.can_like());
        assert!(pinned.can_unlike());

        let with_replies = page
            .comments
            .get(1)
            .unwrap_or_else(|| panic!("missing replies comment"));
        assert_eq!(with_replies.id.as_str(), "tv-with-replies");
        assert_eq!(with_replies.is_liked(), Some(true));
        assert_eq!(
            with_replies.reply_cursor(),
            Some("tv-detail-replies-opaque")
        );
        assert!(with_replies.can_like());
        assert!(with_replies.can_unlike());

        let direct = page
            .comments
            .get(2)
            .unwrap_or_else(|| panic!("missing direct comment"));
        assert_eq!(direct.id.as_str(), "tv-direct-vote");
        assert_eq!(direct.is_liked(), Some(false));
        assert_eq!(direct.reply_cursor(), None);
        assert!(direct.can_like());
        assert!(direct.can_unlike());

        let disabled = page
            .comments
            .get(3)
            .unwrap_or_else(|| panic!("missing disabled comment"));
        assert_eq!(disabled.id.as_str(), "tv-disabled-vote");
        assert_eq!(disabled.is_liked(), Some(false));
        assert!(!disabled.can_like());
        assert!(!disabled.can_unlike());
    }

    /// Accessibility-only reply count exposes the TV detail reply cursor; explicit zero does not.
    // spec: docs/specs/youtube-source.spec.md#comments
    #[test]
    fn reply_cursor_honors_accessibility_count_and_rejects_zero() {
        let a11y_replies = parse_page(
            &json!({
                "continuationContents": {
                    "itemSectionContinuation": {
                        "contents": [
                            {
                                "commentThreadRenderer": {
                                    "comment": {
                                        "commentRenderer": {
                                            "commentId": "a11y-has",
                                            "contentText": { "simpleText": "Has a11y count" },
                                            "repliesCount": {
                                                "accessibility": {
                                                    "accessibilityData": { "label": "3 replies" }
                                                }
                                            },
                                            "detailViewEndpoint": {
                                                "nextContinuationData": { "continuation": "a11y-cursor" }
                                            }
                                        }
                                    }
                                }
                            },
                            {
                                "commentThreadRenderer": {
                                    "comment": {
                                        "commentRenderer": {
                                            "commentId": "zero-replies",
                                            "contentText": { "simpleText": "Zero replies" },
                                            "replyCount": 0,
                                            "repliesCount": { "simpleText": "0" },
                                            "detailViewEndpoint": {
                                                "nextContinuationData": { "continuation": "zero-cursor" }
                                            }
                                        }
                                    }
                                }
                            }
                        ]
                    }
                }
            }),
            PageKind::TopLevel,
        )
        .unwrap_or_else(|error| panic!("valid a11y fixture: {error}"));
        assert_eq!(
            a11y_replies
                .comments
                .first()
                .and_then(Comment::reply_cursor),
            Some("a11y-cursor")
        );
        assert_eq!(
            a11y_replies.comments.get(1).and_then(Comment::reply_cursor),
            None
        );
    }

    /// TV reply pagination skips the active parent comment, keeps replies in order and
    /// preserves vote capabilities on replies.
    // spec: docs/specs/youtube-source.spec.md#comments
    #[test]
    fn paginates_tv_replies_without_repeating_parent_comment() {
        let mut seen = Vec::new();
        let page = load_comment_page(
            "tv-detail-replies-opaque",
            PageKind::Replies,
            |path, body| {
                seen.push((path.to_owned(), body));
                Ok(fixture(include_str!(
                    "../../tests/fixtures/comments-tv-replies.json"
                )))
            },
        )
        .unwrap_or_else(|error| panic!("valid TV replies fixture: {error}"));

        assert_eq!(
            seen,
            vec![(
                "next".to_owned(),
                json!({ "continuation": "tv-detail-replies-opaque" })
            )]
        );
        assert_eq!(
            page.comments
                .iter()
                .map(|reply| (
                    reply.id.as_str(),
                    reply.text.as_str(),
                    reply.is_liked(),
                    reply.can_like(),
                    reply.can_unlike(),
                ))
                .collect::<Vec<_>>(),
            vec![
                ("tv-reply-1", "First reply", Some(false), true, true),
                ("tv-reply-2", "Second reply", None, true, true),
            ]
        );
        assert_eq!(
            page.next_page_token.as_deref(),
            Some("tv-replies-next-opaque")
        );
    }

    /// Modern `commentViewModel` + `entityBatchUpdate` responses decode top-level comments,
    /// reply cursors, partial vote capabilities and bare `commentViewModel` replies.
    // spec: docs/specs/youtube-source.spec.md#comments
    #[test]
    fn parses_modern_comments_and_replies() {
        let page = parse_page(
            &fixture(include_str!("../../tests/fixtures/comments-modern.json")),
            PageKind::TopLevel,
        )
        .unwrap_or_else(|error| panic!("valid modern fixture: {error}"));
        assert_eq!(page.comments.len(), 2);
        assert_eq!(
            page.next_page_token.as_deref(),
            Some("mod-next-page-opaque")
        );

        let first = page
            .comments
            .first()
            .unwrap_or_else(|| panic!("missing first modern comment"));
        assert_eq!(first.id.as_str(), "mod-1");
        assert_eq!(first.author.as_deref(), Some("@modern1"));
        assert_eq!(first.text, "Modern top comment");
        assert_eq!(first.published.as_deref(), Some("4 hours ago"));
        assert_eq!(first.is_liked(), Some(false));
        assert_eq!(first.reply_cursor(), Some("mod-1-replies-opaque"));
        assert!(first.can_like());
        assert!(first.can_unlike());

        let second = page
            .comments
            .get(1)
            .unwrap_or_else(|| panic!("missing second modern comment"));
        assert_eq!(second.id.as_str(), "mod-2");
        assert_eq!(second.is_liked(), Some(true));
        assert_eq!(second.reply_cursor(), None);
        assert!(second.can_like());
        assert!(!second.can_unlike());

        let replies = parse_page(
            &fixture(include_str!(
                "../../tests/fixtures/comments-modern-replies.json"
            )),
            PageKind::Replies,
        )
        .unwrap_or_else(|error| panic!("valid modern replies fixture: {error}"));
        assert_eq!(
            replies
                .comments
                .iter()
                .map(|reply| (
                    reply.id.as_str(),
                    reply.text.as_str(),
                    reply.is_liked(),
                    reply.can_like(),
                    reply.can_unlike(),
                ))
                .collect::<Vec<_>>(),
            vec![
                ("mod-reply-1", "Modern reply body", Some(true), true, true),
                ("mod-reply-2", "Disabled modern reply", None, false, false),
            ]
        );
        assert_eq!(
            replies.next_page_token.as_deref(),
            Some("mod-replies-page2-opaque")
        );
    }

    /// Classic `commentRepliesContinuation` responses decode bare replies and page tokens.
    // spec: docs/specs/youtube-source.spec.md#comments
    #[test]
    fn parses_comment_replies_continuation_root() {
        let response = json!({
            "continuationContents": {
                "commentRepliesContinuation": {
                    "contents": [
                        {
                            "commentRenderer": {
                                "commentId": "r-bare",
                                "authorText": { "simpleText": "@reply" },
                                "contentText": { "simpleText": "Bare reply" }
                            }
                        }
                    ],
                    "continuations": [
                        { "nextContinuationData": { "continuation": "bare-next-opaque" } }
                    ]
                }
            }
        });
        let page = parse_page(&response, PageKind::Replies)
            .unwrap_or_else(|error| panic!("valid replies continuation: {error}"));
        assert_eq!(page.comments.len(), 1);
        assert_eq!(
            page.comments.first().map(|comment| comment.id.as_str()),
            Some("r-bare")
        );
        assert_eq!(page.next_page_token.as_deref(), Some("bare-next-opaque"));
    }

    /// Direct and TV-deferred comment/reply like and unlike actions send only provider-issued
    /// tokens to `comment/perform_comment_action` and require `STATUS_SUCCEEDED`.
    // spec: docs/specs/youtube-source.spec.md#comments
    #[test]
    fn executes_direct_and_deferred_like_and_unlike_actions() {
        let tv_page = parse_page(
            &fixture(include_str!("../../tests/fixtures/comments-tv.json")),
            PageKind::TopLevel,
        )
        .unwrap_or_else(|error| panic!("valid TV fixture: {error}"));
        let direct = tv_page
            .comments
            .get(2)
            .unwrap_or_else(|| panic!("missing direct comment"));
        let deferred = tv_page
            .comments
            .get(1)
            .unwrap_or_else(|| panic!("missing deferred comment"));

        let mut direct_calls = Vec::new();
        apply_comment_like(direct, true, |path, body| {
            direct_calls.push((path.to_owned(), body));
            Ok(json!({ "actionResults": [{ "status": "STATUS_SUCCEEDED" }] }))
        })
        .unwrap_or_else(|error| panic!("direct like failed: {error}"));
        apply_comment_like(direct, false, |path, body| {
            direct_calls.push((path.to_owned(), body));
            Ok(json!({ "actionResults": [{ "status": "STATUS_SUCCEEDED" }] }))
        })
        .unwrap_or_else(|error| panic!("direct unlike failed: {error}"));
        assert_eq!(
            direct_calls,
            vec![
                (
                    "comment/perform_comment_action".to_owned(),
                    json!({ "actions": ["act-like-direct-opaque"] })
                ),
                (
                    "comment/perform_comment_action".to_owned(),
                    json!({ "actions": ["act-unlike-direct-opaque"] })
                ),
            ]
        );

        let mut queued = VecDeque::from(vec![
            Ok(fixture(include_str!(
                "../../tests/fixtures/comments-tv-replies.json"
            ))),
            Ok(json!({ "actionResults": [{ "status": "STATUS_SUCCEEDED" }] })),
        ]);
        let mut deferred_calls = Vec::new();
        apply_comment_like(deferred, false, |path, body| {
            deferred_calls.push((path.to_owned(), body));
            queued
                .pop_front()
                .unwrap_or_else(|| panic!("unexpected request: {path}"))
        })
        .unwrap_or_else(|error| panic!("deferred unlike failed: {error}"));
        assert_eq!(
            deferred_calls,
            vec![
                (
                    "next".to_owned(),
                    json!({ "continuation": "tv-detail-replies-opaque" })
                ),
                (
                    "comment/perform_comment_action".to_owned(),
                    json!({ "actions": ["act-unlike-resolved-opaque"] })
                ),
            ]
        );
    }

    /// Unsupported votes, mismatched TV detail responses, failed `actionResults` and provider
    /// errors fail cleanly without issuing invalid mutations.
    // spec: docs/specs/youtube-source.spec.md#comments
    #[test]
    fn rejects_unsupported_votes_mismatched_detail_and_failed_action_results() {
        let modern = parse_page(
            &fixture(include_str!("../../tests/fixtures/comments-modern.json")),
            PageKind::TopLevel,
        )
        .unwrap_or_else(|error| panic!("valid modern fixture: {error}"));
        let like_only = modern
            .comments
            .get(1)
            .unwrap_or_else(|| panic!("missing like-only comment"));
        assert_eq!(
            apply_comment_like(like_only, false, |_, _| {
                panic!("unsupported unlike must not send a request")
            }),
            Err(SourceError::InvalidResponse)
        );

        let tv_page = parse_page(
            &fixture(include_str!("../../tests/fixtures/comments-tv.json")),
            PageKind::TopLevel,
        )
        .unwrap_or_else(|error| panic!("valid TV fixture: {error}"));
        let disabled = tv_page
            .comments
            .get(3)
            .unwrap_or_else(|| panic!("missing disabled comment"));
        assert_eq!(
            apply_comment_like(disabled, true, |_, _| {
                panic!("disabled vote must not send a request")
            }),
            Err(SourceError::InvalidResponse)
        );

        let pinned = tv_page
            .comments
            .first()
            .unwrap_or_else(|| panic!("missing pinned comment"));
        // Returning the detail response for `tv-with-replies` when voting on `tv-pinned`
        // must fail before any mutation is sent.
        let mut detail_requests = 0_u8;
        assert_eq!(
            apply_comment_like(pinned, true, |path, _| {
                assert_eq!(path, "next", "mismatch must stop before comment action");
                detail_requests = detail_requests.saturating_add(1);
                Ok(fixture(include_str!(
                    "../../tests/fixtures/comments-tv-replies.json"
                )))
            }),
            Err(SourceError::InvalidResponse)
        );
        assert_eq!(detail_requests, 1);

        let direct = tv_page
            .comments
            .get(2)
            .unwrap_or_else(|| panic!("missing direct comment"));
        for bad_response in [
            json!({ "actionResults": [{ "status": "STATUS_FAILED" }] }),
            json!({ "actionResults": [] }),
            json!({}),
            json!({ "error": { "code": 400 }, "actionResults": [{ "status": "STATUS_SUCCEEDED" }] }),
        ] {
            assert_eq!(
                apply_comment_like(direct, true, |_, _| Ok(bad_response.clone())),
                Err(SourceError::InvalidResponse)
            );
        }

        assert_eq!(
            apply_comment_like(direct, true, |_, _| Err(SourceError::Unauthorized)),
            Err(SourceError::Unauthorized)
        );
    }

    /// Blank cursors, unrecognized roots, header-only responses and provider errors are rejected.
    // spec: docs/specs/youtube-source.spec.md#comments
    #[test]
    fn validates_cursors_and_provider_roots() {
        for kind in [PageKind::TopLevel, PageKind::Replies] {
            assert_eq!(
                load_comment_page("   ", kind, |_, _| panic!("blank cursor must not dispatch")),
                Err(SourceError::InvalidQuery)
            );
            for invalid in [
                json!({}),
                json!([]),
                json!({ "error": { "code": 500 } }),
                json!({
                    "onResponseReceivedEndpoints": [
                        { "reloadContinuationItemsCommand": { "slot": "RELOAD_CONTINUATION_SLOT_HEADER" } }
                    ]
                }),
                json!({ "continuationContents": { "itemSectionContinuation": { "contents": "bad" } } }),
            ] {
                assert_eq!(
                    parse_page(&invalid, kind),
                    Err(SourceError::InvalidResponse),
                    "expected InvalidResponse for {invalid}"
                );
            }
        }

        // Legitimate empty body is distinct from an unrecognized root.
        let empty = parse_page(
            &json!({
                "onResponseReceivedEndpoints": [
                    { "reloadContinuationItemsCommand": { "slot": "RELOAD_CONTINUATION_SLOT_BODY" } }
                ]
            }),
            PageKind::TopLevel,
        )
        .unwrap_or_else(|error| panic!("empty body must succeed: {error}"));
        assert_eq!(empty.comments, []);
        assert_eq!(empty.next_page_token, None);

        // Watch-next panel detection distinguishes disabled comments from error payloads.
        let modern_panel = json!({
            "engagementPanels": [
                {
                    "engagementPanelSectionListRenderer": {
                        "identifier": { "tag": "comment-item-section" },
                        "header": {
                            "engagementPanelTitleHeaderRenderer": {
                                "menu": {
                                    "sortFilterSubMenuRenderer": {
                                        "subMenuItems": [
                                            { "serviceEndpoint": { "continuationCommand": { "token": "modern-top-opaque" } } }
                                        ]
                                    }
                                }
                            }
                        }
                    }
                }
            ]
        });
        assert_eq!(
            comments_token(&modern_panel),
            Ok(Some("modern-top-opaque".to_owned()))
        );
        assert_eq!(comments_token(&json!({ "engagementPanels": [] })), Ok(None));
        assert_eq!(
            comments_token(&json!({ "error": { "code": 503 } })),
            Err(SourceError::InvalidResponse)
        );

        let video = VideoId::try_from("dQw4w9WgXcQ").unwrap_or_else(|_| panic!("valid id"));
        assert_eq!(
            load_comments(&video, |_, _| Ok(json!({ "engagementPanels": [] }))),
            Ok(Comments::Disabled)
        );
        assert_eq!(
            load_comments(&video, |_, _| Err(SourceError::Http(503))),
            Err(SourceError::Http(503))
        );
    }

    /// Opaque continuation and action tokens must never appear in `Debug` output.
    // spec: docs/specs/youtube-source.spec.md#comments
    #[test]
    fn debug_redacts_opaque_tokens() {
        let comment = Comment {
            id: CommentId("c-debug".to_owned()),
            author: Some("@ada".to_owned()),
            text: "Visible text".to_owned(),
            runs: Vec::new(),
            published: Some("1 hour ago".to_owned()),
            is_liked: Some(false),
            reply_cursor: Some("secret-reply-cursor".to_owned()),
            vote: CommentVote::Direct {
                like: Some("secret-like-token".to_owned()),
                unlike: Some("secret-unlike-token".to_owned()),
            },
        };
        let deferred = Comment {
            id: CommentId("c-deferred".to_owned()),
            author: None,
            text: "Deferred".to_owned(),
            runs: Vec::new(),
            published: None,
            is_liked: None,
            reply_cursor: None,
            vote: CommentVote::Deferred("secret-detail-token".to_owned()),
        };
        let page = CommentPage {
            comments: vec![comment, deferred],
            next_page_token: Some("secret-page-token".to_owned()),
        };
        let rendered = format!("{:?}", Comments::Page(page));
        for secret in [
            "secret-reply-cursor",
            "secret-like-token",
            "secret-unlike-token",
            "secret-detail-token",
            "secret-page-token",
        ] {
            assert!(
                !rendered.contains(secret),
                "debug output leaked opaque token {secret}: {rendered}"
            );
        }
        assert!(rendered.contains("c-debug"));
        assert!(rendered.contains("Visible text"));
    }
}
