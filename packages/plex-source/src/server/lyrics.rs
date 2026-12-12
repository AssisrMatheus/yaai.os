//! Timed lyrics for a track's directly played part on the chosen Plex server.
// spec: docs/specs/plex-source.spec.md#timed-lyrics

use serde::Deserialize;

use super::PlexServerClient;
use crate::transport::Transport;
use crate::wire::{self, Metadata, Stream};
use crate::{ItemKey, PlexError};

/// Plex `streamType` of a lyric track.
const LYRIC_STREAM: u8 = 4;
/// Path prefix of a lyric stream.
const STREAMS: &str = "/library/streams/";
/// Most lines accepted from one lyric stream.
const MAX_LINES: usize = 5_000;
/// Longest accepted line, in characters after cleaning.
const MAX_LINE_CHARS: usize = 1_000;

/// The lyric stream's JSON envelope. Parsed strictly: a malformed body is rejected whole.
#[derive(Debug, Deserialize)]
struct LyricsEnvelope {
    /// The container.
    #[serde(rename = "MediaContainer")]
    container: LyricsContainer,
}

/// The lyric stream's container.
#[derive(Debug, Deserialize)]
struct LyricsContainer {
    /// Parsed lyric documents; the first answers the stream.
    #[serde(default, rename = "Lyrics")]
    lyrics: Vec<Lyrics>,
}

/// One parsed lyric document.
#[derive(Debug, Deserialize)]
struct Lyrics {
    /// Whether every line carries a start offset.
    #[serde(default)]
    timed: bool,
    /// Lines in document order.
    #[serde(default, rename = "Line")]
    lines: Vec<Line>,
}

/// One lyric line.
#[derive(Debug, Deserialize)]
struct Line {
    /// Start in milliseconds from the beginning of the track.
    #[serde(default, rename = "startOffset")]
    start: Option<u64>,
    /// Text fragments in order.
    #[serde(default, rename = "Span")]
    spans: Vec<Span>,
}

/// One text fragment of a line.
#[derive(Debug, Deserialize)]
struct Span {
    /// Fragment text.
    #[serde(default)]
    text: Option<String>,
}

/// A track's lyric stream path and positive duration in milliseconds, or `None` without a lyric stream.
type Source = Option<(String, Option<u64>)>;

impl<T: Transport> PlexServerClient<T> {
    /// The track's timed lyric lines as `(start in milliseconds, plain text)`, in server order.
    ///
    /// An empty list means the track has no timed lyrics; timings are never estimated.
    ///
    /// # Errors
    ///
    /// Returns [`PlexError::NotFound`] when the item does not exist, [`PlexError::NoDirectPlay`] when it has
    /// no direct playback part, [`PlexError::Malformed`] when the row is not this track, the lyric stream
    /// path is not canonical or the lyrics fail validation, or another [`PlexError`] when a request fails.
    // spec: docs/specs/plex-source.spec.md#timed-lyrics
    pub fn timed_lyrics(&self, item: &ItemKey) -> Result<Vec<(u64, String)>, PlexError> {
        let Some((path, duration)) = self.lyric_source(item)? else {
            return Ok(Vec::new());
        };
        let body = match wire::send(&self.transport, &self.request(&path)?) {
            Err(PlexError::NotFound) => return Ok(Vec::new()),
            result => result?,
        };
        let envelope: LyricsEnvelope =
            serde_json::from_slice(&body).map_err(|_| PlexError::Malformed("lyrics"))?;
        timed_lines(envelope.container, duration)
    }

    /// The first lyric stream of the part direct playback chooses for `item`, checked against the track.
    fn lyric_source(&self, item: &ItemKey) -> Result<Source, PlexError> {
        let container =
            self.container(&self.request(&format!("/library/metadata/{}", item.as_str()))?)?;
        let Some(row) = container.metadata.into_iter().next() else {
            return Err(PlexError::Malformed("metadata item"));
        };
        let row: Metadata =
            serde_json::from_value(row).map_err(|_| PlexError::Malformed("metadata"))?;
        if row.rating_key != item.as_str() || row.kind != "track" {
            return Err(PlexError::Malformed("metadata item"));
        }
        let row_duration = row.duration;
        let (media_duration, part) = row
            .media
            .into_iter()
            .find_map(|media| {
                let part = media.parts.into_iter().next().filter(|part| {
                    part.key
                        .as_deref()
                        .and_then(|key| self.on_server(key, "/library/parts/"))
                        .is_some()
                })?;
                Some((media.duration, part))
            })
            .ok_or(PlexError::NoDirectPlay)?;
        let duration = [part.duration, media_duration, row_duration]
            .into_iter()
            .flatten()
            .find(|ms| *ms > 0);
        let Some(raw) = part.streams.into_iter().find(|entry| {
            entry.get("streamType").and_then(serde_json::Value::as_u64)
                == Some(u64::from(LYRIC_STREAM))
        }) else {
            return Ok(None);
        };
        let stream: Stream =
            serde_json::from_value(raw).map_err(|_| PlexError::Malformed("lyric stream"))?;
        let canonical = format!("{STREAMS}{}", stream.id);
        if stream.key.as_deref() != Some(canonical.as_str())
            || self.on_server(&canonical, STREAMS).is_none()
        {
            return Err(PlexError::Malformed("lyric stream"));
        }
        Ok(Some((canonical, duration)))
    }
}

/// Validated timed lines of the first lyric document, or none when it is absent or untimed.
// spec: docs/specs/plex-source.spec.md#timed-lyrics
fn timed_lines(
    container: LyricsContainer,
    duration: Option<u64>,
) -> Result<Vec<(u64, String)>, PlexError> {
    let Some(lyrics) = container.lyrics.into_iter().next() else {
        return Ok(Vec::new());
    };
    if !lyrics.timed {
        return Ok(Vec::new());
    }
    if lyrics.lines.len() > MAX_LINES {
        return Err(PlexError::Malformed("lyric size"));
    }
    let mut previous = 0;
    lyrics
        .lines
        .into_iter()
        .map(|line| {
            let start = line.start.ok_or(PlexError::Malformed("lyric timing"))?;
            if start < previous || duration.is_some_and(|end| start > end) {
                return Err(PlexError::Malformed("lyric timing"));
            }
            previous = start;
            let text = plain(&line.spans);
            if text.chars().count() > MAX_LINE_CHARS {
                return Err(PlexError::Malformed("lyric size"));
            }
            Ok((start, text))
        })
        .collect()
}

/// The spans' text joined, without control characters, trimmed.
fn plain(spans: &[Span]) -> String {
    let joined: String = spans
        .iter()
        .filter_map(|span| span.text.as_deref())
        .flat_map(str::chars)
        .filter(|c| !c.is_control())
        .collect();
    joined.trim().to_owned()
}

#[cfg(test)]
mod tests;
