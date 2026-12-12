//! Read one signed Videos shelf without storing a feed or following continuations.
//! spec: docs/specs/youtube-source.spec.md#more-videos-from-this-channel

use super::{AccessToken, Actions, SourceError, VideoId, YouTubeClient, array, signed, unique};
use crate::Video;
use crate::tv::{VIDEO_TILE, tile_video};
use serde_json::{Value, json};

/// Maximum number of choices in the player.
const LIMIT: usize = 12;
/// `MediaServiceCore` channel Videos request and matching TV shelf discriminator.
const VIDEOS_TAB: &str = "EgZ2aWRlb3PyBgQKAjoA";
/// Distinguish regular uploads from live streams, Shorts and featured rows.
const VIDEOS_SHELF: &str = "EgZ2aWRlb3MYAyAAcA";

impl YouTubeClient {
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
        let rows = array(
            &response,
            "/contents/tvBrowseRenderer/content/tvSurfaceContentRenderer/content/sectionListRenderer/contents",
        )?;
        let mut matches = rows
            .iter()
            .filter_map(|row| row.get("shelfRenderer"))
            .filter(|shelf| {
                let Some(endpoint) = shelf.pointer("/endpoint/browseEndpoint") else {
                    return false;
                };
                endpoint.get("browseId").and_then(Value::as_str) == Some(owner.id())
                    && endpoint
                        .get("params")
                        .and_then(Value::as_str)
                        .is_some_and(|params| params.starts_with(VIDEOS_SHELF))
            });
        let Some(uploads) = matches.next() else {
            return Ok(Vec::new());
        };
        if matches.next().is_some() {
            return Err(SourceError::InvalidResponse);
        }
        let list = unique(
            [
                "horizontalListRenderer",
                "expandedShelfContentsRenderer",
                "gridRenderer",
            ]
            .iter()
            .filter_map(|key| uploads.get("content")?.get(key)),
        )?;
        let mut videos = Vec::with_capacity(LIMIT);
        for mut video in array(list, "/items")?
            .iter()
            .filter_map(|item| upload(item, owner.id()))
        {
            if video.id == *playing || videos.iter().any(|prior: &Video| prior.id == video.id) {
                continue;
            }
            video.channel = Some(owner.name.clone());
            videos.push(video);
            if videos.len() == LIMIT {
                break;
            }
        }
        Ok(videos)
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
