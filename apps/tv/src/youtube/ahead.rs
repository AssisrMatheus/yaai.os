//! Prefetch actions on the account worker. They run the route's own client reads
//! into the account's read-ahead buffer and never change displayed state.
//! spec: docs/specs/tv-prefetch.spec.md#youtube-worker

use super::{Account, Collection, PlaybackNonce, ShelfFeed, SourceError, VideoId};
use serde_json::{Value, json};
use yaai_youtube_source::read_ahead::{Mode, read_ahead};

/// First page of feed `index`.
pub(super) const FEED: i32 = 48;
/// Next page of one Home row.
pub(super) const ROW: i32 = 49;
/// Next vertical page of the current feed.
pub(super) const PAGE: i32 = 50;
/// Prepare a recording without reporting progress.
pub(super) const RECORDING: i32 = 51;
/// Broadcast reads of the live surfaces.
pub(super) const BROADCASTS: i32 = 52;

/// Actions that only read. Every other account action discards the buffer first.
/// spec: docs/specs/tv-prefetch.spec.md#handover
pub(super) fn reads(action: i32) -> bool {
    matches!(action, 0 | 1 | 5 | 7 | 28 | 35..=44 | 46..=52 | 56 | 57)
}

/// Route reads that take a matching prefetched response before using the network.
pub(super) fn takes(action: i32) -> bool {
    matches!(action, 0 | 5 | 36 | 39..=43)
}

impl Account {
    /// Run a route read in Take mode.
    pub(super) fn taking<T>(&mut self, read: impl FnOnce(&mut Self) -> T) -> T {
        let buffer = self.ahead.clone();
        read_ahead(&buffer, Mode::Take, || read(self))
    }

    /// Fill the buffer with the reads the matching route makes. Refused grants still
    /// reach the worker's retry and revocation handling; anything else stays silent.
    /// spec: docs/specs/tv-prefetch.spec.md#youtube-worker
    pub(super) fn warm(&self, action: i32, index: i32, term: &str) -> Result<Value, SourceError> {
        let result = read_ahead(&self.ahead, Mode::Fill, || match action {
            FEED => self.feed_page(index, term, None),
            ROW => {
                let row = usize::try_from(index).map_err(|_| SourceError::InvalidQuery)?;
                let cursor = self.home.row_cursor(row).ok_or(SourceError::InvalidQuery)?;
                self.client.more_home_row(&self.token, cursor).map(drop)
            }
            PAGE => {
                let cursor = self.next.as_deref().ok_or(SourceError::InvalidQuery)?;
                self.feed_page(index, term, Some(cursor))
            }
            BROADCASTS if matches!(index, 41..=43) => self.broadcasts(index).map(drop),
            _ => Err(SourceError::InvalidQuery),
        });
        match result {
            Ok(()) => Ok(json!({"warmed":true})),
            Err(error @ (SourceError::Unauthorized | SourceError::Revoked)) => Err(error),
            Err(_) => Ok(json!({"warmed":false})),
        }
    }

    /// The same client call `browse` makes for feed `index` at `cursor`.
    fn feed_page(&self, index: i32, term: &str, cursor: Option<&str>) -> Result<(), SourceError> {
        match index {
            0 => self
                .client
                .shelf_rows(&self.token, ShelfFeed::Home, cursor)
                .map(drop),
            1 => self.client.subscriptions(&self.token, cursor).map(drop),
            2 => self
                .client
                .collection(&self.token, Collection::WatchLater, cursor)
                .map(drop),
            3 => self
                .client
                .collection(&self.token, Collection::History, cursor)
                .map(drop),
            4 => self.client.liked_videos(&self.token, cursor).map(drop),
            5 => self
                .client
                .shelf_rows(&self.token, ShelfFeed::Lives, cursor)
                .map(drop),
            6 if cursor.is_some() && term.trim().chars().count() <= 256 => {
                self.client.search(&self.token, term, cursor).map(drop)
            }
            _ => Err(SourceError::InvalidQuery),
        }
    }

    /// Read the signed TV player response once and keep it for the matching Play.
    /// Neither history nor the playback handoff changes, so no watch record is made.
    /// spec: docs/specs/youtube-source.spec.md#playback-history
    pub(super) fn prepare(&mut self, term: &str) -> Result<Value, SourceError> {
        let (video, seed): (String, [u8; 12]) =
            serde_json::from_str(term).map_err(|_| SourceError::InvalidResponse)?;
        let id = VideoId::try_from(video.as_str())?;
        let Ok(start) = yaai_youtube_source::streams::account_inventory(
            &id,
            &self.token,
            PlaybackNonce::from_seed(seed),
        ) else {
            return Ok(json!({"prepared":false}));
        };
        let Ok(inventory) = &start.inventory else {
            return Ok(json!({"prepared":false}));
        };
        let selected = &inventory.presentation;
        let reply = json!({"prepared":true,"video":selected.video,"audio":selected.audio,
            "agent":inventory.agent,"live":selected.live});
        self.prepared.keep(id, start);
        Ok(reply)
    }
}
