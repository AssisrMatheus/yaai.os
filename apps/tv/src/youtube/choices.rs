//! Private action targets for one active account.
//! screen: docs/screens/youtube-home.screen.md#android-account-check
//! spec: docs/specs/youtube-source.spec.md#playlist-and-channel-controls

use serde_json::{Value, json};
use yaai_youtube_source::{
    AccessToken, ChannelPage, PlaylistOption, SourceError, Video, VideoId, YouTubeClient,
};

/// Only the last displayed picker can authorize an edit.
#[derive(Default)]
pub(super) enum Choices {
    /// No pending selection, including after a failed or consumed request.
    #[default]
    Closed,
    /// One visible channel page and its independent cursors.
    Channel(i32, Box<ChannelPage>),
    /// Exact ordered rows shown to the viewer.
    Lists(Vec<PlaylistOption>),
    /// One unconfirmed edit. Polling may only read the picker.
    Checking(PlaylistOption),
    /// Watch later uses the same delayed picker, accessed through the dedicated route.
    Later(VideoId, bool),
}

impl Choices {
    /// Both entry points use the same presentation and opaque page ticket.
    // spec: docs/specs/youtube-source.spec.md#channel-page
    pub(super) fn open_channel(&mut self, mut page: ChannelPage) -> Value {
        use std::sync::atomic::{AtomicI32, Ordering};
        static NEXT: AtomicI32 = AtomicI32::new(1);
        let ticket = NEXT.fetch_add(1, Ordering::Relaxed);
        let reply = json!({"ticket":ticket,"name":page.name,
            "subscribed":page.owner.as_ref().map(|owner|owner.subscribed),
            "avatar":page.avatar,"banner":page.banner,"backdrop":page.backdrop,
            "featured":page.videos.first().map(channel_tile),
            "recommended":page.recommended.iter().map(channel_tile).collect::<Vec<_>>(),
            "videos":page.videos.iter().map(channel_tile).collect::<Vec<_>>(),"more":page.next_page_token.is_some(),
            "published":page.owner.as_ref().and_then(|owner|owner.published.as_ref())});
        page.videos = Vec::new();
        page.recommended = Vec::new();
        *self = Self::Channel(ticket, Box::new(page));
        reply
    }

    /// A stale dialog cannot read or edit a replacement page.
    // spec: docs/specs/youtube-source.spec.md#channel-page
    pub(super) fn channel_action(
        &mut self,
        client: &YouTubeClient,
        token: &AccessToken,
        ticket: i32,
        action: i32,
    ) -> Result<Value, SourceError> {
        let Self::Channel(active, page) = self else {
            return Err(SourceError::InvalidResponse);
        };
        if *active != ticket {
            return Err(SourceError::InvalidResponse);
        }
        match action {
            57 => {
                let row = page.next_playlist(token)?;
                let (title, videos) = row.unwrap_or_default();
                Ok(
                    json!({"title":title,"videos":videos.iter().map(channel_tile).collect::<Vec<_>>(),"more":page.has_playlists()}),
                )
            }
            38 => {
                let cursor = page
                    .next_page_token
                    .as_deref()
                    .ok_or(SourceError::InvalidResponse)?;
                let result = client.more_channel_videos(token, page, cursor)?;
                page.next_page_token = result.next_page_token.filter(|key| key != cursor);
                Ok(
                    json!({"videos":result.videos.iter().map(channel_tile).collect::<Vec<_>>(),"more":page.next_page_token.is_some()}),
                )
            }
            30 | 31 => {
                let owner = page
                    .owner
                    .as_ref()
                    .filter(|owner| owner.subscribed != (action == 30))
                    .ok_or(SourceError::InvalidResponse)?;
                let confirmed = client.set_subscription(token, owner, action == 30)?;
                let subscribed = confirmed.subscribed;
                page.owner = Some(confirmed);
                Ok(json!({"subscribed":subscribed}))
            }
            _ => Err(SourceError::InvalidResponse),
        }
    }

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
                Self::Closed
                | Self::Channel(..)
                | Self::Lists(_)
                | Self::Checking(_)
                | Self::Later(..) => return Err(SourceError::InvalidResponse),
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
                Ok(self.open_channel(client.channel_page(token, &channel)))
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
