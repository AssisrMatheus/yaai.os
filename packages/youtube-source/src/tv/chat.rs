//! Signed-in TV chat. Keep identifiers and continuation tokens out of diagnostics.
//! spec: docs/specs/youtube-source.spec.md#live-chat

use super::{
    AccessToken, Body, INNERTUBE_LIMIT, INNERTUBE_URL, REQUEST_TIMEOUT, Request, SourceError,
    TV_CLIENT_NAME, TV_CLIENT_VERSION, TV_USER_AGENT, VideoId, decode_success, perform, renderers,
    text,
};
use crate::YouTubeClient;
use serde_json::{Value, json};

/// A snapshot of recent public chat messages in provider order.
pub struct LiveChatPage {
    /// Public owner of the selected broadcast, supplied on discovery only.
    pub channel: Option<String>,
    /// Message identity, author and plain text, including emoji fallbacks.
    pub rows: Vec<LiveChatMessage>,
    /// The next opaque poll capability. Absent when the chat has ended.
    pub cursor: Option<String>,
    /// Minimum delay before polling again.
    pub delay_ms: u64,
}

impl std::fmt::Debug for LiveChatPage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LiveChatPage")
            .field("messages", &self.rows.len())
            .field("more", &self.cursor.is_some())
            .finish_non_exhaustive()
    }
}

/// Discovery and polling share the TV suggestions layout.
enum ChatRequest<'a> {
    /// Request the conversation bar for this broadcast.
    Discover(&'a VideoId),
    /// Continue with a provider-supplied cursor.
    Poll(&'a str),
}

impl ChatRequest<'_> {
    /// Send only the selected video or its continuation.
    fn body(&self) -> Value {
        let (key, value) = match self {
            Self::Discover(video) => ("videoId", video.as_str()),
            Self::Poll(cursor) => ("continuation", *cursor),
        };
        json!({
            (key):value,
            "context":{"client":{
                "clientName":TV_CLIENT_NAME, "clientVersion":TV_CLIENT_VERSION,
                "clientScreen":"WATCH", "userAgent":TV_USER_AGENT,
                "tvAppInfo":{"appQuality":"TV_APP_QUALITY_FULL_ANIMATION","zylonLeftNav":true},
                "webpSupport":false, "animatedWebpSupport":true
            }}
        })
    }

    /// Leave the layout of unrelated TV requests unchanged.
    // spec: docs/specs/youtube-source.spec.md#live-chat
    fn send(&self, token: &AccessToken) -> Result<Value, SourceError> {
        let path = match self {
            Self::Discover(_) => "next",
            Self::Poll(_) => "live_chat/get_live_chat",
        };
        let body = serde_json::to_vec(&self.body()).map_err(|_| SourceError::InvalidResponse)?;
        let response = perform(&Request {
            endpoint: &format!("{INNERTUBE_URL}{path}?prettyPrint=false"),
            body: Some(Body::Json(&body)),
            bearer: Some(&token.bearer),
            page: token.page.as_deref(),
            user_agent: Some(TV_USER_AGENT),
            timeout: REQUEST_TIMEOUT,
            limit: INNERTUBE_LIMIT,
        })?;
        decode_success(&response)
    }
}

/// Keep the provider's delay paired with its first nonblank live cursor.
fn continuation<'a>(chat: &'a Value, kinds: &[&str]) -> Option<(&'a str, &'a Value)> {
    chat.get("continuations")?
        .as_array()?
        .iter()
        .find_map(|entry| {
            kinds.iter().find_map(|kind| {
                let data = entry.get(*kind)?;
                let cursor = data.get("continuation")?.as_str()?;
                (!cursor.trim().is_empty()).then_some((cursor, data))
            })
        })
}

/// Read an initial capability from the selected video's conversation bar.
fn initial_cursor(next: &Value) -> Option<&str> {
    renderers(next, "conversationBar")
        .into_iter()
        .find_map(|bar| {
            continuation(bar.get("liveChatRenderer")?, &["reloadContinuationData"])
                .map(|(cursor, _)| cursor)
        })
}

/// Bounded display data. Never include the message in diagnostic output.
#[derive(serde::Serialize)]
pub struct LiveChatMessage {
    /// Deduplication key.
    id: String,
    /// Display name.
    author: String,
    /// Membership or role labels.
    badges: Vec<ChatRun>,
    /// Ordered text and emoji.
    runs: Vec<ChatRun>,
}

impl std::fmt::Debug for LiveChatMessage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LiveChatMessage").finish_non_exhaustive()
    }
}

/// Keep text available for screen readers even when artwork loads.
#[derive(serde::Serialize)]
struct ChatRun {
    /// Accessible text or emoji shortcut.
    text: String,
    /// Optional public image URL.
    #[serde(skip_serializing_if = "Option::is_none")]
    image: Option<String>,
}

/// Restrict artwork to public `YouTube` image hosts.
pub(super) fn image(icon: &Value) -> Option<String> {
    artwork(icon, false)
}

/// Only the static emoji directory is public on the watch host.
fn standard_emoji(url: &str) -> bool {
    let Some((version, name)) = url
        .strip_prefix("https://www.youtube.com/s/gaming/emoji/")
        .and_then(|path| path.split_once('/'))
    else {
        return false;
    };
    !version.is_empty()
        && version.bytes().all(|byte| byte.is_ascii_hexdigit())
        && name
            .strip_prefix("emoji_u")
            .and_then(|name| name.strip_suffix(".png"))
            .is_some_and(|codes| {
                codes.split('_').all(|code| {
                    !code.is_empty() && code.bytes().all(|byte| byte.is_ascii_hexdigit())
                })
            })
}

/// Only live emoji may reference the standard emoji PNG collection.
fn artwork(icon: &Value, live_emoji: bool) -> Option<String> {
    icon.get("thumbnails")
        .or_else(|| icon.get("sources"))?
        .as_array()?
        .iter()
        .rev()
        .find_map(|item| {
            let url = item.get("url")?.as_str()?;
            (url.len() <= 2048
                && (url.starts_with("https://yt3.ggpht.com/")
                    || url.starts_with("https://yt3.googleusercontent.com/")
                    || (live_emoji && standard_emoji(url))))
            .then(|| url.to_owned())
        })
}

/// Prefer Unicode to shortcodes and readable labels to opaque channel IDs.
pub(super) fn emoji_label(emoji: &Value) -> Option<&str> {
    let id = emoji
        .get("emojiId")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty());
    id.filter(|text| !text.is_ascii())
        .or_else(|| {
            emoji
                .get("shortcuts")?
                .as_array()?
                .iter()
                .filter_map(Value::as_str)
                .find(|s| !s.trim().is_empty())
        })
        .or_else(|| {
            emoji
                .pointer("/image/accessibility/accessibilityData/label")?
                .as_str()
                .filter(|s| !s.trim().is_empty())
        })
        .or(id)
}

/// Ignore advertisements and other non-message actions.
fn message(action: &Value) -> Option<LiveChatMessage> {
    let row = action.pointer("/addChatItemAction/item/liveChatTextMessageRenderer")?;
    let id = row
        .get("id")?
        .as_str()
        .filter(|id| !id.is_empty() && id.len() <= 512)?;
    let author = text(row.get("authorName"))?.chars().take(100).collect();
    let badges = row
        .get("authorBadges")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .take(4)
        .filter_map(|item| {
            let badge = item.get("liveChatAuthorBadgeRenderer")?;
            let label = badge
                .get("tooltip")
                .or_else(|| badge.pointer("/accessibility/accessibilityData/label"))?
                .as_str()?;
            Some(ChatRun {
                text: label.chars().take(60).collect(),
                image: badge.get("customThumbnail").and_then(image),
            })
        })
        .collect();
    let mut runs = Vec::new();
    let mut remaining = 500;
    for run in row.pointer("/message/runs")?.as_array()?.iter().take(64) {
        let emoji = run.get("emoji");
        let Some(value) = emoji
            .and_then(emoji_label)
            .or_else(|| run.get("text")?.as_str())
        else {
            continue;
        };
        let text: String = value.chars().take(remaining).collect();
        remaining = remaining.saturating_sub(text.chars().count());
        runs.push(ChatRun {
            text,
            image: emoji.and_then(|item| artwork(item.get("image")?, true)),
        });
        if remaining == 0 {
            break;
        }
    }
    runs.iter()
        .any(|run| !run.text.trim().is_empty())
        .then(|| LiveChatMessage {
            id: id.to_owned(),
            author,
            badges,
            runs,
        })
}

/// Limit each UI delivery to the visible history budget.
fn page(result: &Value) -> Result<LiveChatPage, SourceError> {
    let chat = result
        .pointer("/continuationContents/liveChatContinuation")
        .filter(|value| value.is_object())
        .ok_or(SourceError::InvalidResponse)?;
    let mut rows: Vec<_> = chat
        .get("actions")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .rev()
        .filter_map(message)
        .take(100)
        .collect();
    rows.reverse();
    let next = continuation(
        chat,
        &["timedContinuationData", "invalidationContinuationData"],
    );
    Ok(LiveChatPage {
        channel: None,
        rows,
        cursor: next.map(|(cursor, _)| cursor.to_owned()),
        delay_ms: next
            .and_then(|(_, data)| data.get("timeoutMs"))
            .and_then(Value::as_u64)
            .unwrap_or(5000)
            .max(1000),
    })
}

impl YouTubeClient {
    /// Read a broadcast's live messages, starting at its TV watch-next cursor.
    ///
    /// # Errors
    /// Returns transport, authorization or invalid response failures.
    // spec: docs/specs/youtube-source.spec.md#live-chat
    pub fn live_chat(
        &self,
        token: &AccessToken,
        video: &VideoId,
        cursor: Option<&str>,
    ) -> Result<LiveChatPage, SourceError> {
        let next;
        let mut channel = None;
        let continuation = if let Some(cursor) = cursor {
            cursor
        } else {
            next = ChatRequest::Discover(video).send(token)?;
            let Some(initial) = initial_cursor(&next) else {
                return Ok(LiveChatPage {
                    channel: None,
                    rows: Vec::new(),
                    cursor: None,
                    delay_ms: 0,
                });
            };
            channel = super::actions::chat_owner(&next, video);
            initial
        };
        let mut result = page(&ChatRequest::Poll(continuation).send(token)?)?;
        result.channel = channel;
        Ok(result)
    }
}

#[cfg(test)]
mod tests {
    //! Offline TV envelopes for cursor and chat projection.
    use super::{ChatRequest, VideoId, initial_cursor, page};
    use serde_json::json;

    /// A chat open requests the TV conversation bar for the selected video only.
    #[test]
    fn requests_tv_watch_layout() {
        let body = ChatRequest::Discover(&VideoId::try_from("broadcast").expect("video")).body();
        let poll = ChatRequest::Poll("cursor").body();
        assert_eq!(body["context"], poll["context"]);
        assert_eq!(poll["continuation"], "cursor");
        assert!(poll.get("videoId").is_none());
        assert_eq!(body["videoId"], "broadcast");
        let client = &body["context"]["client"];
        assert_eq!(client["clientName"], "TVHTML5");
        assert_eq!(client["clientScreen"], "WATCH");
        assert_eq!(
            client["tvAppInfo"]["appQuality"],
            "TV_APP_QUALITY_FULL_ANIMATION"
        );
    }

    /// Unknown entries and empty cursors cannot hide the next live page.
    #[test]
    fn skips_unusable_continuations() {
        let next = json!({"conversationBar":{"liveChatRenderer":{"continuations":[
            {}, {"reloadContinuationData":{"continuation":"first"}}]}}});
        assert_eq!(initial_cursor(&next), Some("first"));
        let result = json!({"continuationContents":{"liveChatContinuation":{"continuations":[
            {"timedContinuationData":{"continuation":" "}},
            {"invalidationContinuationData":{"continuation":"second","timeoutMs":2600}}]}}});
        let parsed = page(&result).expect("chat");
        assert_eq!(parsed.cursor.as_deref(), Some("second"));
        assert_eq!(parsed.delay_ms, 2600);
    }

    #[test]
    fn preserves_live_emoji_alongside_plain_emote_codes() {
        let heart = "https://www.youtube.com/s/gaming/emoji/828cb648/emoji_u2764.png";
        let action = json!({"addChatItemAction":{"item":{"liveChatTextMessageRenderer":{
            "id":"1","authorName":{"simpleText":"A"},
            "message":{"runs":[
                {"emoji":{"emojiId":"❤","shortcuts":[":heart:"],"image":{"thumbnails":[{"url":heart}]}}},
                {"text":" OMEGALUL "},
                {"emoji":{"emojiId":"👩🏾‍💻"}},
                {"emoji":{"emojiId":"channel/id","shortcuts":["",":hi:"],"image":{"sources":[{"url":"https://yt3.ggpht.com/hi"}]}}}
            ]}
        }}}});
        let item = super::message(&action).expect("mixed message");
        assert_eq!(
            json!(item.runs),
            json!([
                {"text":"❤","image":heart},{"text":" OMEGALUL "},{"text":"👩🏾‍💻"},
                {"text":":hi:","image":"https://yt3.ggpht.com/hi"}
            ])
        );
        assert!(super::image(&json!({"thumbnails":[{"url":heart}]})).is_none());
    }

    #[test]
    fn emoji_only_chat_keeps_accessible_text_without_unsafe_artwork() {
        let action = json!({"addChatItemAction":{"item":{"liveChatTextMessageRenderer":{
            "id":"2","authorName":{"simpleText":"A"},
            "message":{"runs":[{"emoji":{"image":{
                "accessibility":{"accessibilityData":{"label":"wave"}},
                "thumbnails":[{"url":"https://www.youtube.com/s/gaming/emoji/../emoji_u270b.png"}]
            }}}]}
        }}}});
        let item = super::message(&action).expect("emoji only");
        assert_eq!(json!(item.runs), json!([{"text":"wave"}]));
    }

    #[test]
    fn preserves_native_artwork_and_rejects_foreign_hosts() {
        let action = json!({"addChatItemAction":{"item":{"liveChatTextMessageRenderer":{
            "id":"1","authorName":{"simpleText":"A"},
            "authorBadges":[{"liveChatAuthorBadgeRenderer":{"tooltip":"Member","customThumbnail":{
                "thumbnails":[{"url":"https://yt3.ggpht.com/member"}]}}}],
            "message":{"runs":[{"emoji":{"shortcuts":[":wave:"],"image":{"thumbnails":[
                {"url":"https://yt3.ggpht.com.evil.example/icon"}]}}}]}
        }}}});
        let item = super::message(&action).expect("message");
        assert_eq!(
            json!(item.badges),
            json!([{"text":"Member","image":"https://yt3.ggpht.com/member"}])
        );
        assert_eq!(json!(item.runs), json!([{"text":":wave:"}]));
    }

    #[test]
    fn reads_live_messages_and_respects_provider_delay() {
        let next = json!({"conversationBar":{"liveChatRenderer":{"continuations":[
            {"reloadContinuationData":{"continuation":"first"}}]}}});
        assert_eq!(initial_cursor(&next), Some("first"));
        let result = json!({"continuationContents":{"liveChatContinuation":{
            "actions":[{"ad":{}},{"addChatItemAction":{"item":{"liveChatTextMessageRenderer":{
                "id":"x","authorName":{"simpleText":"Jo"},"message":{"runs":[
                    {"text":"Hello "},{"emoji":{"emojiId":"🌱","shortcuts":[":seedling:"]}}]}}}}}],
            "continuations":[{"invalidationContinuationData":{"continuation":"next","timeoutMs":6123}}]}}});
        let parsed = page(&result).expect("chat");
        assert_eq!(
            json!(parsed.rows),
            json!([{"id":"x","author":"Jo","badges":[],
            "runs":[{"text":"Hello "},{"text":"🌱"}]}])
        );
        assert_eq!(parsed.cursor.as_deref(), Some("next"));
        assert_eq!(parsed.delay_ms, 6123);
        assert!(page(&json!({})).is_err());
    }
}
