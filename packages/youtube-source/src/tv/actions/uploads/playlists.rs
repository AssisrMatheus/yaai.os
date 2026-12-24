//! The selected channel's signed TV Playlists shelf.
//! spec: docs/specs/youtube-source.spec.md#channel-page

use super::{
    AccessToken, ChannelPage, SourceError, Value, Video, array, continuation, continuation_list,
    json, signed, upload,
};
use crate::tv::text;
use std::collections::{HashSet, VecDeque};

/// Bound one horizontal preview.
const PREVIEW: usize = 50;

/// Opaque playlist targets stay with the account, separate from Videos pagination.
#[derive(Default)]
pub(super) struct Playlists {
    /// Playlist ID and display title in provider order.
    pending: VecDeque<(String, String)>,
    /// Skip duplicates across pages.
    seen: HashSet<String>,
    /// Follow each continuation once.
    visited: HashSet<String>,
    /// Continuation of the channel's own playlist tiles.
    next: Option<String>,
}

impl Playlists {
    /// Only direct playlist tiles with a consistent selection command.
    pub(super) fn add(&mut self, list: &Value) {
        let Ok(items) = array(list, "/items") else {
            return;
        };
        for tile in items.iter().filter_map(|item| item.get("tileRenderer")) {
            if tile.get("contentType").and_then(Value::as_str) != Some("TILE_CONTENT_TYPE_PLAYLIST")
                || tile.get("adInfo").is_some()
                || tile.get("adTrackingParams").is_some()
                || tile.get("isSponsored").is_some_and(|flag| flag != false)
            {
                continue;
            }
            if let Some(id) = tile.get("contentId").and_then(Value::as_str)
                && id.starts_with("PL")
                && id.len() > 2
                && tile
                    .pointer("/onSelectCommand/browseEndpoint/browseId")
                    .and_then(Value::as_str)
                    .and_then(|key| key.strip_prefix("VL"))
                    == Some(id)
                && let Some(title) = text(tile.pointer("/metadata/tileMetadataRenderer/title"))
                && self.seen.insert(id.to_owned())
            {
                self.pending.push_back((id.to_owned(), title));
            }
        }
        self.next = continuation(list).filter(|key| self.visited.insert(key.clone()));
    }
}

impl ChannelPage {
    /// Read one preview while its page is visible.
    /// # Errors
    /// Propagates continuation and authorization failures. Skip unavailable rows.
    pub fn next_playlist(
        &mut self,
        token: &AccessToken,
    ) -> Result<Option<(String, Vec<Video>)>, SourceError> {
        if self.playlists.pending.is_empty()
            && let Some(key) = &self.playlists.next
        {
            let response = signed(token).request("browse", json!({"continuation":key}))?;
            let list = continuation_list(&response).ok_or(SourceError::InvalidResponse)?;
            self.playlists.add(list);
        }
        let Some((id, title)) = self.playlists.pending.front().cloned() else {
            return Ok(None);
        };
        let response = signed(token).request("browse", json!({"browseId":format!("VL{id}")}));
        if matches!(response, Err(SourceError::Unauthorized)) {
            return Err(SourceError::Unauthorized);
        }
        let _ = self.playlists.pending.pop_front();
        let rows = response.and_then(|body| {
            let items = array(&body,"/contents/tvBrowseRenderer/content/tvSurfaceContentRenderer/content/twoColumnRenderer/rightColumn/playlistVideoListRenderer/contents")?;
            Ok(videos(items,&id,&self.id,&self.name))
        }).unwrap_or_default();
        Ok(Some((title, rows)))
    }

    /// Another preview or list page remains.
    #[must_use]
    pub fn has_playlists(&self) -> bool {
        !self.playlists.pending.is_empty() || self.playlists.next.is_some()
    }
}

/// INV-PRODUCT-001. A playlist can collect other creators' uploads.
fn videos(items: &[Value], playlist: &str, owner: &str, name: &str) -> Vec<Video> {
    let mut seen = HashSet::new();
    items
        .iter()
        .filter_map(|item| {
            let tile = item.get("tileRenderer")?;
            if tile
                .pointer("/onSelectCommand/watchEndpoint/playlistId")?
                .as_str()?
                != playlist
            {
                return None;
            }
            let mut video = upload(item, owner)?;
            if !super::menu_owners(tile).any(|id| id == owner)
                && tile.get("channelId").and_then(Value::as_str) != Some(owner)
                && video.channel.as_deref() != Some(name)
            {
                return None;
            }
            if !seen.insert(video.id.clone()) {
                return None;
            }
            video.channel = Some(name.to_owned());
            Some(video)
        })
        .take(PREVIEW)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Playlists, videos};
    use serde_json::json;

    /// Reject mismatched targets and repeat neither rows nor cursors.
    #[test]
    fn only_distinct_channel_playlists() {
        let mut lists = Playlists::default();
        let row = |id: &str, target: &str| {
            json!({"tileRenderer":{"contentType":"TILE_CONTENT_TYPE_PLAYLIST","contentId":id,
            "metadata":{"tileMetadataRenderer":{"title":{"simpleText":id}}},"onSelectCommand":{"browseEndpoint":{"browseId":target}}}})
        };
        let page = json!({"continuations":[{"nextContinuationData":{"continuation":"same"}}],"items":[row("PLone","VLPLone"),row("PLbad","VLother"),row("PLtwo","VLPLtwo")]});
        for _ in 0..2 {
            lists.add(&page);
        }
        assert_eq!(
            lists
                .pending
                .into_iter()
                .map(|(_, title)| title)
                .collect::<Vec<_>>(),
            ["PLone", "PLtwo"]
        );
        assert!(lists.next.is_none());
    }

    /// INV-PRODUCT-001. Each shelf retains its own playable order and no unrelated videos.
    #[test]
    fn playlist_rows_keep_only_matching_uploads() {
        let tile = |list: &str, owner: &str, id: &str| {
            json!({"tileRenderer":{"channelId":owner,"contentType":"TILE_CONTENT_TYPE_VIDEO","contentId":id,
            "metadata":{"tileMetadataRenderer":{"title":{"simpleText":id}}},"onSelectCommand":{"watchEndpoint":{"videoId":id,"playlistId":list}}}})
        };
        let items = [
            tile("one", "a", "second"),
            tile("two", "a", "wrong"),
            tile("one", "b", "foreign"),
            tile("one", "a", "first"),
            tile("one", "a", "second"),
        ];
        let rows = videos(&items, "one", "a", "Author");
        assert_eq!(
            rows.iter().map(|v| v.id.as_str()).collect::<Vec<_>>(),
            ["second", "first"]
        );
    }
}
