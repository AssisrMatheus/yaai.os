//! Private action targets for one active account.
//! screen: docs/screens/youtube-home.screen.md#android-account-check
//! spec: docs/specs/youtube-source.spec.md#playlist-and-channel-controls

use serde_json::{Value, json};
use yaai_youtube_source::{
    AccessToken, PlaylistOption, SourceError, VideoChannel, VideoId, YouTubeClient,
};

/// Only the last displayed picker can authorize an edit.
#[derive(Default)]
pub(super) enum Choices {
    /// No pending selection, including after a failed or consumed request.
    #[default]
    Closed,
    /// Channel from the signed primary video metadata.
    Channel(VideoChannel),
    /// Exact ordered rows shown to the viewer.
    Lists(Vec<PlaylistOption>),
}

impl Choices {
    /// Consume the target before I/O. An uncertain outcome always requires a new read.
    pub(super) fn request(
        &mut self,
        client: &YouTubeClient,
        token: &AccessToken,
        video: &VideoId,
        action: i32,
        selection: Option<usize>,
    ) -> Result<Value, SourceError> {
        let previous = std::mem::take(self);
        match (action, previous) {
            (29, _) => {
                let channel = client.video_channel(token, video)?;
                let reply = json!({"name":channel.name,"subscribed":channel.subscribed,
                    "published":channel.published,"views":channel.views});
                *self = Self::Channel(channel);
                Ok(reply)
            }
            (30 | 31, Self::Channel(channel))
                if channel.video() == video && channel.subscribed != (action == 30) =>
            {
                let confirmed = client.set_subscription(token, &channel, action == 30)?;
                Ok(json!({"subscribed":confirmed.subscribed}))
            }
            (32, _) => {
                let lists = client.playlists(token, video)?;
                let items = lists
                    .iter()
                    .map(|item| json!({"name":item.title,"saved":item.saved}))
                    .collect::<Vec<_>>();
                *self = Self::Lists(lists);
                Ok(json!({"lists":items}))
            }
            (33, Self::Lists(lists)) => {
                let item = selection
                    .and_then(|index| lists.get(index))
                    .filter(|item| item.video() == video)
                    .ok_or(SourceError::InvalidResponse)?;
                drop(client.set_playlist(token, item, !item.saved)?);
                Ok(json!({"saved":!item.saved}))
            }
            _ => Err(SourceError::InvalidResponse),
        }
    }
}
