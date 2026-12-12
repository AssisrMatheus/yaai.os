//! Signed-in TV chat. Keep identifiers and continuation tokens out of diagnostics.
//! spec: docs/specs/youtube-source.spec.md#live-chat

use super::{
    AccessToken, Body, INNERTUBE_LIMIT, INNERTUBE_URL, REQUEST_TIMEOUT, Request, SourceError,
    TV_CLIENT_NAME, TV_CLIENT_VERSION, TV_USER_AGENT, VideoId, decode_success, innertube, perform,
    renderers, text,
};
use crate::YouTubeClient;
use serde_json::{Value, json};

/// A snapshot of recent public chat messages in provider order.
pub struct LiveChatPage {
    /// Message identity, author and plain text, including emoji fallbacks.
    pub rows: Vec<(String, String, String)>,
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

/// Match the TV legacy browse layout that exposes the live chat key.
// spec: docs/specs/youtube-source.spec.md#live-chat
fn watch_body(video: &VideoId) -> Value {
    json!({
        "videoId":video.as_str(),
        "context":{"client":{
            "clientName":TV_CLIENT_NAME, "clientVersion":TV_CLIENT_VERSION,
            "clientScreen":"WATCH", "userAgent":TV_USER_AGENT,
            "tvAppInfo":{"appQuality":"TV_APP_QUALITY_LIMITED_ANIMATION","zylonLeftNav":true}
        }}
    })
}

/// Request the conversation bar without changing the browse layout of other TV calls.
// spec: docs/specs/youtube-source.spec.md#live-chat
fn watch_next(token: &AccessToken, video: &VideoId) -> Result<Value, SourceError> {
    let body = serde_json::to_vec(&watch_body(video)).map_err(|_| SourceError::InvalidResponse)?;
    let response = perform(&Request {
        endpoint: &format!("{INNERTUBE_URL}next?prettyPrint=false"),
        body: Some(Body::Json(&body)),
        bearer: Some(&token.bearer),
        user_agent: Some(TV_USER_AGENT),
        timeout: REQUEST_TIMEOUT,
        limit: INNERTUBE_LIMIT,
    })?;
    decode_success(&response)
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

/// Ignore advertisements and other non-message actions.
fn message(action: &Value) -> Option<(String, String, String)> {
    let row = action.pointer("/addChatItemAction/item/liveChatTextMessageRenderer")?;
    let id = row
        .get("id")?
        .as_str()
        .filter(|id| !id.is_empty() && id.len() <= 512)?;
    let author = text(row.get("authorName"))?.chars().take(100).collect();
    let body: String = row
        .pointer("/message/runs")?
        .as_array()?
        .iter()
        .filter_map(|run| {
            run.get("text")
                .or_else(|| run.pointer("/emoji/shortcuts/0"))
                .or_else(|| run.pointer("/emoji/emojiId"))
                .and_then(Value::as_str)
        })
        .flat_map(str::chars)
        .take(500)
        .collect();
    (!body.trim().is_empty()).then(|| (id.to_owned(), author, body))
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
        let continuation = if let Some(cursor) = cursor {
            cursor
        } else {
            next = watch_next(token, video)?;
            let Some(initial) = initial_cursor(&next) else {
                return Ok(LiveChatPage {
                    rows: Vec::new(),
                    cursor: None,
                    delay_ms: 0,
                });
            };
            initial
        };
        page(&innertube(
            token,
            "live_chat/get_live_chat",
            json!({"continuation":continuation}),
        )?)
    }
}

#[cfg(test)]
mod tests {
    //! Offline TV envelopes for cursor and chat projection.
    use super::{VideoId, initial_cursor, page, watch_body};
    use serde_json::json;

    /// A chat open requests the TV conversation bar for the selected video only.
    #[test]
    fn requests_tv_watch_layout() {
        let body = watch_body(&VideoId::try_from("broadcast").expect("video"));
        assert_eq!(body["videoId"], "broadcast");
        let client = &body["context"]["client"];
        assert_eq!(client["clientName"], "TVHTML5");
        assert_eq!(client["clientScreen"], "WATCH");
        assert_eq!(
            client["tvAppInfo"]["appQuality"],
            "TV_APP_QUALITY_LIMITED_ANIMATION"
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
    fn reads_live_messages_and_respects_provider_delay() {
        let next = json!({"conversationBar":{"liveChatRenderer":{"continuations":[
            {"reloadContinuationData":{"continuation":"first"}}]}}});
        assert_eq!(initial_cursor(&next), Some("first"));
        let result = json!({"continuationContents":{"liveChatContinuation":{
            "actions":[{"ad":{}},{"addChatItemAction":{"item":{"liveChatTextMessageRenderer":{
                "id":"x","authorName":{"simpleText":"Jo"},"message":{"runs":[
                    {"text":"Hello "},{"emoji":{"emojiId":"🌱"}}]}}}}}],
            "continuations":[{"invalidationContinuationData":{"continuation":"next","timeoutMs":6123}}]}}});
        let parsed = page(&result).expect("chat");
        assert_eq!(parsed.rows, [("x".into(), "Jo".into(), "Hello 🌱".into())]);
        assert_eq!(parsed.cursor.as_deref(), Some("next"));
        assert_eq!(parsed.delay_ms, 6123);
        assert!(page(&json!({})).is_err());
    }
}
