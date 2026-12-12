//! Every distinct direct version of one item, so the caller can offer a choice of picture size.

use super::{DirectPlay, Item, PlexServerClient};
use crate::transport::Transport;
use crate::{ItemKey, PlexError};

/// Most versions returned for one item.
// spec: docs/specs/plex-source.spec.md#direct-versions
const MAX_VERSIONS: usize = 32;

/// A version's picture height in pixels, when known, and its complete direct plan.
type Version = (Option<u32>, DirectPlay);

impl<T: Transport> PlexServerClient<T> {
    /// The fresh row for `item` and one direct plan per distinct media version, from one request.
    ///
    /// Versions keep provider order, so the first entry is the plan [`Self::play_item`] returns. Each holds the
    /// version's picture height in pixels when known.
    ///
    /// # Errors
    ///
    /// Returns [`PlexError::NoDirectPlay`] when no media version has a valid part, [`PlexError::Malformed`] when
    /// the response lacks a valid row or answers for another key, or another [`PlexError`].
    // spec: docs/specs/plex-source.spec.md#direct-versions
    pub fn play_versions(&self, item: &ItemKey) -> Result<(Item, Vec<Version>), PlexError> {
        let (fresh, resume, media) = self.fetch(item)?;
        let mut versions: Vec<Version> = Vec::new();
        for media in media {
            if versions.len() == MAX_VERSIONS {
                break;
            }
            let height = media
                .height
                .as_ref()
                .and_then(serde_json::Value::as_u64)
                .filter(|h| *h > 0)
                .and_then(|h| u32::try_from(h).ok());
            let Some(play) = self.plan(media, resume) else {
                continue;
            };
            if versions.iter().all(|(_, seen)| seen.url != play.url) {
                versions.push((height, play));
            }
        }
        if versions.is_empty() {
            return Err(PlexError::NoDirectPlay);
        }
        match fresh {
            Some(fresh) if fresh.key == *item => Ok((fresh, versions)),
            _ => Err(PlexError::Malformed("metadata item")),
        }
    }
}

#[cfg(test)]
mod tests;
