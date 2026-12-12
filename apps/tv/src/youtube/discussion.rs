//! Keep comment continuations and action tokens inside the account worker.
//! screen: docs/screens/youtube-home.screen.md#tv-discussion
use super::{Account, SourceError, VideoId};
use serde_json::{Value, json};
use yaai_youtube_source::{CommentPage, Comments};

/// Two active lists, their exact parent video and no presentation references.
pub(super) struct Discussion {
    /// A late action cannot target a new recording.
    video: VideoId,
    /// Current page of top-level threads.
    top: CommentPage,
    /// Replies to the selected parent.
    replies: Option<CommentPage>,
}

/// Return only renderable content and the capability for an explicit vote.
// spec: docs/specs/youtube-source.spec.md#comments
fn render(page: &CommentPage, replies: bool) -> Value {
    let rows = page
        .comments
        .iter()
        .map(|row| {
            let vote = match row.is_liked() {
                Some(true) if row.can_unlike() => Some(false),
                Some(false) | None if row.can_like() => Some(true),
                _ => None,
            };
            let mut item = json!({"author":row.author,"body":row.text,"published":row.published,
            "replies":!replies && row.reply_cursor().is_some(),"vote":vote});
            if let Some(runs) = row.runs()
                && let Some(fields) = item.as_object_mut()
            {
                let _ = fields.insert("runs".into(), json!(runs));
            }
            item
        })
        .collect::<Vec<_>>();
    json!({"rows":rows,"more":page.next_page_token.is_some(),"replies":replies})
}

impl Account {
    /// Resolve actions only against the current recording and provider-issued cursors.
    pub(super) fn discuss(
        &mut self,
        action: i32,
        index: i32,
        input: &str,
    ) -> Result<Value, SourceError> {
        let invalid = SourceError::InvalidResponse;
        let video = VideoId::try_from(input)?;
        if action == 20 {
            self.discussion = None;
            let Comments::Page(top) = self.client.comments(&self.token, &video)? else {
                return Ok(json!({"disabled":true}));
            };
            let reply = render(&top, false);
            self.discussion = Some(Discussion {
                video,
                top,
                replies: None,
            });
            return Ok(reply);
        }
        let state = self
            .discussion
            .as_mut()
            .filter(|d| d.video == video)
            .ok_or(invalid)?;
        let index = usize::try_from(index).map_err(|_| invalid)?;
        let replies = matches!(action, 22 | 23 | 25 | 27);
        if action == 22 {
            let cursor = state
                .top
                .comments
                .get(index)
                .and_then(yaai_youtube_source::Comment::reply_cursor)
                .ok_or(invalid)?;
            let page = self.client.comment_replies(&self.token, cursor)?;
            let reply = render(&page, true);
            state.replies = Some(page);
            return Ok(reply);
        }
        let page = if replies {
            state.replies.as_mut().ok_or(invalid)?
        } else {
            &mut state.top
        };
        match action {
            21 | 23 => {
                let cursor = page.next_page_token.as_deref().ok_or(invalid)?;
                let mut extra = if replies {
                    self.client.comment_replies(&self.token, cursor)?
                } else {
                    self.client.more_comments(&self.token, cursor)?
                };
                if extra.next_page_token.as_deref() == Some(cursor) {
                    extra.next_page_token = None;
                }
                let reply = render(&extra, replies);
                page.next_page_token = extra.next_page_token;
                page.comments.extend(extra.comments);
                Ok(reply)
            }
            24..=27 => {
                let row = page.comments.get(index).ok_or(invalid)?;
                let liked = action < 26;
                self.client.set_comment_like(&self.token, row, liked)?;
                Ok(json!({"liked":liked,"replies":replies}))
            }
            _ => Err(invalid),
        }
    }
}
