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
    /// One unconfirmed edit. Polling may only read the picker.
    Checking(PlaylistOption),
    /// Watch later uses the same delayed picker, accessed through the dedicated route.
    Later(VideoId, bool),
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
                match client.set_playlist(token, item, !item.saved) {
                    Ok(_) => Ok(json!({"saved":!item.saved})),
                    Err(SourceError::MembershipPending) => {
                        *self = Self::Checking(item.clone());
                        Ok(json!({"checking":true}))
                    }
                    Err(error) => Err(error),
                }
            }
            (34, Self::Checking(item)) if item.video() == video => {
                let current = client
                    .playlists(token, video)?
                    .into_iter()
                    .find(|row| row.id() == item.id())
                    .ok_or(SourceError::InvalidResponse)?;
                if current.saved == item.saved {
                    *self = Self::Checking(item);
                    return Ok(json!({"checking":true}));
                }
                Ok(json!({"saved": current.saved}))
            }
            (34, Self::Later(id, desired)) if &id == video => {
                if client.watch_later_contains(token, video)? != desired {
                    *self = Self::Later(id, desired);
                    return Ok(json!({"checking":true}));
                }
                Ok(json!({"saved":desired}))
            }
            _ => Err(SourceError::InvalidResponse),
        }
    }
}

/// Read-only account action addressed by playback ID, never by a feed index.
// spec: docs/specs/youtube-source.spec.md#more-videos-from-this-channel
pub(super) const CHANNEL_VIDEOS: i32 = 35;

/// No mutable account or picker access. The player activates the returned ID directly.
// spec: docs/specs/youtube-source.spec.md#more-videos-from-this-channel
pub(super) fn channel_videos(
    client: &YouTubeClient,
    token: &AccessToken,
    index: i32,
    term: &str,
) -> Result<Value, SourceError> {
    if index != -1 {
        return Err(SourceError::InvalidVideoId);
    }
    let videos = client.channel_videos(token, &VideoId::try_from(term)?)?;
    let rows = videos
        .iter()
        .map(|video| {
            json!({
                "id": video.id.as_str(), "video": video.id.as_str(), "title": video.title,
                "channel": video.channel, "image": video.thumbnail_url, "duration": video.duration, "live": video.live
            })
        })
        .collect::<Vec<_>>();
    Ok(json!({"videos":rows}))
}
