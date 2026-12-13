//! Signed Home and Lives shelves with independent continuation scopes.
//! spec: docs/specs/youtube-source.spec.md#collections

use super::{
    AccessToken, Collection, SourceError, Video, VideoPage, innertube, own_continuation,
    tile_label, tile_video,
};
use crate::YouTubeClient;
use serde_json::{Value, json};
use std::collections::HashSet;

/// Signed TV destinations with independently paged shelves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShelfFeed {
    /// The viewer's Home recommendations.
    Home,
    /// The provider's Live destination.
    Lives,
}

impl ShelfFeed {
    /// A continuation already identifies its destination.
    fn payload(self, cursor: Option<&str>) -> Value {
        match (self, cursor) {
            (_, Some(key)) => json!({"continuation": key}),
            (Self::Home, None) => Collection::Home.browse(),
            (Self::Lives, None) => json!({"browseId": "FEtopics_live"}),
        }
    }
}

/// A vertical page of the configured TV source.
pub struct HomePage {
    /// Ordered shelves that contain playable videos.
    pub rows: Vec<HomeRow>,
    /// Vertical feed continuation, independent of the shelf cursors.
    pub next_page_token: Option<String>,
}

/// One shelf from the TV surface.
pub struct HomeRow {
    /// Optional source label in the viewer's locale.
    pub title: Option<String>,
    /// Whether the provider presents the shelf as a carousel.
    pub horizontal: bool,
    /// First occurrence of each playable video on this page.
    pub videos: Vec<Video>,
    /// Continuation for this shelf alone.
    pub next_page_token: Option<String>,
}

impl YouTubeClient {
    /// Read one vertical page without losing its group boundaries.
    /// # Errors
    /// Returns signed request failures.
    pub fn shelf_rows(
        &self,
        token: &AccessToken,
        feed: ShelfFeed,
        cursor: Option<&str>,
    ) -> Result<HomePage, SourceError> {
        innertube(token, "browse", feed.payload(cursor)).map(|response| parse(&response))
    }

    /// Read one additional horizontal page, never a new vertical feed.
    /// # Errors
    /// Rejects blank cursors, wrong continuation roots and request failures.
    pub fn more_home_row(
        &self,
        token: &AccessToken,
        cursor: &str,
    ) -> Result<VideoPage, SourceError> {
        if cursor.trim().is_empty() {
            return Err(SourceError::InvalidQuery);
        }
        let response = innertube(token, "browse", json!({"continuation":cursor}))?;
        let list = continuation_list(&response).ok_or(SourceError::InvalidResponse)?;
        Ok(VideoPage {
            videos: videos(list),
            next_page_token: continuation(list),
        })
    }
}

/// Only lists returned directly for the requested shelf may contribute items.
pub(super) fn continuation_list(response: &Value) -> Option<&Value> {
    let root = response.get("continuationContents")?;
    root.get("horizontalListContinuation")
        .or_else(|| root.get("gridContinuation"))
}

/// No nested menu, command or other shelf may advance a list.
pub(super) fn continuation(list: &Value) -> Option<String> {
    list.get("continuations")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object)
        .filter_map(own_continuation)
        .find(|key| !key.trim().is_empty())
        .or_else(|| {
            let tail = list
                .get("items")
                .or_else(|| list.get("contents"))?
                .as_array()?
                .last()?;
            own_continuation(
                tail.pointer("/continuationItemRenderer/continuationEndpoint")?
                    .as_object()?,
            )
            .filter(|key| !key.trim().is_empty())
        })
}

/// Keep ad placements and indirect targets out of playable results.
fn videos(list: &Value) -> Vec<Video> {
    list.get("items")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|item| item.get("tileRenderer"))
        .filter(|tile| {
            tile.get("adInfo").is_none()
                && tile.get("adTrackingParams").is_none()
                && tile.get("isSponsored").is_none_or(|flag| flag == false)
        })
        .filter_map(tile_video)
        .collect()
}

/// Preserve both titled and untitled provider shelves.
fn shelf(section: &Value) -> Option<HomeRow> {
    let shelf = section.get("shelfRenderer")?;
    let title = shelf
        .pointer("/headerRenderer/shelfHeaderRenderer/avatarLockup/avatarLockupRenderer/title")
        .or_else(|| shelf.get("title"))
        .and_then(tile_label);
    let content = shelf.get("content")?;
    let horizontal = content.get("horizontalListRenderer");
    let list = horizontal
        .or_else(|| content.get("expandedShelfContentsRenderer"))
        .or_else(|| content.get("gridRenderer"))?;
    Some(HomeRow {
        title,
        horizontal: horizontal.is_some(),
        videos: videos(list),
        next_page_token: continuation(list),
    })
}

/// The same parser drives flat and grouped Home callers.
pub(super) fn parse(response: &Value) -> HomePage {
    let surface = response
        .pointer("/contents/tvBrowseRenderer/content/tvSurfaceContentRenderer/content")
        .or_else(|| response.pointer("/continuationContents/tvSurfaceContentContinuation/content"));
    let sections = surface
        .and_then(|value| value.get("sectionListRenderer"))
        .or_else(|| response.pointer("/continuationContents/sectionListContinuation"));
    let grid = surface
        .and_then(|value| value.get("gridRenderer"))
        .or_else(|| response.pointer("/continuationContents/gridContinuation"));
    let mut rows: Vec<_> = if let Some(sections) = sections {
        sections
            .get("contents")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(shelf)
            .collect()
    } else {
        grid.into_iter()
            .map(|list| HomeRow {
                title: None,
                horizontal: false,
                videos: videos(list),
                next_page_token: None,
            })
            .collect()
    };
    let mut seen = HashSet::new();
    rows.retain_mut(|row| {
        row.videos.retain(|video| seen.insert(video.id.clone()));
        !row.videos.is_empty()
    });
    HomePage {
        rows,
        next_page_token: sections.or(grid).and_then(continuation),
    }
}

impl std::fmt::Debug for HomePage {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("HomePage")
            .field("rows", &self.rows.len())
            .finish_non_exhaustive()
    }
}

impl std::fmt::Debug for HomeRow {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("HomeRow")
            .field("videos", &self.videos.len())
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::{ShelfFeed, continuation, json, parse};

    /// Lives has a separate first request and never reissues it on paging.
    #[test]
    fn lives_browses_the_live_destination_then_only_its_cursor() {
        assert_eq!(ShelfFeed::Home.payload(None), json!({"browseId":"default"}));
        assert_eq!(
            ShelfFeed::Lives.payload(None),
            json!({"browseId":"FEtopics_live"})
        );
        assert_eq!(
            ShelfFeed::Lives.payload(Some("next")),
            json!({"continuation":"next"})
        );
    }

    /// A trailing continuation belongs to this list. Nested actions never do.
    #[test]
    fn only_a_direct_trailing_continuation_advances_a_shelf() {
        let cursor = json!({"continuationItemRenderer":{"continuationEndpoint":{"continuationCommand":{"token":"next"}}}});
        assert_eq!(continuation(&json!({"items":[{"menu":cursor}]})), None);
        assert_eq!(
            continuation(&json!({"items":[cursor]})).as_deref(),
            Some("next")
        );
    }

    /// INV-PRODUCT-001. Only direct unpromoted tiles, with independent cursors.
    #[test]
    fn home_shelves_keep_their_own_labels_and_cursors() {
        let tile = |id, ad| {
            json!({"tileRenderer":{"contentType":"TILE_CONTENT_TYPE_VIDEO","contentId":id,
            "isSponsored":ad,"metadata":{"tileMetadataRenderer":{"title":{"simpleText":id}}}}})
        };
        let page = parse(&json!({"continuationContents":{"sectionListContinuation":{
            "contents":[{"shelfRenderer":{"headerRenderer":{"shelfHeaderRenderer":{"avatarLockup":{"avatarLockupRenderer":{
                "title":{"runs":[{"text":"Music"}]}}}}},"content":{"horizontalListRenderer":{
                "items":[tile("one",false),tile("ad",true)],
                "continuations":[{"nextContinuationData":{"continuation":"music"}}]}}}},
                {"shelfRenderer":{"content":{"gridRenderer":{"items":[tile("one",false),tile("two",false)]}}}}],
            "continuations":[{"nextContinuationData":{"continuation":"more"}}]}}}));
        let [music, grid] = page.rows.as_slice() else {
            panic!("expected two shelves")
        };
        assert!(music.horizontal);
        assert_eq!(music.title.as_deref(), Some("Music"));
        assert_eq!(music.next_page_token.as_deref(), Some("music"));
        assert_eq!(music.videos.len(), 1);
        assert!(!grid.horizontal);
        assert_eq!(
            grid.videos
                .iter()
                .map(|v| v.id.as_str())
                .collect::<Vec<_>>(),
            ["two"]
        );
        assert_eq!(page.next_page_token.as_deref(), Some("more"));
    }
}
