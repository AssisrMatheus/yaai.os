//! Keep the live cursor bound to this account and broadcast.
//! spec: docs/specs/youtube-source.spec.md#live-chat
use super::{Account, SourceError, VideoId};
use serde_json::{Value, json};

impl Account {
    /// Opening always requests a fresh cursor, including on a repeated video.
    pub(super) fn live_chat(&mut self, index: i32, term: &str) -> Result<Value, SourceError> {
        let video = VideoId::try_from(term)?;
        let cursor = match index {
            0 => {
                self.chat = None;
                None
            }
            1 => Some(
                self.chat
                    .as_ref()
                    .filter(|(id, _)| id == &video)
                    .ok_or(SourceError::InvalidResponse)?
                    .1
                    .as_str(),
            ),
            _ => return Err(SourceError::InvalidResponse),
        };
        let page = self.client.live_chat(&self.token, &video, cursor)?;
        self.chat = page.cursor.map(|cursor| (video, cursor));
        let rows: Vec<_> = page
            .rows
            .into_iter()
            .map(|(id, author, body)| json!({"id":id,"author":author,"body":body}))
            .collect();
        Ok(json!({"rows":rows,"more":self.chat.is_some(),"delay":page.delay_ms}))
    }
}
