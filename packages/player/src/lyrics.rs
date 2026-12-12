//! Parse LRC once, then borrow the active text in any seek order.
//! Parsing sorts line starts and skips malformed rows. Repeats share storage.
//! spec: docs/specs/player.spec.md#timed-lyrics

use std::{ops::Range, str::FromStr, time::Duration};

/// Budget for a complete UTF-8 file.
const MAX_BYTES: usize = 1_048_576;
/// Includes repeated starts and timed blanks.
const MAX_STARTS: usize = 16_384;
/// Width of the seconds field.
const SECOND_DIGITS: usize = 2;
/// Exclusive upper bound on seconds.
const SECONDS_PER_MINUTE: u64 = 60;

/// A file exceeded the parser's storage budget.
/// spec: docs/specs/player.spec.md#timed-lyrics
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limit {
    /// Source text exceeds one MiB.
    Bytes,
    /// More than 16,384 timestamps introduce lines.
    Starts,
}

impl std::fmt::Display for Limit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Bytes => f.write_str("lyrics too large, supply at most one MiB"),
            Self::Starts => f.write_str("too many lyric starts, supply at most 16384"),
        }
    }
}

impl std::error::Error for Limit {}

/// Signed milliseconds to add to the playback clock.
#[derive(Debug, Default)]
struct Offset(i32);

impl Offset {
    /// Before a delayed file begins there is no lyric clock yet.
    fn clock(&self, time: Duration) -> Option<Duration> {
        let delta = Duration::from_millis(self.0.unsigned_abs().into());
        if self.0 < 0 {
            time.checked_sub(delta)
        } else {
            // A position beyond the clock's range is past all representable cues.
            Some(time.saturating_add(delta))
        }
    }
}

/// One immutable lyric row can occur at many positions.
#[derive(Debug, Clone, Copy)]
struct RowId(usize);

/// Sorted line starts and their shared text. Default represents missing lyrics.
/// spec: docs/specs/player.spec.md#timed-lyrics
#[derive(Debug, Default)]
pub struct Lyrics {
    /// Clock correction from metadata.
    offset: Offset,
    /// Absolute starts in the file clock.
    starts: Vec<(Duration, RowId)>,
    /// Nonblank occurrences, indexed once so gaps never require a linear scan.
    phrases: Vec<usize>,
    /// Each valid source row stored once.
    rows: Vec<Row>,
}

/// Display text and word starts relative to the line.
#[derive(Debug)]
struct Row {
    /// Text without timing markers.
    text: String,
    /// A missing span ends highlighting until the next word.
    words: Vec<(Duration, Option<Range<usize>>)>,
}

/// Current line and any enhanced highlighting.
/// spec: docs/specs/player.spec.md#timed-lyrics
#[derive(Debug, PartialEq)]
pub struct ActiveLine<'a> {
    /// Whole display line.
    pub text: &'a str,
    /// Elapsed fraction, absent for an open interval.
    pub progress: Option<f64>,
    /// Absent between words and for plain LRC.
    pub word: Option<ActiveWord>,
}

/// A timed span in the active line, possibly a syllable.
/// spec: docs/specs/player.spec.md#timed-lyrics
#[derive(Debug, PartialEq)]
pub struct ActiveWord {
    /// UTF-8 byte range into the line, excluding surrounding whitespace.
    pub range: Range<usize>,
    /// Elapsed fraction, absent for an open interval.
    pub progress: Option<f64>,
}

/// Accept only unsigned ASCII digits, including leading zeros.
fn digits(field: &str) -> Option<u64> {
    field
        .bytes()
        .all(|b| b.is_ascii_digit())
        .then(|| field.parse().ok())?
}

/// Decode a complete timestamp without floating-point rounding.
fn timestamp(tag: &str) -> Option<Duration> {
    let (minutes, rest) = tag.split_once(':')?;
    let (seconds, millis) = if let Some((seconds, fraction)) = rest.split_once('.') {
        let scale = match fraction.len() {
            1 => 100,
            2 => 10,
            3 => 1,
            _ => return None,
        };
        (seconds, digits(fraction)?.checked_mul(scale)?)
    } else {
        (rest, 0)
    };
    if seconds.len() != SECOND_DIGITS || digits(seconds)? >= SECONDS_PER_MINUTE {
        return None;
    }
    let total = digits(minutes)?
        .checked_mul(SECONDS_PER_MINUTE)?
        .checked_add(digits(seconds)?)?;
    Duration::from_secs(total).checked_add(Duration::from_millis(millis))
}

/// Append one span and keep its trimmed boundaries in the display text.
fn append_word(row: &mut Row, start: Duration, span: &str) -> Option<()> {
    if row
        .words
        .last()
        .is_some_and(|(previous, _)| *previous >= start)
    {
        return None;
    }
    row.text.push_str(span);
    let from = row.text.len().checked_sub(span.trim_start().len())?;
    let end = from.checked_add(span.trim().len())?;
    row.words.push((start, (from < end).then_some(from..end)));
    Some(())
}

/// Translate absolute enhanced markers once so repeats need no extra parsing.
fn parse_row(text: &str, first: Duration) -> Option<Row> {
    let mut row = Row {
        text: String::new(),
        words: Vec::new(),
    };
    let Some((prefix, markers)) = text.split_once('<') else {
        row.text.push_str(text);
        return Some(row);
    };
    if !prefix.is_empty() {
        append_word(&mut row, Duration::ZERO, prefix)?;
    }
    for marker in markers.split('<') {
        let (tag, span) = marker.split_once('>')?;
        append_word(&mut row, timestamp(tag)?.checked_sub(first)?, span)?;
    }
    if row.text.trim().is_empty() {
        row.text.clear();
    }
    Some(row)
}

/// Read all consecutive line starts, discarding malformed rows as a unit.
fn add_row(lyrics: &mut Lyrics, line: &str) -> Result<(), Limit> {
    let mut rest = line;
    let before = lyrics.starts.len();
    let id = RowId(lyrics.rows.len());
    while let Some(tagged) = rest.strip_prefix('[') {
        let Some((tag, tail)) = tagged.split_once(']') else {
            lyrics.starts.truncate(before);
            return Ok(());
        };
        let Some(time) = timestamp(tag) else {
            lyrics.starts.truncate(before);
            return Ok(());
        };
        if lyrics.starts.len() == MAX_STARTS {
            return Err(Limit::Starts);
        }
        lyrics.starts.push((time, id));
        rest = tail;
    }
    if let Some(&(first, _)) = lyrics.starts.get(before) {
        if let Some(row) = parse_row(rest.trim(), first) {
            lyrics.rows.push(row);
        } else {
            lyrics.starts.truncate(before);
        }
    }
    Ok(())
}

/// spec: docs/specs/player.spec.md#timed-lyrics
impl FromStr for Lyrics {
    type Err = Limit;

    fn from_str(input: &str) -> Result<Self, Limit> {
        if input.len() > MAX_BYTES {
            return Err(Limit::Bytes);
        }
        let mut lyrics = Self::default();
        for line in input.trim_start_matches('\u{feff}').lines().map(str::trim) {
            if let Some(offset) = line
                .strip_prefix("[offset:")
                .and_then(|s| s.strip_suffix(']'))
                && let Ok(value) = offset.trim().parse()
            {
                lyrics.offset = Offset(value);
            } else {
                add_row(&mut lyrics, line)?;
            }
        }
        lyrics.index_phrases();
        Ok(lyrics)
    }
}

/// Find the last started entry and cap it at the earlier known end.
fn interval<T>(
    items: &[(Duration, T)],
    now: Duration,
    limit: Option<Duration>,
) -> Option<(&T, Duration, Option<Duration>)> {
    let next = items.partition_point(|(start, _)| *start <= now);
    let (start, value) = items.get(next.checked_sub(1)?)?;
    let end = items
        .get(next)
        .map(|(time, _)| *time)
        .into_iter()
        .chain(limit)
        .min();
    if end.is_some_and(|end| end <= now) {
        return None;
    }
    Some((
        value,
        now.checked_sub(*start)?,
        end.and_then(|end| end.checked_sub(*start)),
    ))
}

/// Provider text and absolute media times. Do not parse the text as markup.
pub struct TimedLine {
    /// First instant of the line.
    pub start: Duration,
    /// Display text as received.
    pub text: String,
    /// In display order, possibly empty.
    pub words: Vec<TimedWord>,
}

impl std::fmt::Debug for TimedLine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TimedLine")
            .field("start", &self.start)
            .finish_non_exhaustive()
    }
}

/// Provider word or syllable, with byte boundaries into the containing line.
#[derive(Debug)]
pub struct TimedWord {
    /// Inclusive media timestamp.
    pub start: Duration,
    /// Optional end before the next cue.
    pub end: Option<Duration>,
    /// UTF-8 byte span.
    pub range: Range<usize>,
}

/// Preserve explicit gaps, including after the last word.
fn markers(line: &TimedLine) -> Option<Vec<(Duration, Option<Range<usize>>)>> {
    let mut output = Vec::new();
    for (index, word) in line.words.iter().enumerate() {
        if line.text.get(word.range.clone())?.trim().is_empty() {
            return None;
        }
        let next = line.words.get(index.checked_add(1)?);
        if next.is_some_and(|n| n.start <= word.start || n.range.start < word.range.end) {
            return None;
        }
        output.push((
            word.start.checked_sub(line.start)?,
            Some(word.range.clone()),
        ));
        if let Some(end) = word.end {
            if end <= word.start {
                return None;
            }
            if next.is_none_or(|n| end < n.start) {
                output.push((end.checked_sub(line.start)?, None));
            }
        }
    }
    Some(output)
}

impl Lyrics {
    /// Build an immutable timeline without repackaging provider data into LRC.
    /// # Errors
    /// Returns a limit error for excessive lines, text or cue count.
    pub fn from_timed(lines: impl IntoIterator<Item = TimedLine>) -> Result<Self, Limit> {
        let mut lyrics = Self::default();
        let mut bytes = 0usize;
        for line in lines {
            if lyrics.starts.len() == MAX_STARTS {
                return Err(Limit::Starts);
            }
            bytes = bytes.saturating_add(line.text.len());
            if bytes > MAX_BYTES {
                return Err(Limit::Bytes);
            }
            let words = if line.words.len() > line.text.len() {
                Vec::new()
            } else {
                markers(&line).unwrap_or_default()
            };
            lyrics.starts.push((line.start, RowId(lyrics.rows.len())));
            lyrics.rows.push(Row {
                text: line.text,
                words,
            });
        }
        lyrics.index_phrases();
        Ok(lyrics)
    }

    /// Sort once, retaining only the last occurrence at each shared timestamp.
    fn index_phrases(&mut self) {
        self.starts.sort_by_key(|(start, _)| *start);
        self.starts.dedup_by(|later, earlier| {
            if later.0 != earlier.0 {
                return false;
            }
            earlier.1 = later.1;
            true
        });
        self.phrases = self
            .starts
            .iter()
            .enumerate()
            .filter_map(|(index, (_, id))| {
                self.rows
                    .get(id.0)
                    .filter(|row| !row.text.trim().is_empty())
                    .map(|_| index)
            })
            .collect();
    }

    /// Return the number of elapsed starts and the nearest surrounding phrases.
    /// An instrumental gap occupies the center like any other timed occurrence.
    /// spec: docs/specs/player.spec.md#timed-lyrics
    #[must_use]
    pub fn context_at(
        &self,
        position: Duration,
        duration: Option<Duration>,
    ) -> (usize, Option<&str>, Option<&str>) {
        let count = self.offset.clock(position).map_or(0, |now| {
            self.starts.partition_point(|(start, _)| *start <= now)
        });
        if duration.is_some_and(|end| position >= end) {
            return (count, None, None);
        }
        let phrase = |ordinal: usize| {
            let (start, id) = self.starts.get(*self.phrases.get(ordinal)?)?;
            if duration
                .is_some_and(|end| self.offset.clock(end).is_none_or(|limit| *start >= limit))
            {
                return None;
            }
            Some(self.rows.get(id.0)?.text.as_str())
        };
        let before = self
            .phrases
            .partition_point(|index| *index < count.saturating_sub(1));
        let after = self.phrases.partition_point(|index| *index < count);
        (count, before.checked_sub(1).and_then(phrase), phrase(after))
    }

    /// True when no line can be displayed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.rows.iter().all(|row| row.text.trim().is_empty())
    }

    /// Borrow the active line in logarithmic time in line starts and word count.
    /// Returns nothing before the first line, during blanks or at media end.
    /// spec: docs/specs/player.spec.md#timed-lyrics
    #[must_use]
    pub fn at(&self, position: Duration, duration: Option<Duration>) -> Option<ActiveLine<'_>> {
        if duration.is_some_and(|end| position >= end) {
            return None;
        }
        let now = self.offset.clock(position)?;
        let limit = duration.and_then(|end| self.offset.clock(end));
        let (id, elapsed, length) = interval(&self.starts, now, limit)?;
        let row = self.rows.get(id.0)?;
        if row.text.is_empty() {
            return None;
        }
        let word = interval(&row.words, elapsed, length).and_then(|(range, spent, span)| {
            Some(ActiveWord {
                range: range.clone()?,
                progress: span.map(|end| spent.div_duration_f64(end)),
            })
        });
        Some(ActiveLine {
            text: &row.text,
            progress: length.map(|end| elapsed.div_duration_f64(end)),
            word,
        })
    }
}

#[cfg(test)]
mod tests {
    //! spec: docs/specs/player.spec.md#timed-lyrics
    use super::{ActiveLine, ActiveWord, Limit, Lyrics};
    use std::time::Duration;

    #[test]
    fn surrounding_phrases_follow_gaps_repeats_and_reverse_seeks() {
        let lyrics: Lyrics = "[00:01]A\n[00:02]\n[00:03]ignored\n[00:03]A\n[00:04]B"
            .parse()
            .expect("lyrics");
        let frame =
            |second| lyrics.context_at(Duration::from_secs(second), Some(Duration::from_secs(4)));
        assert_eq!(frame(0), (0, None, Some("A")));
        assert_eq!(frame(1), (1, None, Some("A")));
        assert_eq!(frame(3), (3, Some("A"), None));
        assert_eq!(frame(2), (2, Some("A"), Some("A")));
        assert_eq!(frame(4), (4, None, None));
        assert_eq!(
            lyrics.at(Duration::from_secs(3), None).expect("cue").text,
            "A"
        );
    }

    /// Provider words preserve whitespace and seekable gaps. Invalid ranges keep plain text.
    #[test]
    fn structured_words_and_gaps() {
        use super::{TimedLine, TimedWord};
        let timeline = Lyrics::from_timed([
            TimedLine {
                start: ms(4000),
                text: "雪".into(),
                words: vec![TimedWord {
                    start: ms(4000),
                    end: None,
                    range: 0..1,
                }],
            },
            TimedLine {
                start: ms(1000),
                text: "雪 <3".into(),
                words: vec![
                    TimedWord {
                        start: ms(1100),
                        end: Some(ms(1500)),
                        range: 0..3,
                    },
                    TimedWord {
                        start: ms(2000),
                        end: None,
                        range: 4..6,
                    },
                ],
            },
        ])
        .unwrap();
        assert!(!timeline.is_empty());
        let at = |t| timeline.at(ms(t), None).unwrap();
        assert_eq!(at(4100).text, "雪");
        assert!(at(4100).word.is_none());
        assert_eq!(at(2100).word.unwrap().range, 4..6);
        assert!(at(1500).word.is_none());
        assert_eq!(at(1100).word.unwrap().range, 0..3);
        assert!(at(1099).word.is_none());
    }

    /// Express playback positions at LRC precision.
    fn ms(value: u64) -> Duration {
        Duration::from_millis(value)
    }

    /// spec: docs/specs/player.spec.md#timed-lyrics
    #[test]
    fn seeks_replay_multilingual_words_and_preserve_internal_spaces() {
        let lyrics = "\u{feff}[00:01.5][00:07.500]<00:02>雪  <00:03.00>ماء<00:04>\r\n[00:05.5]\r\n[offset:+500]".parse::<Lyrics>().unwrap();
        assert_eq!(
            lyrics.at(ms(8500), None),
            Some(ActiveLine {
                text: "雪  ماء",
                progress: None,
                word: Some(ActiveWord {
                    range: 5..11,
                    progress: Some(0.0)
                }),
            })
        );
        assert_eq!(
            lyrics.at(ms(2000), None),
            Some(ActiveLine {
                text: "雪  ماء",
                progress: Some(0.25),
                word: Some(ActiveWord {
                    range: 0..3,
                    progress: Some(0.5)
                }),
            })
        );
        assert_eq!(lyrics.at(ms(999), None), None);
        assert_eq!(lyrics.at(ms(1000), None).and_then(|line| line.word), None);
        assert_eq!(lyrics.at(ms(3500), None).and_then(|line| line.word), None);
        assert_eq!(lyrics.at(ms(5000), None), None);
    }

    /// spec: docs/specs/player.spec.md#timed-lyrics
    #[test]
    fn delayed_lines_sort_and_resolve_ties_before_seeking() {
        let lyrics = "[offset:+42]\n[01:01.011]later\n[00:00]first\n[00:00]last\n[offset:-100]\n[offset:2147483648]".parse::<Lyrics>().unwrap();
        assert_eq!(lyrics.at(ms(99), None), None);
        assert_eq!(
            lyrics.at(ms(100), None),
            Some(ActiveLine {
                text: "last",
                progress: Some(0.0),
                word: None
            })
        );
        assert_eq!(
            lyrics.at(ms(61110), None).map(|line| line.text),
            Some("last")
        );
        assert_eq!(
            lyrics.at(ms(61111), None).map(|line| line.text),
            Some("later")
        );
    }

    /// spec: docs/specs/player.spec.md#timed-lyrics
    #[test]
    fn next_line_and_media_end_cap_the_last_word() {
        let lyrics = "[00:00]a <00:01>b<00:08>c\n[00:03]<00:03>d"
            .parse::<Lyrics>()
            .unwrap();
        assert_eq!(
            lyrics.at(ms(2000), None).and_then(|line| line.word),
            Some(ActiveWord {
                range: 2..3,
                progress: Some(0.5)
            })
        );
        assert_eq!(
            lyrics.at(ms(500), None).and_then(|line| line.word),
            Some(ActiveWord {
                range: 0..1,
                progress: Some(0.5)
            })
        );
        assert_eq!(
            lyrics.at(ms(4000), Some(ms(5000))),
            Some(ActiveLine {
                text: "d",
                progress: Some(0.5),
                word: Some(ActiveWord {
                    range: 0..1,
                    progress: Some(0.5)
                })
            })
        );
        assert_eq!(lyrics.at(ms(5000), Some(ms(5000))), None);
        assert_eq!(
            lyrics.at(Duration::MAX, None).and_then(|line| line.word),
            Some(ActiveWord {
                range: 0..1,
                progress: None
            })
        );
    }

    /// spec: docs/specs/player.spec.md#timed-lyrics
    #[test]
    fn missing_or_malformed_rows_leave_no_phantom_starts() {
        assert_eq!(Lyrics::default().at(Duration::ZERO, None), None);
        for row in [
            "",
            "untimed",
            "[00:01]<00:01>  <00:02>",
            "[ar:artist]",
            "[00:60]x",
            "[0:0]x",
            "[+1:00]x",
            "[00:01.]x",
            "[00:01.0000]x",
            "[00:01.1x]x",
            "[18446744073709551615:00]x",
            "[00:01][broken",
            "[00:01]<00:00>x",
            "[00:01]<00:02>x<00:02>y",
            "[00:01]<00:02>x<00:01>y",
            "[00:01]<00:01x",
        ] {
            assert_eq!(
                row.parse::<Lyrics>().unwrap().at(Duration::MAX, None),
                None,
                "unexpected active row for {row:?}"
            );
        }
        let mixed = "[00:00]valid\n[00:01][00:60]bad\n[00:02]<oops>"
            .parse::<Lyrics>()
            .unwrap();
        assert_eq!(
            mixed.at(ms(3000), None),
            Some(ActiveLine {
                text: "valid",
                progress: None,
                word: None
            })
        );
    }

    /// spec: docs/specs/player.spec.md#timed-lyrics
    #[test]
    fn file_and_repeat_limits_accept_exact_budgets() {
        let mut file = "[00:00]".repeat(16_384);
        file.push_str(&"x".repeat(933_888));
        assert_eq!(
            file.parse::<Lyrics>()
                .unwrap()
                .at(Duration::ZERO, None)
                .map(|line| line.text.len()),
            Some(933_888)
        );
        file.push('x');
        assert_eq!(file.parse::<Lyrics>().err(), Some(Limit::Bytes));
        assert_eq!(
            "[00:00]".repeat(16_385).parse::<Lyrics>().err(),
            Some(Limit::Starts)
        );
    }
}
