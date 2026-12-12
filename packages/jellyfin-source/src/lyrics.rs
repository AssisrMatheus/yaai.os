//! Synchronized lyrics for one audio item from Jellyfin.
//! Translates 100 ns provider ticks and UTF-16 cue indices into absolute
//! media-clock durations and Rust UTF-8 byte ranges.
//! spec: docs/specs/jellyfin-source.spec.md#synchronized-lyrics

use std::{fmt, ops::Range, time::Duration};

use serde::Deserialize;
use serde_json::Value;

use super::{Error, Jellyfin, catalogue::ItemId};

/// Jellyfin tick rate: 100 ns ticks per second.
const TICKS_PER_SECOND: i128 = 10_000_000;
/// Nanoseconds per Jellyfin tick.
const NANOS_PER_TICK: i128 = 100;
/// Maximum lyric lines accepted from one response, matching the player budget.
/// spec: docs/specs/jellyfin-source.spec.md#synchronized-lyrics
const MAX_LINES: usize = 16_384;
/// Maximum word cues accepted for one lyric line.
/// spec: docs/specs/jellyfin-source.spec.md#synchronized-lyrics
const MAX_CUES_PER_LINE: usize = 4_096;

/// One timed word or syllable span inside a lyric line.
/// Timestamps are on the absolute media clock; `range` indexes UTF-8 bytes of
/// the enclosing [`Line::text`].
/// spec: docs/specs/jellyfin-source.spec.md#synchronized-lyrics
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word {
    /// Absolute media-clock start of this word.
    pub start: Duration,
    /// Optional absolute media-clock end of this word.
    pub end: Option<Duration>,
    /// Non-empty UTF-8 byte range into [`Line::text`], aligned to char boundaries.
    pub range: Range<usize>,
}

/// One timed lyric line on the absolute media clock.
/// `Debug` omits lyric text so diagnostics never record lyrics.
/// spec: docs/specs/jellyfin-source.spec.md#synchronized-lyrics
#[derive(Clone, PartialEq, Eq)]
pub struct Line {
    /// Absolute media-clock start of this line.
    pub start: Duration,
    /// Display text as provided (may be empty for a timed blank).
    pub text: String,
    /// Ordered, non-overlapping word cues, empty for plain lines or discarded bad cues.
    pub words: Vec<Word>,
}

impl fmt::Debug for Line {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Line")
            .field("start", &self.start)
            .field("words", &self.words)
            .finish_non_exhaustive()
    }
}

/// Top-level Jellyfin `LyricDto` payload.
/// spec: docs/specs/jellyfin-source.spec.md#synchronized-lyrics
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawLyrics {
    /// Optional provider metadata carrying offset and sync flags.
    #[serde(default)]
    metadata: Option<RawMetadata>,
    /// Individual lyric lines in provider order.
    lyrics: Vec<RawLine>,
}

/// Subset of Jellyfin `LyricMetadata` needed for timing.
/// spec: docs/specs/jellyfin-source.spec.md#synchronized-lyrics
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawMetadata {
    /// Lyric offset compared to audio in 100 ns ticks (positive advances lyrics).
    #[serde(default)]
    offset: Option<i64>,
    /// Provider sync flag; explicit `false` marks untimed lyrics.
    #[serde(default)]
    is_synced: Option<bool>,
}

/// Wire shape of Jellyfin `LyricLine`.
/// spec: docs/specs/jellyfin-source.spec.md#synchronized-lyrics
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawLine {
    /// Line text; cues index this string in UTF-16 code units.
    text: String,
    /// Absolute start time in 100 ns ticks, absent on untimed lines.
    #[serde(default)]
    start: Option<i64>,
    /// Raw cue payload decoded separately so bad cues keep the line.
    #[serde(default)]
    cues: Option<Value>,
}

/// Wire shape of Jellyfin `LyricLineCue`.
/// spec: docs/specs/jellyfin-source.spec.md#synchronized-lyrics
#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct RawCue {
    /// Start UTF-16 code-unit index in the line text.
    position: i32,
    /// Exclusive end UTF-16 code-unit index in the line text.
    end_position: i32,
    /// Absolute cue start in 100 ns ticks.
    start: i64,
    /// Optional absolute cue end in 100 ns ticks.
    #[serde(default)]
    end: Option<i64>,
}

/// Convert non-negative Jellyfin ticks within the signed 64-bit tick clock to a [`Duration`].
fn ticks_to_duration(ticks: i128) -> Option<Duration> {
    if ticks < 0 || ticks > i128::from(i64::MAX) {
        return None;
    }
    let secs = u64::try_from(ticks.checked_div(TICKS_PER_SECOND)?).ok()?;
    let rem = ticks.checked_rem(TICKS_PER_SECOND)?;
    let nanos = u32::try_from(rem.checked_mul(NANOS_PER_TICK)?).ok()?;
    Some(Duration::new(secs, nanos))
}

/// Validate a non-negative provider timestamp and apply the provider offset.
/// Positive offsets advance lyrics (`raw - offset`); negative offsets delay them.
fn shift_ticks(raw: i64, offset: i64) -> Option<i128> {
    if raw < 0 {
        return None;
    }
    let shifted = i128::from(raw).checked_sub(i128::from(offset))?;
    (shifted <= i128::from(i64::MAX)).then_some(shifted)
}

/// Map each UTF-16 scalar boundary to its UTF-8 byte offset, ending with the string end.
fn utf16_boundaries(text: &str) -> Option<Vec<(usize, usize)>> {
    let mut boundaries = Vec::new();
    let mut utf16 = 0usize;
    for (utf8, ch) in text.char_indices() {
        boundaries.push((utf16, utf8));
        utf16 = utf16.checked_add(ch.len_utf16())?;
    }
    boundaries.push((utf16, text.len()));
    Some(boundaries)
}

/// Translate one UTF-16 code-unit offset to its exact UTF-8 byte boundary.
fn utf16_to_utf8(boundaries: &[(usize, usize)], pos: usize) -> Option<usize> {
    let index = boundaries
        .binary_search_by_key(&pos, |&(utf16, _)| utf16)
        .ok()?;
    boundaries.get(index).map(|&(_, utf8)| utf8)
}

/// Translate UTF-16 cue spans and timestamps, returning `None` if any cue is invalid.
/// spec: docs/specs/jellyfin-source.spec.md#synchronized-lyrics
fn validate_cues(
    text: &str,
    raw_line_start: i64,
    offset: i64,
    cues: &[RawCue],
) -> Option<Vec<Word>> {
    let boundaries = utf16_boundaries(text)?;
    let mut words: Vec<Word> = Vec::with_capacity(cues.len());
    let mut prev_utf8_end = 0usize;
    let mut prev_raw_start: Option<i64> = None;
    let mut prev_raw_end: Option<i64> = None;

    for cue in cues {
        let pos = usize::try_from(cue.position).ok()?;
        let end_pos = usize::try_from(cue.end_position).ok()?;
        if end_pos <= pos {
            return None;
        }
        let range_start = utf16_to_utf8(&boundaries, pos)?;
        let range_end = utf16_to_utf8(&boundaries, end_pos)?;
        if range_start < prev_utf8_end || range_end <= range_start {
            return None;
        }

        if cue.start < raw_line_start {
            return None;
        }
        if prev_raw_start.is_some_and(|prev| cue.start <= prev) {
            return None;
        }
        if prev_raw_end.is_some_and(|prev_end| cue.start < prev_end) {
            return None;
        }

        let shifted_start = shift_ticks(cue.start, offset)?;
        let shifted_end = match cue.end {
            Some(raw_end) => {
                if raw_end <= cue.start {
                    return None;
                }
                Some(shift_ticks(raw_end, offset)?)
            }
            None => None,
        };

        prev_utf8_end = range_end;
        prev_raw_start = Some(cue.start);
        prev_raw_end = cue.end;

        // * An earlier open-ended cue is superseded at `shifted_start`; if that
        // boundary is at or before zero, the earlier cue ended before playback began.
        if shifted_start <= 0
            && words
                .last()
                .is_some_and(|prev| prev.start == Duration::ZERO && prev.end.is_none())
        {
            let _ = words.pop();
        }
        if shifted_end.is_some_and(|end| end <= 0) {
            continue;
        }

        let start = ticks_to_duration(shifted_start.max(0))?;
        let end = match shifted_end {
            Some(value) => Some(ticks_to_duration(value)?),
            None => None,
        };
        words.push(Word {
            start,
            end,
            range: range_start..range_end,
        });
    }

    Some(words)
}

/// Decode and validate word cues for one line. Any malformed cue discards
/// the line's cues while keeping the line itself.
/// spec: docs/specs/jellyfin-source.spec.md#synchronized-lyrics
fn parse_cues(text: &str, raw_line_start: i64, offset: i64, raw_cues: Option<Value>) -> Vec<Word> {
    let Some(raw_cues) = raw_cues else {
        return Vec::new();
    };
    if raw_cues.is_null() {
        return Vec::new();
    }
    let Ok(cues) = serde_json::from_value::<Vec<RawCue>>(raw_cues) else {
        return Vec::new();
    };
    if cues.is_empty() || cues.len() > MAX_CUES_PER_LINE {
        return Vec::new();
    }
    validate_cues(text, raw_line_start, offset, &cues).unwrap_or_default()
}

/// Validate and translate a decoded Jellyfin lyric payload into media-clock lines.
/// spec: docs/specs/jellyfin-source.spec.md#synchronized-lyrics
fn parse_lyrics(raw: RawLyrics) -> Result<Vec<Line>, Error> {
    if raw.lyrics.len() > MAX_LINES {
        return Err(Error::InvalidResponse);
    }
    let (offset, is_synced) = match raw.metadata {
        Some(meta) => (meta.offset.unwrap_or(0), meta.is_synced),
        None => (0, None),
    };
    if is_synced == Some(false) {
        return Ok(Vec::new());
    }
    let mut lines = Vec::new();
    for raw_line in raw.lyrics {
        let Some(raw_start) = raw_line.start else {
            continue;
        };
        let shifted = shift_ticks(raw_start, offset).ok_or(Error::InvalidResponse)?;
        let start = ticks_to_duration(shifted.max(0)).ok_or(Error::InvalidResponse)?;
        let words = parse_cues(&raw_line.text, raw_start, offset, raw_line.cues);
        lines.push((
            shifted,
            Line {
                start,
                text: raw_line.text,
                words,
            },
        ));
    }
    // * Sort by unclipped shifted ticks so unsorted lines that both clamp to zero
    // keep chronological order before downstream last-row-wins tie breaking.
    lines.sort_by_key(|(shifted, _)| *shifted);
    Ok(lines.into_iter().map(|(_, line)| line).collect())
}

impl Jellyfin {
    /// Read synchronized lyrics for one audio item via one bounded blocking GET
    /// to `Audio/{id}/Lyrics` on the configured origin with the session header.
    /// Returns an empty vector when the item has no lyrics (HTTP 404) or only
    /// untimed lyrics. Lines are returned in ascending media-clock order.
    /// spec: docs/specs/jellyfin-source.spec.md#synchronized-lyrics
    /// # Errors
    /// Returns authorization, HTTP, transport, or malformed/oversized response errors.
    pub fn lyrics(&self, item: &ItemId) -> Result<Vec<Line>, Error> {
        let url = self
            .server
            .endpoint(&format!("Audio/{}/Lyrics", item.as_ref()))?;
        let request = self.server.client.get(url);
        let raw: RawLyrics = match self.server.send(request, self.authorization()) {
            Ok(raw) => raw,
            Err(Error::Http(404)) => return Ok(Vec::new()),
            Err(error) => return Err(error),
        };
        parse_lyrics(raw)
    }
}

#[cfg(test)]
mod tests {
    //! Offline tests of Jellyfin synchronized lyrics against upstream shapes.
    use super::*;
    use crate::{Fixture, MAX_BODY};
    use reqwest::{Method, StatusCode, header::AUTHORIZATION};
    use serde_json::json;
    use std::cell::{Cell, RefCell};

    /// Prefixed origin to verify reverse-proxy paths are preserved.
    const BASE: &str = "https://media.invalid/jellyfin";

    thread_local! {
        /// Request count seen by the active fixture in the current test.
        static CALLS: Cell<usize> = const { Cell::new(0) };
        /// Queued HTTP response returned by `queued_fixture`.
        static REPLY: RefCell<(StatusCode, Vec<u8>)> = const { RefCell::new((StatusCode::OK, Vec::new())) };
    }

    /// Build a worker session backed by an offline request handler.
    fn session(fixture: Fixture) -> Jellyfin {
        CALLS.with(|calls| calls.set(0));
        let mut client = Jellyfin::restore(BASE, "tv", "user", "private-token").unwrap();
        client.server.fixture = Some(fixture);
        client
    }

    /// Build a session that asserts request origin/auth and serves one queued reply.
    fn responding(status: StatusCode, body: Vec<u8>) -> Jellyfin {
        REPLY.with(|reply| *reply.borrow_mut() = (status, body));
        session(|request| {
            CALLS.with(|calls| calls.set(calls.get().saturating_add(1)));
            assert_eq!(request.method(), Method::GET);
            assert_eq!(
                request.url().as_str(),
                "https://media.invalid/jellyfin/Audio/song1/Lyrics"
            );
            assert_eq!(request.url().query(), None);
            let auth = &request.headers()[AUTHORIZATION];
            assert!(auth.is_sensitive());
            let header = auth.to_str().unwrap();
            assert!(header.contains(r#"DeviceId="tv""#));
            assert!(header.ends_with(r#"Token="private-token""#));
            assert!(!request.url().as_str().contains("private-token"));
            REPLY.with(|reply| reply.borrow().clone())
        })
    }

    /// Serialize a JSON fixture into an HTTP 200 response.
    fn ok_json(value: &Value) -> Jellyfin {
        responding(StatusCode::OK, serde_json::to_vec(value).unwrap())
    }

    /// Validated track identifier shared by tests.
    fn item() -> ItemId {
        "song1".parse().unwrap()
    }

    /// Request count recorded since `session`.
    fn calls() -> usize {
        CALLS.with(Cell::get)
    }

    /// Shorthand for a millisecond duration.
    const fn ms(value: u64) -> Duration {
        Duration::from_millis(value)
    }

    /// spec: docs/specs/jellyfin-source.spec.md#synchronized-lyrics
    #[test]
    fn converts_ticks_utf16_cues_blanks_and_sorts_stably_on_configured_origin() {
        let client = ok_json(&json!({
            "Metadata": { "Artist": "Artist", "Title": "Track" },
            "Lyrics": [
                {
                    "Text": "second at tie",
                    "Start": 50_000_000
                },
                {
                    "Text": "雪  🎵 ماء",
                    "Start": 68_400_001,
                    "Cues": [
                        { "Position": 0, "EndPosition": 1, "Start": 68_400_001, "End": 72_000_000 },
                        { "Position": 3, "EndPosition": 5, "Start": 75_600_000, "End": 78_700_000 },
                        { "Position": 6, "EndPosition": 9, "Start": 81_900_000, "End": null }
                    ]
                },
                {
                    "Text": "",
                    "Start": 50_000_000
                },
                {
                    "Text": "first  line",
                    "Start": 0,
                    "Cues": [
                        { "Position": 0, "EndPosition": 5, "Start": 0, "End": 10_000_000 },
                        { "Position": 7, "EndPosition": 11, "Start": 10_000_000, "End": 50_000_000 }
                    ]
                }
            ]
        }));
        let lines = client.lyrics(&item()).unwrap();
        assert_eq!(calls(), 1);
        assert_eq!(lines.len(), 4);

        assert_eq!(lines[0].start, Duration::ZERO);
        assert_eq!(lines[0].text, "first  line");
        assert_eq!(
            lines[0].words,
            vec![
                Word {
                    start: Duration::ZERO,
                    end: Some(ms(1_000)),
                    range: 0..5,
                },
                Word {
                    start: ms(1_000),
                    end: Some(ms(5_000)),
                    range: 7..11,
                },
            ]
        );
        assert_eq!(
            lines[0].text.get(lines[0].words[0].range.clone()),
            Some("first")
        );
        assert_eq!(
            lines[0].text.get(lines[0].words[1].range.clone()),
            Some("line")
        );

        // Tie at 5s preserves provider order so downstream last-row-wins matches LRC.
        assert_eq!(lines[1].start, ms(5_000));
        assert_eq!(lines[1].text, "second at tie");
        assert_eq!(lines[1].words, []);
        assert_eq!(lines[2].start, ms(5_000));
        assert_eq!(lines[2].text, "");
        assert_eq!(lines[2].words, []);

        // 100 ns precision and UTF-16 -> UTF-8 across 3-byte, 4-byte surrogate pair, and 2-byte chars.
        assert_eq!(lines[3].start, Duration::new(6, 840_000_100));
        assert_eq!(lines[3].text, "雪  🎵 ماء");
        assert_eq!(
            lines[3].words,
            vec![
                Word {
                    start: Duration::new(6, 840_000_100),
                    end: Some(ms(7_200)),
                    range: 0..3,
                },
                Word {
                    start: ms(7_560),
                    end: Some(ms(7_870)),
                    range: 5..9,
                },
                Word {
                    start: ms(8_190),
                    end: None,
                    range: 10..16,
                },
            ]
        );
        assert_eq!(
            lines[3].text.get(lines[3].words[0].range.clone()),
            Some("雪")
        );
        assert_eq!(
            lines[3].text.get(lines[3].words[1].range.clone()),
            Some("🎵")
        );
        assert_eq!(
            lines[3].text.get(lines[3].words[2].range.clone()),
            Some("ماء")
        );
    }

    /// spec: docs/specs/jellyfin-source.spec.md#synchronized-lyrics
    #[test]
    fn translates_zwj_emoji_sequence_utf16_boundaries() {
        let client = ok_json(&json!({
            "Lyrics": [
                {
                    "Text": "a👨‍👩‍👧b",
                    "Start": 10_000_000,
                    "Cues": [
                        { "Position": 0, "EndPosition": 1, "Start": 10_000_000, "End": 11_000_000 },
                        { "Position": 1, "EndPosition": 9, "Start": 11_000_000, "End": 12_000_000 },
                        { "Position": 9, "EndPosition": 10, "Start": 12_000_000, "End": 13_000_000 }
                    ]
                }
            ]
        }));
        let lines = client.lyrics(&item()).unwrap();
        assert_eq!(calls(), 1);
        assert_eq!(lines.len(), 1);
        assert_eq!(
            lines[0].text.get(lines[0].words[0].range.clone()),
            Some("a")
        );
        assert_eq!(
            lines[0].text.get(lines[0].words[1].range.clone()),
            Some("👨‍👩‍👧")
        );
        assert_eq!(
            lines[0].text.get(lines[0].words[2].range.clone()),
            Some("b")
        );
    }

    /// spec: docs/specs/jellyfin-source.spec.md#synchronized-lyrics
    #[test]
    fn applies_positive_and_negative_provider_offsets() {
        // Positive offset (+500 ms) advances lyrics, clamping pre-zero starts and
        // dropping cues that ended at or before media start zero.
        let advanced = ok_json(&json!({
            "Metadata": { "Offset": 5_000_000 },
            "Lyrics": [
                {
                    "Text": "early line",
                    "Start": 2_000_000,
                    "Cues": [
                        { "Position": 0, "EndPosition": 5, "Start": 2_000_000, "End": 4_000_000 },
                        { "Position": 6, "EndPosition": 10, "Start": 4_000_000, "End": 8_000_000 }
                    ]
                },
                {
                    "Text": "open superseded",
                    "Start": 1_000_000,
                    "Cues": [
                        { "Position": 0, "EndPosition": 4, "Start": 1_000_000, "End": null },
                        { "Position": 5, "EndPosition": 15, "Start": 2_000_000, "End": 3_000_000 }
                    ]
                },
                {
                    "Text": "later",
                    "Start": 15_000_000,
                    "Cues": [
                        { "Position": 0, "EndPosition": 5, "Start": 15_000_000, "End": 20_000_000 }
                    ]
                }
            ]
        }));
        let lines = advanced.lyrics(&item()).unwrap();
        assert_eq!(calls(), 1);
        assert_eq!(lines[0].start, Duration::ZERO);
        assert_eq!(lines[0].text, "open superseded");
        assert_eq!(lines[0].words, []);
        assert_eq!(lines[1].start, Duration::ZERO);
        assert_eq!(lines[1].text, "early line");
        assert_eq!(
            lines[1].words,
            vec![Word {
                start: Duration::ZERO,
                end: Some(ms(300)),
                range: 6..10,
            }]
        );
        assert_eq!(lines[2].start, ms(1_000));
        assert_eq!(
            lines[2].words,
            vec![Word {
                start: ms(1_000),
                end: Some(ms(1_500)),
                range: 0..5,
            }]
        );

        // Negative offset (-250 ms) delays both lines and cues.
        let delayed = ok_json(&json!({
            "Metadata": { "Offset": -2_500_000 },
            "Lyrics": [
                {
                    "Text": "hold",
                    "Start": 0,
                    "Cues": [
                        { "Position": 0, "EndPosition": 4, "Start": 0, "End": 10_000_000 }
                    ]
                }
            ]
        }));
        let lines = delayed.lyrics(&item()).unwrap();
        assert_eq!(calls(), 1);
        assert_eq!(lines[0].start, ms(250));
        assert_eq!(lines[0].words[0].start, ms(250));
        assert_eq!(lines[0].words[0].end, Some(ms(1_250)));
    }

    /// Assert that malformed cues are discarded while the enclosing line survives.
    fn assert_bad_cues_keep_line(text: &str, cues: &Value) {
        let client = ok_json(&json!({
            "Lyrics": [{ "Text": text, "Start": 10_000_000, "Cues": cues }]
        }));
        let lines = client.lyrics(&item()).unwrap();
        assert_eq!(calls(), 1);
        assert_eq!(lines.len(), 1, "line must survive bad cues for {text}");
        assert_eq!(lines[0].start, ms(1_000));
        assert_eq!(lines[0].text, text);
        assert_eq!(lines[0].words, [], "bad cues must be dropped for {text}");
    }

    /// spec: docs/specs/jellyfin-source.spec.md#synchronized-lyrics
    #[test]
    fn cue_limit_is_inclusive_for_valid_consecutive_words() {
        for (count, expected) in [(4096usize, 4096usize), (4097, 0)] {
            let text = "a".repeat(count);
            let cues:Vec<Value> = (0..count).map(|i| {
                let tick = i64::try_from(i).unwrap().checked_mul(10_000).unwrap();
                json!({"Position":i,"EndPosition":i.checked_add(1).unwrap(),"Start":tick,"End":tick.checked_add(10_000).unwrap()})
            }).collect();
            let client = ok_json(&json!({"Lyrics":[{"Text":text,"Start":0,"Cues":cues}]}));
            let lines = client.lyrics(&item()).unwrap();
            assert_eq!(lines.len(), 1);
            assert_eq!(lines[0].text.len(), count);
            assert_eq!(lines[0].words.len(), expected);
        }
    }

    /// spec: docs/specs/jellyfin-source.spec.md#synchronized-lyrics
    #[test]
    fn keeps_line_when_cue_ranges_or_shapes_are_malformed() {
        for (text, cues) in [
            ("non array", json!(42)),
            (
                "missing field",
                json!([{ "Position": 0, "Start": 10_000_000 }]),
            ),
            (
                "negative pos",
                json!([{ "Position": -1, "EndPosition": 2, "Start": 10_000_000 }]),
            ),
            (
                "empty range",
                json!([{ "Position": 2, "EndPosition": 2, "Start": 10_000_000 }]),
            ),
            (
                "inverted range",
                json!([{ "Position": 3, "EndPosition": 1, "Start": 10_000_000 }]),
            ),
            (
                "out of bounds",
                json!([{ "Position": 0, "EndPosition": 99, "Start": 10_000_000 }]),
            ),
            (
                "🎵 surrogate split",
                json!([{ "Position": 0, "EndPosition": 1, "Start": 10_000_000 }]),
            ),
            (
                "🎵 end split",
                json!([{ "Position": 1, "EndPosition": 2, "Start": 10_000_000 }]),
            ),
            (
                "overlapping text",
                json!([
                    { "Position": 0, "EndPosition": 4, "Start": 10_000_000, "End": 11_000_000 },
                    { "Position": 3, "EndPosition": 6, "Start": 11_000_000, "End": 12_000_000 }
                ]),
            ),
            (
                "backwards text",
                json!([
                    { "Position": 4, "EndPosition": 6, "Start": 10_000_000, "End": 11_000_000 },
                    { "Position": 0, "EndPosition": 3, "Start": 11_000_000, "End": 12_000_000 }
                ]),
            ),
        ] {
            assert_bad_cues_keep_line(text, &cues);
        }
    }

    /// spec: docs/specs/jellyfin-source.spec.md#synchronized-lyrics
    #[test]
    fn keeps_line_when_cue_timestamps_are_invalid_or_unordered() {
        for (text, cues) in [
            (
                "before line",
                json!([{ "Position": 0, "EndPosition": 3, "Start": 9_999_999 }]),
            ),
            (
                "negative cue start",
                json!([{ "Position": 0, "EndPosition": 3, "Start": -1 }]),
            ),
            (
                "duplicate cue start",
                json!([
                    { "Position": 0, "EndPosition": 3, "Start": 10_000_000 },
                    { "Position": 4, "EndPosition": 6, "Start": 10_000_000 }
                ]),
            ),
            (
                "overlapping cue time",
                json!([
                    { "Position": 0, "EndPosition": 3, "Start": 10_000_000, "End": 13_000_000 },
                    { "Position": 4, "EndPosition": 6, "Start": 12_000_000, "End": 14_000_000 }
                ]),
            ),
            (
                "zero duration",
                json!([{ "Position": 0, "EndPosition": 3, "Start": 10_000_000, "End": 10_000_000 }]),
            ),
            (
                "end before start",
                json!([{ "Position": 0, "EndPosition": 3, "Start": 10_000_000, "End": 9_000_000 }]),
            ),
        ] {
            assert_bad_cues_keep_line(text, &cues);
        }

        // Cue end tick overflow with negative offset also drops cues while keeping the line.
        let overflow_cue = ok_json(&json!({
            "Metadata": { "Offset": -10_000 },
            "Lyrics": [{
                "Text": "safe line",
                "Start": 10_000_000,
                "Cues": [{ "Position": 0, "EndPosition": 4, "Start": 10_000_000, "End": i64::MAX }]
            }]
        }));
        let lines = overflow_cue.lyrics(&item()).unwrap();
        assert_eq!(calls(), 1);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "safe line");
        assert_eq!(lines[0].words, []);
    }

    /// spec: docs/specs/jellyfin-source.spec.md#synchronized-lyrics
    #[test]
    fn returns_empty_for_missing_or_untimed_lyrics_and_skips_untimed_rows() {
        let missing = responding(StatusCode::NOT_FOUND, b"no lyrics".to_vec());
        assert_eq!(missing.lyrics(&item()), Ok(Vec::new()));
        assert_eq!(calls(), 1);

        let empty = ok_json(&json!({ "Lyrics": [] }));
        assert_eq!(empty.lyrics(&item()), Ok(Vec::new()));
        assert_eq!(calls(), 1);

        let txt = ok_json(&json!({
            "Metadata": {},
            "Lyrics": [
                { "Text": "plain one", "Start": null },
                { "Text": "plain two" }
            ]
        }));
        assert_eq!(txt.lyrics(&item()), Ok(Vec::new()));
        assert_eq!(calls(), 1);

        let unsynced = ok_json(&json!({
            "Metadata": { "IsSynced": false },
            "Lyrics": [{ "Text": "ignored", "Start": 10_000_000 }]
        }));
        assert_eq!(unsynced.lyrics(&item()), Ok(Vec::new()));
        assert_eq!(calls(), 1);

        let mixed = ok_json(&json!({
            "Lyrics": [
                { "Text": "header" },
                { "Text": "timed", "Start": 20_000_000 }
            ]
        }));
        let lines = mixed.lyrics(&item()).unwrap();
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "timed");
        assert_eq!(lines[0].start, ms(2_000));
    }

    /// spec: docs/specs/jellyfin-source.spec.md#synchronized-lyrics
    #[test]
    fn rejects_invalid_timestamps_malformed_payloads_auth_errors_redirects_and_limits() {
        for (status, expected) in [
            (StatusCode::UNAUTHORIZED, Error::Unauthorized),
            (StatusCode::FORBIDDEN, Error::Unauthorized),
            (StatusCode::FOUND, Error::Http(302)),
            (StatusCode::SERVICE_UNAVAILABLE, Error::Http(503)),
        ] {
            let client = responding(status, b"secret lyric payload private-token".to_vec());
            let err = client.lyrics(&item()).unwrap_err();
            assert_eq!(calls(), 1);
            assert_eq!(err, expected);
            let diag = format!("{err:?}{err}");
            assert!(!diag.contains("secret"));
            assert!(!diag.contains("private-token"));
        }

        for invalid in [
            b"not json secret-lyric".to_vec(),
            b"{}".to_vec(),
            br#"{"Lyrics":null}"#.to_vec(),
            br#"{"Lyrics":[{"Start":100}]}"#.to_vec(),
            br#"{"Lyrics":[{"Text":"secret-lyric","Start":-1}]}"#.to_vec(),
            br#"{"Metadata":{"Offset":-100},"Lyrics":[{"Text":"secret-lyric","Start":-1}]}"#
                .to_vec(),
            br#"{"Lyrics":[{"Text":"secret-lyric","Start":12.5}]}"#.to_vec(),
            br#"{"Metadata":{"Offset":"bad"},"Lyrics":[]}"#.to_vec(),
            format!(
                r#"{{"Metadata":{{"Offset":-1}},"Lyrics":[{{"Text":"secret-lyric","Start":{}}}]}}"#,
                i64::MAX
            )
            .into_bytes(),
        ] {
            let client = responding(StatusCode::OK, invalid);
            let err = client.lyrics(&item()).unwrap_err();
            assert_eq!(calls(), 1);
            assert_eq!(err, Error::InvalidResponse);
            let diag = format!("{err:?}{err}");
            assert!(!diag.contains("secret-lyric"));
        }

        // Body limit (4 MiB).
        let mut oversized_body = br#"{"Lyrics":[]}"#.to_vec();
        oversized_body.resize(
            usize::try_from(MAX_BODY).unwrap().checked_add(1).unwrap(),
            b' ',
        );
        let client = responding(StatusCode::OK, oversized_body);
        assert_eq!(client.lyrics(&item()), Err(Error::InvalidResponse));
        assert_eq!(calls(), 1);

        // Exact line-count budget (16,384 accepted, 16,385 rejected).
        let build_lines = |count: usize| {
            let mut body = String::from(r#"{"Lyrics":["#);
            for i in 0..count {
                if i > 0 {
                    body.push(',');
                }
                body.push_str(r#"{"Text":"","Start":0}"#);
            }
            body.push_str("]}");
            body.into_bytes()
        };
        let exact = responding(StatusCode::OK, build_lines(MAX_LINES));
        assert_eq!(exact.lyrics(&item()).unwrap().len(), MAX_LINES);
        assert_eq!(calls(), 1);

        let too_many = responding(
            StatusCode::OK,
            build_lines(MAX_LINES.checked_add(1).unwrap()),
        );
        assert_eq!(too_many.lyrics(&item()), Err(Error::InvalidResponse));
        assert_eq!(calls(), 1);
    }

    /// spec: docs/specs/jellyfin-source.spec.md#synchronized-lyrics
    #[test]
    fn debug_and_errors_omit_lyric_text() {
        let client = ok_json(&json!({
            "Lyrics": [{ "Text": "confidential verse", "Start": 10_000_000 }]
        }));
        let lines = client.lyrics(&item()).unwrap();
        assert_eq!(calls(), 1);
        assert!(!format!("{lines:?}").contains("confidential verse"));
        assert!(!format!("{:?}", lines[0]).contains("confidential verse"));
    }
}
