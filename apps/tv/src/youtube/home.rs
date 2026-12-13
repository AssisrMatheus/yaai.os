//! Preserve the account's action indices while inserting videos into earlier shelves.
//! spec: docs/specs/youtube-source.spec.md#collections

use super::{Account, Collection, ShelfFeed, SourceError, Video, VideoId};
use serde_json::{Value, json};
use std::collections::HashSet;

/// Only the worker holds continuation tokens. Replacing the feed drops all of them.
#[derive(Default)]
pub(super) struct Shelves {
    /// Provider row order remains fixed even when rows append out of order.
    rows: Vec<Row>,
    /// Watch later may repeat a discovery video without changing its position.
    later: Option<String>,
    /// Discovery membership, excluding independently requested collections.
    displayed: HashSet<VideoId>,
}

/// Information needed to extend an earlier shelf.
struct Row {
    /// Original provider heading, when available.
    title: Option<String>,
    /// Grid or carousel.
    horizontal: bool,
    /// Current continuation, if the source allows paging this shelf.
    next: Option<String>,
}

/// Append by logical account order, independent of where a card appears on screen.
fn register(videos: &mut Vec<Video>, video: Video, row: Option<(usize, &Row)>) -> Value {
    let tile = json!({"index":videos.len(), "title":video.title, "image":video.thumbnail_url,
        "row":row.map(|(index,_)|index), "shelf":row.and_then(|(_,r)|r.title.as_deref()),
        "horizontal":row.is_none_or(|(_,r)|r.horizontal), "rowMore":row.is_some_and(|(_,r)|r.next.is_some()),
        "id":video.id.as_str(), "channel":video.channel, "published":video.published,
        "views":video.views, "duration":video.duration, "live":video.live, "watchedPercent":video.watched_percent});
    videos.push(video);
    tile
}

impl Account {
    /// Keep each vertical continuation isolated from individual shelf continuations.
    pub(super) fn shelf_feed(
        &mut self,
        feed: ShelfFeed,
        append: bool,
    ) -> Result<Value, SourceError> {
        let cursor = append.then_some(self.next.as_deref()).flatten();
        let page = self.client.shelf_rows(&self.token, feed, cursor)?;
        self.next = page
            .next_page_token
            .filter(|key| Some(key.as_str()) != cursor);
        let mut tiles = Vec::new();
        for row in page.rows {
            let index = self.home.rows.len();
            self.home.rows.push(Row {
                title: row.title,
                horizontal: row.horizontal,
                next: row.next_page_token,
            });
            tiles.extend(self.register_row(index, row.videos)?);
        }
        Ok(json!({"videos":tiles,"more":self.next.is_some()}))
    }

    /// Append one horizontal page without changing the vertical continuation.
    pub(super) fn more_row(&mut self, index: i32) -> Result<Value, SourceError> {
        let invalid = SourceError::InvalidResponse;
        let index = usize::try_from(index).map_err(|_| invalid)?;
        let row = self.home.rows.get_mut(index).ok_or(invalid)?;
        let cursor = row.next.as_deref().ok_or(invalid)?;
        let page = self.client.more_home_row(&self.token, cursor)?;
        row.next = page.next_page_token.filter(|key| key != cursor);
        let more = row.next.is_some();
        let tiles = self.register_row(index, page.videos)?;
        Ok(json!({"videos":tiles,"more":more}))
    }

    /// Deduplicate discovery across vertical and horizontal requests.
    fn register_row(
        &mut self,
        index: usize,
        videos: Vec<Video>,
    ) -> Result<Vec<Value>, SourceError> {
        let row = self
            .home
            .rows
            .get(index)
            .ok_or(SourceError::InvalidResponse)?;
        let mut tiles = Vec::new();
        for video in videos {
            if self.home.displayed.insert(video.id.clone()) {
                tiles.push(register(&mut self.videos, video, Some((index, row))));
            }
        }
        Ok(tiles)
    }

    /// Watch later is a separate context row on mixed Home.
    pub(super) fn watch_later_row(&mut self, append: bool) -> Result<Value, SourceError> {
        let cursor = if append {
            Some(
                self.home
                    .later
                    .as_deref()
                    .ok_or(SourceError::InvalidResponse)?,
            )
        } else {
            None
        };
        let page = self
            .client
            .collection(&self.token, Collection::WatchLater, cursor)?;
        self.home.later = page
            .next_page_token
            .filter(|key| Some(key.as_str()) != cursor);
        let tiles: Vec<_> = page
            .videos
            .into_iter()
            .map(|video| register(&mut self.videos, video, None))
            .collect();
        Ok(json!({"videos":tiles,"more":self.home.later.is_some()}))
    }
}
