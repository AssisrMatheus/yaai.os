//! Private action targets for one active account.
//! screen: docs/screens/youtube-home.screen.md#android-account-check
//! spec: docs/specs/youtube-source.spec.md#playlist-and-channel-controls

use serde_json::{Value, json};
use yaai_youtube_source::{
    AccessToken, PlaylistOption, SourceError, Video, VideoChannel, VideoId, YouTubeClient,
};

/// Only the last displayed picker can authorize an edit.
#[derive(Default)]
pub(super) enum Choices {
    /// No pending selection, including after a failed or consumed request.
    #[default]
    Closed,
    /// Channel from the signed primary video metadata.
    Channel(VideoChannel, Option<String>),
    /// Exact ordered rows shown to the viewer.
    Lists(Vec<PlaylistOption>),
    /// One unconfirmed edit. Polling may only read the picker.
    Checking(PlaylistOption),
    /// Watch later uses the same delayed picker, accessed through the dedicated route.
    Later(VideoId, bool),
}

impl Choices {
    /// Consume edits before I/O. A confirmation can read the same target again.
    pub(super) fn request(
        &mut self,
        client: &YouTubeClient,
        token: &AccessToken,
        video: &VideoId,
        action: i32,
        selection: Option<usize>,
    ) -> Result<Value, SourceError> {
        // A rejected confirmation read must leave the exact target available after renewal.
        if action == 34 {
            let (saved, desired) = match &*self {
                Self::Checking(item) if item.video() == video => {
                    let current = client
                        .playlists(token, video)?
                        .into_iter()
                        .find(|row| row.id() == item.id())
                        .ok_or(SourceError::InvalidResponse)?;
                    (current.saved, !item.saved)
                }
                Self::Later(id, desired) if id == video => {
                    (client.watch_later_contains(token, video)?, *desired)
                }
                _ => return Err(SourceError::InvalidResponse),
            };
            if saved != desired {
                return Ok(json!({"checking":true}));
            }
            *self = Self::Closed;
            return Ok(json!({"saved":saved}));
        }
        let previous = std::mem::take(self);
        match (action, previous) {
            (29, _) => {
                let channel = client.video_channel(token, video)?;
                let page = client.channel_page(token, &channel);
                let reply = json!({"name":channel.name,"subscribed":channel.subscribed,
                    "avatar":page.avatar,"banner":page.banner,"featured":page.videos.first().map(channel_tile),
                    "recommended":page.recommended.iter().map(channel_tile).collect::<Vec<_>>(),
                    "videos":page.videos.iter().map(channel_tile).collect::<Vec<_>>(),"more":page.next_page_token.is_some(),
                    "published":channel.published,"views":channel.views});
                *self = Self::Channel(channel, page.next_page_token);
                Ok(reply)
            }
            (38, Self::Channel(channel, Some(cursor))) if channel.video() == video => {
                let result = client.more_channel_videos(token, &channel, &cursor);
                let page = match result {
                    Ok(page) => page,
                    Err(error) => {
                        *self = Self::Channel(channel, Some(cursor));
                        return Err(error);
                    }
                };
                let next = page.next_page_token.filter(|key| key != &cursor);
                let rows = page.videos.iter().map(channel_tile).collect::<Vec<_>>();
                let more = next.is_some();
                *self = Self::Channel(channel, next);
                Ok(json!({"videos":rows,"more":more}))
            }
            (30 | 31, Self::Channel(channel, cursor))
                if channel.video() == video && channel.subscribed != (action == 30) =>
            {
                let confirmed = client.set_subscription(token, &channel, action == 30)?;
                let subscribed = confirmed.subscribed;
                *self = Self::Channel(confirmed, cursor);
                Ok(json!({"subscribed":subscribed}))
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
    let rows = videos.iter().map(channel_tile).collect::<Vec<_>>();
    Ok(json!({"videos":rows}))
}

/// The player and channel page share the same direct playback target.
// spec: docs/specs/youtube-source.spec.md#channel-page
fn channel_tile(video: &Video) -> Value {
    json!({
        "id":video.id.as_str(),"video":video.id.as_str(),"title":video.title,
        "channel":video.channel,"image":video.thumbnail_url,"duration":video.duration,
        "published":video.published,"views":video.views,"live":video.live,"watchedPercent":video.watched_percent
    })
}
