//! Bounded text-only fallback for a separately delivered ASS stream.
//! spec: docs/specs/player.spec.md#styled-dialogue

use super::{ParserState, parse_document};
use std::fmt::Write as _;

/// Maximum total bytes read, including graphics, fonts and comments.
const INPUT: usize = 64 * 1024 * 1024;
/// Larger individual records are skipped until the next newline.
const RECORD: usize = 64 * 1024;
/// Aggregate speech held before merging repeated animation frames.
const SPEECH: usize = 4 * 1024 * 1024;
/// Upper bound on intervals before coalescing.
const EVENTS: usize = 65_536;
/// Maximum size after adding timing and escaping markup.
const OUTPUT: usize = 8 * 1024 * 1024;

/// Keep native cue styling work bounded even for animation-heavy subtitles.
const COLORS: usize = 16;

/// Convert opaque script colors to local, numeric class names only.
fn color_class(colors: &mut Vec<u32>, color: u32) -> Option<usize> {
    if color & super::OPAQUE_ALPHA_MASK != super::OPAQUE_ALPHA_MASK {
        return None;
    }
    if let Some(index) = colors.iter().position(|value| *value == color) {
        return Some(index);
    }
    if colors.len() >= COLORS {
        return None;
    }
    let index = colors.len();
    colors.push(color);
    Some(index)
}

/// Traverse scalar boundaries once. The parser reports UTF-16 offsets, not byte indices.
fn cue(line: &super::Line, colors: &mut Vec<u32>) -> String {
    let mut out = String::with_capacity(line.text.len());
    let mut chars = line.text.chars();
    let mut units = 0_usize;
    // Escape source text before it can become a cue tag or timestamp.
    let mut write_until = |target, output: &mut String| {
        while units < target {
            let Some(ch) = chars.next() else { break };
            units = units.saturating_add(ch.len_utf16());
            match ch {
                '&' => output.push_str("&amp;"),
                '<' => output.push_str("&lt;"),
                '>' => output.push_str("&gt;"),
                _ => output.push(ch),
            }
        }
    };
    // Discarding font or size differences must not split otherwise identical cue markup.
    let mut runs = line
        .runs
        .iter()
        .map(|run| {
            let class = run.color.and_then(|value| color_class(colors, value));
            let flags = [run.bold, run.italic, run.underline].map(|value| value == Some(true));
            (run.start, run.end, (class, flags))
        })
        .peekable();
    while let Some((start, mut end, style)) = runs.next() {
        while let Some((_, stop, _)) = runs.next_if(|(at, _, next)| *at == end && *next == style) {
            end = stop;
        }
        write_until(start, &mut out);
        let (class, [bold, italic, underline]) = style;
        if let Some(index) = class {
            // Writing into a String is infallible.
            let _ = write!(out, "<c.p{index}>");
        }
        let tags = [
            (bold, "<b>", "</b>"),
            (italic, "<i>", "</i>"),
            (underline, "<u>", "</u>"),
        ];
        for (enabled, open, _) in tags {
            if enabled {
                out.push_str(open);
            }
        }
        write_until(end, &mut out);
        for (enabled, _, close) in tags.into_iter().rev() {
            if enabled {
                out.push_str(close);
            }
        }
        if class.is_some() {
            out.push_str("</c>");
        }
    }
    write_until(usize::MAX, &mut out);
    out
}

/// In-memory text for a single request. Drop on cancellation or input error.
/// spec: docs/specs/player.spec.md#styled-dialogue
#[derive(Default)]
pub struct Sidecar {
    /// Parser state shared across line boundaries.
    parser: ParserState,
    /// Opaque colors assigned a bounded generated class.
    colors: Vec<u32>,
    /// A partial line, capped independently of the caller's read size.
    partial: Vec<u8>,
    /// Number of raw input bytes seen.
    bytes: usize,
    /// Total text retained.
    speech: usize,
    /// Text first for grouping, then start and end in milliseconds.
    events: Vec<(String, u32, u32)>,
}

impl std::fmt::Debug for Sidecar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Sidecar")
            .field("events", &self.events.len())
            .finish_non_exhaustive()
    }
}

impl Default for ParserState {
    fn default() -> Self {
        Self::new()
    }
}

impl Sidecar {
    /// Append an arbitrary chunk. On false, discard this request.
    /// spec: docs/specs/player.spec.md#styled-dialogue
    #[must_use]
    pub fn push(&mut self, chunk: &[u8]) -> bool {
        self.bytes = self.bytes.saturating_add(chunk.len());
        if self.bytes > INPUT {
            return false;
        }
        for part in chunk.split_inclusive(|byte| *byte == b'\n') {
            let remaining = (RECORD + 1).saturating_sub(self.partial.len());
            self.partial.extend(part.iter().take(remaining));
            if part.ends_with(b"\n") && !self.consume() {
                return false;
            }
        }
        true
    }

    /// Parse a complete record. A dropped drawing must never expose its coordinates.
    fn consume(&mut self) -> bool {
        if self.partial.len() <= RECORD {
            let Ok(record) = std::str::from_utf8(&self.partial) else {
                return false;
            };
            if record.contains('\0') {
                return false;
            }
            parse_document(&mut self.parser, record, true, |event| {
                if let (Some((start, end)), Some(line)) = (event.interval, event.line) {
                    let rendered = cue(&line, &mut self.colors);
                    self.speech = self.speech.saturating_add(rendered.len());
                    self.events.push((rendered, start, end));
                }
            });
        }
        self.partial.clear();
        self.events.len() <= EVENTS && self.speech <= SPEECH
    }

    /// Return ordered, escaped dialogue, or no track on an empty or invalid stream.
    /// spec: docs/specs/player.spec.md#styled-dialogue
    #[must_use]
    pub fn finish(mut self) -> Option<Vec<u8>> {
        if self.bytes > INPUT || !self.consume() || self.events.is_empty() {
            return None;
        }
        self.events.sort_unstable();
        self.events.dedup_by(|next, previous| {
            if next.0 == previous.0 && next.1 <= previous.2 {
                previous.2 = previous.2.max(next.2);
                true
            } else {
                false
            }
        });
        self.events.sort_by_key(|(_, start, end)| (*start, *end));
        let mut out = String::from("WEBVTT\n\n");
        if !self.colors.is_empty() {
            out.push_str("STYLE\n");
            for (index, color) in self.colors.into_iter().enumerate() {
                let rgb = color & !super::OPAQUE_ALPHA_MASK;
                writeln!(out, "::cue(.p{index}) {{ color: #{rgb:06X}; }}").ok()?;
            }
            out.push('\n');
        }
        for (text, start, end) in self.events {
            writeln!(out, "{} --> {}", clock(start), clock(end)).ok()?;
            for line in text.lines().filter(|line| !line.trim().is_empty()) {
                writeln!(out, "{line}").ok()?;
            }
            out.push('\n');
            if out.len() > OUTPUT {
                return None;
            }
        }
        Some(out.into_bytes())
    }
}

/// Absolute `WebVTT` clock, retaining hours for long recordings.
fn clock(ms: u32) -> String {
    format!(
        "{:02}:{:02}:{:02}.{:03}",
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1000 % 60,
        ms % 1000
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// spec: docs/specs/player.spec.md#styled-dialogue
    #[test]
    fn discarded_font_size_does_not_duplicate_overlapping_speech() {
        let mut track = Sidecar::default();
        let source = concat!(
            "[Events]\nFormat: Start, End, Text\n",
            r"Dialogue: 0:00:01.00,0:00:02.00,{\b1}AB",
            "\n",
            r"Dialogue: 0:00:01.50,0:00:03.00,{\b1}A{\fs30}B",
            "\n"
        );
        assert!(track.push(source.as_bytes()));
        assert_eq!(
            track.finish().unwrap(),
            b"WEBVTT\n\n00:00:01.000 --> 00:00:03.000\n<b>AB</b>\n\n"
        );
    }

    /// spec: docs/specs/player.spec.md#styled-dialogue
    #[test]
    fn streamed_style_boundaries_preserve_surrogates_and_escape_literal_tags() {
        let mut track = Sidecar::default();
        let source = concat!(
            "[Events]\nFormat: Start, End, Text\n",
            r"Dialogue: 0:00:01.00,0:00:02.00,🌕{\c&H332211&\i1\b1\u1}字 <b>{\r}!",
            "\n",
            r"Dialogue: 0:00:02.00,0:00:03.00,🌕字 <b>!",
            "\n"
        );
        assert!(track.push(source.as_bytes()));
        let vtt = String::from_utf8(track.finish().unwrap()).unwrap();
        assert!(vtt.contains("::cue(.p0) { color: #112233; }"));
        assert!(vtt.contains("🌕<c.p0><b><i><u>字 &lt;b&gt;</u></i></b></c>!"));
        assert_eq!(vtt.matches(" --> ").count(), 2);
    }

    /// spec: docs/specs/player.spec.md#styled-dialogue
    #[test]
    fn inv_playback_001_streaming_skips_drawings_and_preserves_timed_speech() {
        let data = concat!(
            "[Events]\r\nFormat: Start, End, Text\n",
            "Dialogue: 0:00:02.00,0:00:03.50,A & <B>\\N字\n",
            "Dialogue: 0:00:01.00,0:00:02.00,A & <B>\\N字\r\n",
            "Dialogue: 0:00:01.00,0:00:02.00,{\\p1}m 0 2 l 3 4\n",
            "Dialogue: 0:00:01.25,0:00:02.25,Hello"
        );
        for chunk in [1, 7, 4096] {
            let mut sidecar = Sidecar::default();
            for block in data.as_bytes().chunks(chunk) {
                assert!(sidecar.push(block));
            }
            assert_eq!(sidecar.finish().unwrap(), "WEBVTT\n\n00:00:01.000 --> 00:00:03.500\nA &amp; &lt;B&gt;\n字\n\n00:00:01.250 --> 00:00:02.250\nHello\n\n".as_bytes());
        }
    }

    /// spec: docs/specs/player.spec.md#styled-dialogue
    #[test]
    fn palette_overflow_keeps_text_and_existing_colors() {
        let mut colors = Vec::new();
        for value in 0..16 {
            assert_eq!(
                color_class(&mut colors, 0xff00_0000 | value),
                usize::try_from(value).ok()
            );
        }
        assert_eq!(color_class(&mut colors, 0xff00_0010), None);
        assert_eq!(color_class(&mut colors, 0xff00_000a), Some(10));
        assert_eq!(color_class(&mut colors, 0x1100_000a), None);
        let line = super::super::styled(
            "",
            r"Dialogue: 0,0:00:00.00,0:00:01.00,Default,,0,0,0,,{\c&HFF0000&}OK",
        );
        assert_eq!(cue(line.first().expect("line"), &mut colors), "OK");
    }

    /// spec: docs/specs/player.spec.md#styled-dialogue
    #[test]
    fn oversize_line_resynchronizes_and_invalid_input_is_refused() {
        let mut track = Sidecar::default();
        assert!(track.push(&vec![b'x'; RECORD + 1]));
        assert!(track.push(b"\nDialogue: 0,0:00:00.00,0:00:01.00,Default,,0,0,0,,OK\n"));
        assert!(track.finish().is_some());
        let mut track = Sidecar::default();
        assert!(!track.push(b"\xff\n"));
        let mut track = Sidecar {
            bytes: INPUT,
            ..Sidecar::default()
        };
        assert!(!track.push(b"x"));
        assert!(track.finish().is_none());
    }
}
