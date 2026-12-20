//! Signed channel shelves and branding. The player reads only the bounded Videos preview.
//! spec: docs/specs/youtube-source.spec.md#more-videos-from-this-channel

use super::{AccessToken, Actions, SourceError, VideoId, YouTubeClient, array, signed, unique};
use crate::tv::home::{continuation, continuation_list};
use crate::tv::{VIDEO_TILE, tile_video};
use crate::{
    RESPONSE_LIMIT, Request, THUMBNAIL_TIMEOUT, Video, VideoChannel, VideoPage, approved_branding,
    decode_success, perform,
};
use serde_json::{Value, json};

/// Maximum number of choices in the player.
const LIMIT: usize = 12;
/// `MediaServiceCore` channel Videos request and matching TV shelf discriminator.
const VIDEOS_TAB: &str = "EgZ2aWRlb3PyBgQKAjoA";
/// Distinguish regular uploads from live streams, Shorts and featured rows.
const VIDEOS_SHELF: &str = "EgZ2aWRlb3MYAyAAcA";

impl YouTubeClient {
    /// Open the Videos shelf of a channel selected in Search.
    /// spec: docs/specs/youtube-source.spec.md#search-and-subscriptions
    /// # Errors
    /// Propagates account failures and rejects ambiguous channel shelves.
    pub fn search_uploads(
        &self,
        token: &AccessToken,
        channel: &crate::SearchChannel,
    ) -> Result<Vec<Video>, SourceError> {
        let response = signed(token).request(
            "browse",
            json!({"browseId":channel.id(),"params":VIDEOS_TAB}),
        )?;
        Ok(shelves(&response, channel.id(), &channel.title)?.videos)
    }

    /// Read up to twelve other videos from the playing video's primary owner.
    ///
    /// # Errors
    /// Returns provider failures or rejects ambiguous owner and shelf data.
    // spec: docs/specs/youtube-source.spec.md#more-videos-from-this-channel
    pub fn channel_videos(
        &self,
        token: &AccessToken,
        playing: &VideoId,
    ) -> Result<Vec<Video>, SourceError> {
        signed(token).uploads(playing)
    }
}

impl<F: FnMut(&str, Value) -> Result<Value, SourceError>> Actions<F> {
    /// Bind both reads to the same signed transport and verified owner.
    // spec: docs/specs/youtube-source.spec.md#more-videos-from-this-channel
    pub(super) fn uploads(&mut self, playing: &VideoId) -> Result<Vec<Video>, SourceError> {
        let owner = self.channel(playing)?;
        let response =
            self.request("browse", json!({"browseId":owner.id(),"params":VIDEOS_TAB}))?;
        let page = catalog(&response, &owner)?;
        Ok(page
            .videos
            .into_iter()
            .filter(|video| video.id != *playing)
            .take(LIMIT)
            .collect())
    }
}

/// INV-PRODUCT-001. Only direct video tiles with consistent targets are eligible.
// spec: docs/specs/youtube-source.spec.md#more-videos-from-this-channel
fn upload(item: &Value, owner: &str) -> Option<Video> {
    let tile = item.get("tileRenderer")?;
    if tile.get("contentType")? != VIDEO_TILE
        || tile.get("adInfo").is_some()
        || tile.get("adTrackingParams").is_some()
        || tile.get("isSponsored").is_some_and(|flag| flag != false)
        || tile.get("channelId").is_some_and(|id| id != owner)
        || tile.pointer("/onSelectCommand/browseEndpoint").is_some()
        || conflicting_menu_owner(tile, owner)
    {
        return None;
    }
    let video = tile_video(tile)?;
    if tile
        .get("contentId")
        .is_some_and(|id| id != video.id.as_str())
        || tile.get("onSelectCommand").is_some_and(|command| {
            command
                .pointer("/watchEndpoint/videoId")
                .and_then(Value::as_str)
                != Some(video.id.as_str())
        })
    {
        return None;
    }
    Some(video)
}

/// A menu can contradict the shelf owner but can never supply a playback target.
// spec: docs/specs/youtube-source.spec.md#more-videos-from-this-channel
fn conflicting_menu_owner(tile: &Value, owner: &str) -> bool {
    ["/menu", "/onLongPressCommand/showMenuCommand/menu"]
        .iter()
        .filter_map(|path| {
            tile.pointer(path)?
                .pointer("/menuRenderer/items")?
                .as_array()
        })
        .flatten()
        .filter_map(|item| {
            item.pointer("/menuNavigationItemRenderer/navigationEndpoint/browseEndpoint/browseId")?
                .as_str()
        })
        .any(|id| id.starts_with("UC") && id != owner)
}

/// Channel-scoped optional presentation data. The account retains the subscription target.
// spec: docs/specs/youtube-source.spec.md#channel-page
#[derive(Default)]
pub struct ChannelPage {
    /// Approved public channel avatar.
    pub avatar: Option<String>,
    /// Approved public channel banner.
    pub banner: Option<String>,
    /// Verified uploads in provider order.
    pub videos: Vec<Video>,
    /// Other videos curated by the same owner.
    pub recommended: Vec<Video>,
    /// Continuation for Videos, never for unrelated shelves.
    pub next_page_token: Option<String>,
}

impl std::fmt::Debug for ChannelPage {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("ChannelPage")
            .field("videos", &self.videos.len())
            .finish_non_exhaustive()
    }
}

// spec: docs/specs/youtube-source.spec.md#channel-page
impl YouTubeClient {
    /// Load optional shelves and artwork independently, preserving verified channel controls.
    #[must_use]
    pub fn channel_page(&self, token: &AccessToken, owner: &VideoChannel) -> ChannelPage {
        let mut page = signed(token)
            .request("browse", json!({"browseId":owner.id(),"params":VIDEOS_TAB}))
            .and_then(|response| catalog(&response, owner))
            .unwrap_or_default();
        if let Ok(response) = branding(token, owner.id()) {
            apply_branding(&mut page, owner.id(), &response);
        }
        if page.avatar.is_none() {
            page.avatar.clone_from(&owner.avatar);
        }
        page
    }

    /// Continue only the verified owner's Videos list.
    /// # Errors
    /// Rejects malformed continuations and propagates provider errors.
    pub fn more_channel_videos(
        &self,
        token: &AccessToken,
        owner: &VideoChannel,
        cursor: &str,
    ) -> Result<VideoPage, SourceError> {
        if cursor.trim().is_empty() {
            return Err(SourceError::InvalidQuery);
        }
        let response = signed(token).request("browse", json!({"continuation":cursor}))?;
        let list = continuation_list(&response).ok_or(SourceError::InvalidResponse)?;
        Ok(VideoPage {
            videos: read_list(list, owner.id(), &owner.name)?,
            next_page_token: continuation(list),
        })
    }
}

/// Use only the requested account's channel resource and the two artwork fields.
fn branding(token: &AccessToken, id: &str) -> Result<Value, SourceError> {
    let mut url = url::Url::parse("https://www.googleapis.com/youtube/v3/channels")
        .map_err(|_| SourceError::InvalidResponse)?;
    let _ = url
        .query_pairs_mut()
        .append_pair("id", id)
        .append_pair("part", "snippet,brandingSettings")
        .append_pair(
            "fields",
            "items(id,snippet/thumbnails,brandingSettings/image/bannerExternalUrl)",
        );
    let response = perform(&Request {
        endpoint: url.as_str(),
        body: None,
        bearer: Some(&token.bearer),
        page: None,
        user_agent: None,
        timeout: THUMBNAIL_TIMEOUT,
        limit: RESPONSE_LIMIT,
    })?;
    decode_success(&response)
}

/// Ignore foreign or ambiguous channel responses and unapproved image origins.
fn apply_branding(page: &mut ChannelPage, id: &str, response: &Value) {
    let Ok([item]) = array(response, "/items") else {
        return;
    };
    if item.get("id").and_then(Value::as_str) != Some(id) {
        return;
    }
    let art = |value: &Value| {
        value
            .as_str()
            .filter(|url| approved_branding(url))
            .map(str::to_owned)
    };
    page.banner = item
        .pointer("/brandingSettings/image/bannerExternalUrl")
        .and_then(art);
    page.avatar = ["high", "medium", "default"].iter().find_map(|key| {
        item.pointer("/snippet/thumbnails")?
            .get(key)?
            .get("url")
            .and_then(art)
    });
}

/// Decode direct videos from a verified shelf, dropping duplicates before limiting.
fn read_list(list: &Value, id: &str, name: &str) -> Result<Vec<Video>, SourceError> {
    let mut seen = std::collections::HashSet::new();
    Ok(array(list, "/items")?
        .iter()
        .filter_map(|item| upload(item, id))
        .filter(|video| seen.insert(video.id.clone()))
        .map(|mut video| {
            video.channel = Some(name.to_owned());
            video
        })
        .collect())
}

/// Resolve one unambiguous Videos shelf and same-owner alternatives.
fn shelves(response: &Value, id: &str, name: &str) -> Result<ChannelPage, SourceError> {
    let rows = array(
        response,
        "/contents/tvBrowseRenderer/content/tvSurfaceContentRenderer/content/sectionListRenderer/contents",
    )?;
    let mut page = ChannelPage::default();
    let mut found = false;
    for shelf in rows.iter().filter_map(|row| row.get("shelfRenderer")) {
        let Some(endpoint) = shelf.pointer("/endpoint/browseEndpoint") else {
            continue;
        };
        if endpoint.get("browseId").and_then(Value::as_str) != Some(id) {
            continue;
        }
        let primary = endpoint
            .get("params")
            .and_then(Value::as_str)
            .is_some_and(|params| params.starts_with(VIDEOS_SHELF));
        let list = unique(
            [
                "horizontalListRenderer",
                "expandedShelfContentsRenderer",
                "gridRenderer",
            ]
            .iter()
            .filter_map(|key| shelf.get("content")?.get(key)),
        );
        if primary {
            if found {
                return Err(SourceError::InvalidResponse);
            }
            found = true;
            let list = list?;
            page.videos = read_list(list, id, name)?;
            page.next_page_token = continuation(list);
        } else if let Ok(videos) = list.and_then(|list| read_list(list, id, name)) {
            page.recommended.extend(videos);
        }
    }
    Ok(page)
}

/// Remove the current recording and featured upload from player suggestions.
fn catalog(response: &Value, owner: &VideoChannel) -> Result<ChannelPage, SourceError> {
    let mut page = shelves(response, owner.id(), &owner.name)?;
    let mut seen = std::collections::HashSet::from([owner.video().clone()]);
    if let Some(featured) = page.videos.first() {
        let _ = seen.insert(featured.id.clone());
    }
    page.recommended
        .retain(|video| seen.insert(video.id.clone()));
    if page.recommended.is_empty() {
        page.recommended.extend(
            page.videos
                .iter()
                .filter(|video| seen.insert(video.id.clone()))
                .take(LIMIT)
                .cloned(),
        );
    }
    Ok(page)
}

#[cfg(test)]
mod tests {
    use super::{ChannelPage, VIDEOS_SHELF, VideoChannel, VideoId, apply_branding, catalog, json};
    use crate::tv::actions::ChannelId;

    /// Only the exact channel's own public artwork is eligible.
    #[test]
    fn channel_branding_checks_owner_and_origin() {
        let mut page = ChannelPage::default();
        let avatar = "https://yt3.ggpht.com/profile";
        let banner = "https://yt3.googleusercontent.com/banner";
        let body = json!({"items":[{"id":"owner",
            "snippet":{"thumbnails":{"high":{"url":"https://yt3.ggpht.com.evil.example/invalid"},"medium":{"url":avatar}}},
            "brandingSettings":{"image":{"bannerExternalUrl":banner}}}]});
        apply_branding(&mut page, "other", &body);
        assert_eq!(page.banner, None);
        assert_eq!(page.avatar, None);
        apply_branding(&mut page, "owner", &body);
        assert_eq!(page.banner.as_deref(), Some(banner));
        assert_eq!(page.avatar.as_deref(), Some(avatar));
    }

    /// INV-PRODUCT-001. Keep alternate shelves and their continuations out of Videos.
    #[test]
    fn channel_keeps_newest_order_and_recommends_only_this_owner() {
        let owner = VideoChannel {
            id: ChannelId("owner".into()),
            video: VideoId::try_from("playing").expect("valid playing id"),
            name: "Author".to_owned(),
            avatar: None,
            subscribed: false,
            published: None,
            views: None,
        };
        let shelf = |channel: &str, kind: &str, ids: &[&str]| {
            json!({"shelfRenderer":{
                "endpoint":{"browseEndpoint":{"browseId":channel,"params":kind}},
                "content":{"horizontalListRenderer":{"items":ids.iter().map(|id|json!({"tileRenderer":{
                    "contentType":"TILE_CONTENT_TYPE_VIDEO","contentId":id,
                    "metadata":{"tileMetadataRenderer":{"title":{"simpleText":id}}}
                }})).collect::<Vec<_>>(),"continuations":[{"nextContinuationData":{"continuation":kind}}]}}
            }})
        };
        let page = catalog(
            &json!({"contents":{"tvBrowseRenderer":{"content":{"tvSurfaceContentRenderer":{
            "content":{"sectionListRenderer":{"contents":[
                shelf("other","featured",&["forbidden"]),
                shelf("owner","curated",&["new","playing","classic"]),
                shelf("owner",VIDEOS_SHELF,&["new","old","old"])
            ]}}}}}}}),
            &owner,
        )
        .expect("valid catalog");
        assert_eq!(
            page.videos
                .iter()
                .map(|v| v.id.as_str())
                .collect::<Vec<_>>(),
            ["new", "old"]
        );
        assert_eq!(
            page.recommended
                .iter()
                .map(|v| v.id.as_str())
                .collect::<Vec<_>>(),
            ["classic"]
        );
        assert_eq!(page.next_page_token.as_deref(), Some(VIDEOS_SHELF));
    }
}
