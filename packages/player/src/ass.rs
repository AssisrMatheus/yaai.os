//! Portable ASS/SSA dialogue styling for native text renderers.
//! Parses header styles and inline overrides into UTF-16 runs without bitmap output or drawings.
//! spec: docs/specs/player.spec.md#styled-dialogue
//! INV-PLAYBACK-001

use std::collections::BTreeMap;

/// Streamed dialogue for a player without access to the original text track.
/// spec: docs/specs/player.spec.md#styled-dialogue
pub mod sidecar;

/// Maximum accepted byte length for the header input (1 MiB).
const MAX_HEADER_BYTES: usize = 1_048_576;
/// Maximum accepted byte length for the sample input (1 MiB).
const MAX_SAMPLE_BYTES: usize = 1_048_576;
/// Maximum number of distinct named styles stored from headers and sample sections.
const MAX_STYLES: usize = 512;
/// Maximum number of dialogue lines emitted from one call.
const MAX_LINES: usize = 4_096;
/// Maximum UTF-8 byte length kept for a single rendered dialogue line (16 KiB).
const MAX_LINE_BYTES: usize = 16_384;
/// Maximum styled runs retained on a single dialogue line.
const MAX_RUNS_PER_LINE: usize = 256;
/// Maximum override tags processed on a single dialogue line.
const MAX_TAGS_PER_LINE: usize = 512;
/// Maximum UTF-8 byte length for a font or style name.
const MAX_NAME_BYTES: usize = 128;
/// Maximum columns inspected on a `Format:` line.
const MAX_FORMAT_COLUMNS: usize = 64;
/// Maximum hex digits accepted in an ASS `&HAABBGGRR&` colour literal.
const MAX_COLOR_HEX_DIGITS: usize = 8;
/// Maximum hex digits accepted in an ASS `&HAA&` alpha literal.
const MAX_ALPHA_HEX_DIGITS: usize = 2;
/// Minimum ASS font weight treated as bold.
const BOLD_WEIGHT_MIN: i32 = 550;
/// Milliseconds per ASS karaoke centisecond.
const MS_PER_CENTISECOND: u32 = 10;
/// Default straight RGB (white) used when only alpha is overridden.
const DEFAULT_RGB: u32 = 0x00FF_FFFF;
/// Opaque alpha mask in straight `0xAARRGGBB`.
const OPAQUE_ALPHA_MASK: u32 = 0xFF00_0000;

/// One styled dialogue line with plain display text and UTF-16 attribute runs.
/// spec: docs/specs/player.spec.md#styled-dialogue
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// Initial style size before any inline overrides, in script units.
    pub base_size: Option<u16>,
    /// Display text with ASS override blocks stripped and line breaks expanded.
    pub text: String,
    /// Ordered, non-overlapping UTF-16 half-open runs carrying at least one active attribute.
    pub runs: Vec<Run>,
}

/// One half-open UTF-16 styled span inside a [`Line`].
/// spec: docs/specs/player.spec.md#styled-dialogue
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Run {
    /// Inclusive UTF-16 code-unit start offset into [`Line::text`].
    pub start: usize,
    /// Exclusive UTF-16 code-unit end offset into [`Line::text`].
    pub end: usize,
    /// Font family name from style or `\fn`.
    pub font: Option<String>,
    /// Primary text colour in straight `0xAARRGGBB`.
    pub color: Option<u32>,
    /// Bold weight flag from style or `\b`.
    pub bold: Option<bool>,
    /// Italic flag from style or `\i`.
    pub italic: Option<bool>,
    /// Underline flag from style or `\u`.
    pub underline: Option<bool>,
    /// Strike-out flag from style or `\s`.
    pub strike: Option<bool>,
    /// Font size in ASS script units from style or `\fs`.
    pub size: Option<u16>,
    /// Half-open karaoke interval `(start_ms, end_ms)` relative to the line start.
    pub karaoke_ms: Option<(u32, u32)>,
}

/// Parse ASS/SSA header styles and sample dialogue lines into portable UTF-16 styled runs.
///
/// `header` may be empty or contain `[Script Info]`, `[V4+ Styles]` / `[V4 Styles]`, and an
/// optional `[Events]` `Format:` line. `sample` may be a full ASS/SSA file or one or more
/// `Dialogue:` lines with an optional `Format:` line (including Matroska's eleven-column layout).
///
/// # Contract
/// - Returns lines in input order, omitting empty or drawing-only (`\p1`+) dialogue lines.
/// - Each [`Line::runs`] entry is non-empty (`start < end`), half-open in UTF-16 code units of
///   [`Line::text`], strictly ordered and non-overlapping, coalesced across adjacent identical
///   attributes, and carries at least one active attribute.
/// - Runs in linear time with bounded budgets (1 MiB header/sample, 512 styles, 4,096 lines,
///   16 KiB per line, 256 runs per line, 512 tags per line, 128-byte names). Inputs exceeding
///   the 1 MiB header or sample limit return an empty vector.
///
/// ```
/// use yaai_player::ass;
///
/// let sample = "Dialogue: 0,0:00:00.00,0:00:02.00,Default,,0,0,0,,Hi {\\b1}there";
/// let lines = ass::styled("", sample);
/// assert_eq!(lines[0].text, "Hi there");
/// assert_eq!(lines[0].runs[0].start, 3);
/// assert_eq!(lines[0].runs[0].end, 8);
/// assert_eq!(lines[0].runs[0].bold, Some(true));
/// ```
///
/// spec: docs/specs/player.spec.md#styled-dialogue
/// INV-PLAYBACK-001
#[must_use]
pub fn styled(header: &str, sample: &str) -> Vec<Line> {
    let mut lines = Vec::new();
    parse_sample(header, sample, |event| {
        lines.extend(event.line);
    });
    lines
}

/// A source event matched against decoded text before native layout.
/// spec: docs/specs/player.spec.md#styled-dialogue
#[derive(Debug)]
pub struct Event<'a> {
    /// Original dialogue text with inline tags.
    pub field: &'a str,
    /// Start and exclusive end in sample-relative milliseconds when both are valid.
    pub interval: Option<(u32, u32)>,
    /// No speech for an empty or vector-only event.
    pub line: Option<Line>,
}

/// Match original dialogue fields with their speech. Empty or drawing-only fields
/// have no line. Oversized fields are omitted so native playback retains the full text.
/// spec: docs/specs/player.spec.md#styled-dialogue
#[must_use]
pub fn mapped<'a>(header: &str, sample: &'a str) -> Vec<Event<'a>> {
    let mut entries = Vec::new();
    parse_sample(header, sample, |event| {
        if event.field.len() <= MAX_LINE_BYTES {
            entries.push(event);
        }
    });
    entries
}

/// Share the same header state and override budgets between both consumers.
fn parse_sample<'a>(header: &str, sample: &'a str, emit: impl FnMut(Event<'a>)) {
    if header.len() > MAX_HEADER_BYTES || sample.len() > MAX_SAMPLE_BYTES {
        return;
    }
    let mut state = ParserState::new();
    parse_document(&mut state, header, false, |_| {});
    state.section = Section::None;
    parse_document(&mut state, sample, true, emit);
}

/// Active INI-style section while scanning an ASS/SSA document.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    /// Outside any named section (accepts bare events `Format:` and `Dialogue:` lines).
    None,
    /// `[Script Info]` metadata section.
    ScriptInfo,
    /// `[V4+ Styles]` ASS style definitions.
    StylesV4Plus,
    /// `[V4 Styles]` SSA style definitions.
    StylesV4,
    /// `[Events]` dialogue section.
    Events,
    /// Any other section (`[Fonts]`, `[Graphics]`, etc.), ignored.
    Other,
}

/// Column indices parsed from a styles `Format:` line.
#[derive(Debug, Clone, Copy)]
struct StyleFormat {
    /// `Name` column index.
    name: Option<usize>,
    /// `Fontname` column index.
    font: Option<usize>,
    /// `Fontsize` column index.
    size: Option<usize>,
    /// `PrimaryColour` column index.
    primary_color: Option<usize>,
    /// SSA v4 `AlphaLevel` column index.
    alpha_level: Option<usize>,
    /// `Bold` column index.
    bold: Option<usize>,
    /// `Italic` column index.
    italic: Option<usize>,
    /// `Underline` column index.
    underline: Option<usize>,
    /// `StrikeOut` column index.
    strike: Option<usize>,
}

impl StyleFormat {
    /// Standard `[V4+ Styles]` column layout.
    const fn v4_plus() -> Self {
        Self {
            name: Some(0),
            font: Some(1),
            size: Some(2),
            primary_color: Some(3),
            alpha_level: None,
            bold: Some(7),
            italic: Some(8),
            underline: Some(9),
            strike: Some(10),
        }
    }

    /// Standard `[V4 Styles]` column layout.
    const fn v4() -> Self {
        Self {
            name: Some(0),
            font: Some(1),
            size: Some(2),
            primary_color: Some(3),
            alpha_level: Some(16),
            bold: Some(7),
            italic: Some(8),
            underline: None,
            strike: None,
        }
    }

    /// Parse a styles `Format:` column list.
    fn parse(columns: &str) -> Self {
        let mut fmt = Self {
            name: None,
            font: None,
            size: None,
            primary_color: None,
            alpha_level: None,
            bold: None,
            italic: None,
            underline: None,
            strike: None,
        };
        for (idx, raw) in columns.split(',').take(MAX_FORMAT_COLUMNS).enumerate() {
            let col = raw.trim();
            if col.eq_ignore_ascii_case("name") {
                fmt.name = Some(idx);
            } else if col.eq_ignore_ascii_case("fontname") {
                fmt.font = Some(idx);
            } else if col.eq_ignore_ascii_case("fontsize") {
                fmt.size = Some(idx);
            } else if col.eq_ignore_ascii_case("primarycolour")
                || col.eq_ignore_ascii_case("primarycolor")
            {
                fmt.primary_color = Some(idx);
            } else if col.eq_ignore_ascii_case("alphalevel") {
                fmt.alpha_level = Some(idx);
            } else if col.eq_ignore_ascii_case("bold") {
                fmt.bold = Some(idx);
            } else if col.eq_ignore_ascii_case("italic") {
                fmt.italic = Some(idx);
            } else if col.eq_ignore_ascii_case("underline") {
                fmt.underline = Some(idx);
            } else if col.eq_ignore_ascii_case("strikeout") {
                fmt.strike = Some(idx);
            }
        }
        fmt
    }
}

/// Column indices parsed from an events `Format:` line.
#[derive(Debug, Clone, Copy)]
struct EventsFormat {
    /// Total columns declared in `Format:`.
    columns: usize,
    /// Sample-relative start column.
    start: Option<usize>,
    /// Exclusive end column.
    end: Option<usize>,
    /// `Style` column index.
    style: Option<usize>,
    /// `Text` column index.
    text: Option<usize>,
}

impl EventsFormat {
    /// Standard ten-column ASS `[Events]` layout.
    const fn default_ass() -> Self {
        Self {
            columns: 10,
            start: Some(1),
            end: Some(2),
            style: Some(3),
            text: Some(9),
        }
    }

    /// Parse an events `Format:` column list.
    fn parse(columns: &str) -> Self {
        let mut fmt = Self {
            columns: 0,
            start: None,
            end: None,
            style: None,
            text: None,
        };
        for (idx, raw) in columns.split(',').take(MAX_FORMAT_COLUMNS).enumerate() {
            let col = raw.trim();
            if col.eq_ignore_ascii_case("start") {
                fmt.start = Some(idx);
            } else if col.eq_ignore_ascii_case("end") {
                fmt.end = Some(idx);
            } else if col.eq_ignore_ascii_case("style") {
                fmt.style = Some(idx);
            } else if col.eq_ignore_ascii_case("text") {
                fmt.text = Some(idx);
            }
            fmt.columns = idx.saturating_add(1);
        }
        fmt
    }
}

/// Resolved typography attributes for a named style or active inline state.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct StyleAttrs {
    /// Font family name.
    font: Option<String>,
    /// Primary RGB in low 24 bits (`0x00RRGGBB`).
    rgb: Option<u32>,
    /// Straight alpha (`0xFF` opaque, `0x00` transparent).
    alpha: Option<u8>,
    /// Bold weight flag.
    bold: Option<bool>,
    /// Italic flag.
    italic: Option<bool>,
    /// Underline flag.
    underline: Option<bool>,
    /// Strike-out flag.
    strike: Option<bool>,
    /// Font size in ASS units.
    size: Option<u16>,
    /// Active karaoke millisecond range relative to the line start.
    karaoke_ms: Option<(u32, u32)>,
}

impl StyleAttrs {
    /// Combine RGB and straight alpha into straight `0xAARRGGBB`.
    fn color(&self) -> Option<u32> {
        match (self.rgb, self.alpha) {
            (Some(rgb), Some(alpha)) => Some((u32::from(alpha) << 24) | rgb),
            (Some(rgb), None) => Some(OPAQUE_ALPHA_MASK | rgb),
            (None, Some(alpha)) => Some((u32::from(alpha) << 24) | DEFAULT_RGB),
            (None, None) => None,
        }
    }

    /// True when at least one style or karaoke attribute is active.
    const fn has_any(&self) -> bool {
        self.font.is_some()
            || self.rgb.is_some()
            || self.alpha.is_some()
            || self.bold.is_some()
            || self.italic.is_some()
            || self.underline.is_some()
            || self.strike.is_some()
            || self.size.is_some()
            || self.karaoke_ms.is_some()
    }

    /// True when this state has the exact same observable attributes as an emitted [`Run`].
    fn matches_run(&self, run: &Run) -> bool {
        self.font == run.font
            && self.color() == run.color
            && self.bold == run.bold
            && self.italic == run.italic
            && self.underline == run.underline
            && self.strike == run.strike
            && self.size == run.size
            && self.karaoke_ms == run.karaoke_ms
    }

    /// Materialise a [`Run`] covering `[start, end)`.
    fn to_run(&self, start: usize, end: usize) -> Run {
        Run {
            start,
            end,
            font: self.font.clone(),
            color: self.color(),
            bold: self.bold,
            italic: self.italic,
            underline: self.underline,
            strike: self.strike,
            size: self.size,
            karaoke_ms: self.karaoke_ms,
        }
    }

    /// Overwrite visual style fields from `source` while preserving active karaoke timing.
    fn reset_visual_from(&mut self, source: &Self) {
        self.font.clone_from(&source.font);
        self.rgb = source.rgb;
        self.alpha = source.alpha;
        self.bold = source.bold;
        self.italic = source.italic;
        self.underline = source.underline;
        self.strike = source.strike;
        self.size = source.size;
    }
}

/// Shared parser state carried from `header` into `sample`.
#[derive(Debug)]
struct ParserState {
    /// Current document section.
    section: Section,
    /// When true (`WrapStyle: 2`), `\n` emits a hard newline instead of a space.
    hard_soft_break: bool,
    /// Active column layout for `Style:` lines.
    style_format: StyleFormat,
    /// Active column layout for `Dialogue:` lines.
    events_format: EventsFormat,
    /// Named styles indexed by canonical lowercase name (deterministic ordering).
    styles: BTreeMap<String, StyleAttrs>,
}

impl ParserState {
    /// Initialise default ASS v4+ parsing state.
    const fn new() -> Self {
        Self {
            section: Section::None,
            hard_soft_break: false,
            style_format: StyleFormat::v4_plus(),
            events_format: EventsFormat::default_ass(),
            styles: BTreeMap::new(),
        }
    }
}

/// Mutable builder for one dialogue line.
struct LineBuilder<'a> {
    /// Named styles available for `\r<style>` lookups.
    styles: &'a BTreeMap<String, StyleAttrs>,
    /// Base style resolved from the `Dialogue:` line's `Style` column.
    line_style: StyleAttrs,
    /// Currently active base style (changed by `\r<style>`).
    active_style: StyleAttrs,
    /// Active inline styling state applied to emitted text.
    current: StyleAttrs,
    /// Accumulated display text.
    text: String,
    /// Current UTF-16 code-unit length of `text`.
    utf16_len: usize,
    /// Accumulated styled runs.
    runs: Vec<Run>,
    /// Current karaoke clock in milliseconds relative to line start.
    karaoke_clock_ms: u32,
    /// True when `\n` expands to `\n` (`WrapStyle: 2`).
    hard_soft_break: bool,
    /// True while inside ASS vector drawing mode (`\p1` and above).
    drawing_mode: bool,
    /// Number of override tags processed on this line.
    tags_seen: usize,
}

impl<'a> LineBuilder<'a> {
    /// Initialise a builder with the resolved line style.
    fn new(
        styles: &'a BTreeMap<String, StyleAttrs>,
        line_style: StyleAttrs,
        hard_soft_break: bool,
    ) -> Self {
        let active_style = line_style.clone();
        let current = line_style.clone();
        Self {
            styles,
            line_style,
            active_style,
            current,
            text: String::new(),
            utf16_len: 0,
            runs: Vec::new(),
            karaoke_clock_ms: 0,
            hard_soft_break,
            drawing_mode: false,
            tags_seen: 0,
        }
    }

    /// Append a single character if within `MAX_LINE_BYTES` and update styled runs.
    fn push_char(&mut self, ch: char) {
        let Some(next_bytes) = self.text.len().checked_add(ch.len_utf8()) else {
            return;
        };
        if next_bytes > MAX_LINE_BYTES {
            return;
        }
        let start = self.utf16_len;
        let Some(end) = start.checked_add(ch.len_utf16()) else {
            return;
        };
        self.text.push(ch);
        self.utf16_len = end;
        self.record_span(start, end);
    }

    /// Append a slice of display text within `MAX_LINE_BYTES` and update styled runs.
    fn push_str(&mut self, segment: &str) {
        if segment.is_empty() {
            return;
        }
        if self
            .text
            .len()
            .checked_add(segment.len())
            .is_some_and(|total| total <= MAX_LINE_BYTES)
        {
            let added_utf16 = segment
                .chars()
                .map(char::len_utf16)
                .fold(0usize, usize::saturating_add);
            let start = self.utf16_len;
            let Some(end) = start.checked_add(added_utf16) else {
                return;
            };
            self.text.push_str(segment);
            self.utf16_len = end;
            self.record_span(start, end);
            return;
        }
        for ch in segment.chars() {
            if self
                .text
                .len()
                .checked_add(ch.len_utf8())
                .is_none_or(|total| total > MAX_LINE_BYTES)
            {
                break;
            }
            self.push_char(ch);
        }
    }

    /// Record or coalesce a UTF-16 span for the current style state.
    fn record_span(&mut self, start: usize, end: usize) {
        if start >= end || !self.current.has_any() {
            return;
        }
        if let Some(last) = self.runs.last_mut()
            && last.end == start
            && self.current.matches_run(last)
        {
            last.end = end;
            return;
        }
        if self.runs.len() < MAX_RUNS_PER_LINE {
            self.runs.push(self.current.to_run(start, end));
        }
    }

    /// Finalise into a [`Line`], returning `None` for empty or drawing-only lines.
    fn finish(self) -> Option<Line> {
        if self.text.is_empty() {
            return None;
        }
        Some(Line {
            base_size: self.line_style.size,
            text: self.text,
            runs: self.runs,
        })
    }
}

/// Strip an ASCII case-insensitive prefix without unchecked string slicing.
fn strip_ascii_prefix<'a>(line: &'a str, prefix: &str) -> Option<&'a str> {
    let (head, tail) = line.split_at_checked(prefix.len())?;
    head.eq_ignore_ascii_case(prefix).then_some(tail)
}

/// Normalise a style name for lookup: trim whitespace, drop one optional leading `*`, ASCII-lowercase.
fn canonical_style_key(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let stripped = trimmed.strip_prefix('*').unwrap_or(trimmed).trim();
    if stripped.is_empty() || stripped.len() > MAX_NAME_BYTES {
        return None;
    }
    Some(stripped.to_ascii_lowercase())
}

/// Parse an ASS/SSA document (either header or sample), optionally emitting dialogue lines.
fn parse_document<'a>(
    state: &mut ParserState,
    input: &'a str,
    emit_dialogue: bool,
    mut emit: impl FnMut(Event<'a>),
) {
    let mut count = 0_usize;
    for raw_line in input.trim_start_matches('\u{feff}').lines() {
        let trimmed_start = raw_line.trim_start();
        let trimmed = trimmed_start.trim_end();
        if trimmed.is_empty() || trimmed.starts_with(';') || trimmed.starts_with("!:") {
            continue;
        }
        if let Some(section_name) = trimmed.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            enter_section(state, section_name.trim());
            continue;
        }
        match state.section {
            Section::ScriptInfo => parse_script_info_line(state, trimmed),
            Section::StylesV4Plus | Section::StylesV4 => parse_style_section_line(state, trimmed),
            Section::None | Section::Events => {
                if let Some(rest) = strip_ascii_prefix(trimmed, "Format:") {
                    state.events_format = EventsFormat::parse(rest);
                } else if emit_dialogue
                    && let Some(rest) = strip_ascii_prefix(trimmed_start, "Dialogue:")
                {
                    if count >= MAX_LINES {
                        break;
                    }
                    let payload = rest.strip_prefix(' ').unwrap_or(rest);
                    if let Some(event) = parse_dialogue_line(state, payload) {
                        count = count.saturating_add(1);
                        emit(event);
                    }
                }
            }
            Section::Other => {}
        }
    }
}

/// Transition to a named INI section and install its default format when entering a styles section.
fn enter_section(state: &mut ParserState, name: &str) {
    if name.eq_ignore_ascii_case("script info") {
        state.section = Section::ScriptInfo;
    } else if name.eq_ignore_ascii_case("v4+ styles") {
        state.section = Section::StylesV4Plus;
        state.style_format = StyleFormat::v4_plus();
    } else if name.eq_ignore_ascii_case("v4 styles") {
        state.section = Section::StylesV4;
        state.style_format = StyleFormat::v4();
    } else if name.eq_ignore_ascii_case("events") {
        state.section = Section::Events;
    } else {
        state.section = Section::Other;
    }
}

/// Extract supported `[Script Info]` settings (`WrapStyle`).
fn parse_script_info_line(state: &mut ParserState, trimmed: &str) {
    if let Some(value) = strip_ascii_prefix(trimmed, "WrapStyle:") {
        let value = value.trim();
        if value == "2" {
            state.hard_soft_break = true;
        } else if value.parse::<u8>().is_ok() {
            state.hard_soft_break = false;
        }
    }
}

/// Parse one line inside `[V4+ Styles]` or `[V4 Styles]`.
fn parse_style_section_line(state: &mut ParserState, trimmed: &str) {
    if let Some(rest) = strip_ascii_prefix(trimmed, "Format:") {
        state.style_format = StyleFormat::parse(rest);
    } else if let Some(rest) = strip_ascii_prefix(trimmed, "Style:") {
        parse_style_definition(state, rest);
    }
}

/// Parse a `Style:` definition and store it under its canonical name up to `MAX_STYLES`.
fn parse_style_definition(state: &mut ParserState, payload: &str) {
    let fmt = state.style_format;
    let Some(name_col) = fmt.name else {
        return;
    };
    let mut name: Option<&str> = None;
    let mut attrs = StyleAttrs::default();
    let mut alpha_level: Option<u8> = None;

    for (idx, field) in payload.split(',').take(MAX_FORMAT_COLUMNS).enumerate() {
        let value = field.trim();
        if idx == name_col {
            name = Some(value);
        } else if fmt.font == Some(idx) {
            if !value.is_empty() && value.len() <= MAX_NAME_BYTES {
                attrs.font = Some(value.to_owned());
            }
        } else if fmt.size == Some(idx) {
            attrs.size = parse_font_size(value);
        } else if fmt.primary_color == Some(idx) {
            if let Some((rgb, alpha)) = parse_style_color(value) {
                attrs.rgb = Some(rgb);
                attrs.alpha = Some(alpha);
            }
        } else if fmt.alpha_level == Some(idx) {
            alpha_level = value.parse::<u8>().ok();
        } else if fmt.bold == Some(idx) {
            attrs.bold = parse_bold_value(value);
        } else if fmt.italic == Some(idx) {
            attrs.italic = parse_toggle_value(value);
        } else if fmt.underline == Some(idx) {
            attrs.underline = parse_toggle_value(value);
        } else if fmt.strike == Some(idx) {
            attrs.strike = parse_toggle_value(value);
        }
    }

    if let Some(ass_alpha) = alpha_level
        && ass_alpha != 0
        && attrs.alpha.is_none_or(|existing| existing == u8::MAX)
    {
        // ASS/SSA alpha is inverted (0 opaque, 255 transparent); bitwise NOT equals 255 - ass_alpha.
        attrs.alpha = Some(!ass_alpha);
    }

    let Some(key) = name.and_then(canonical_style_key) else {
        return;
    };
    if state.styles.len() < MAX_STYLES || state.styles.contains_key(&key) {
        // Later definitions for an existing style name supersede earlier ones.
        let _ = state.styles.insert(key, attrs);
    }
}

/// Extract the `Style` and `Text` columns from a `Dialogue:` payload and build its styled [`Line`].
fn parse_dialogue_line<'a>(state: &ParserState, payload: &'a str) -> Option<Event<'a>> {
    let fmt = state.events_format;
    let text_col = fmt.text?;
    if fmt.columns == 0 || text_col >= fmt.columns {
        return None;
    }

    let mut start = None;
    let mut end = None;
    let mut style_name: Option<&str> = None;
    let mut text: Option<&str> = None;
    for (idx, field) in payload.splitn(fmt.columns, ',').enumerate() {
        if fmt.start == Some(idx) {
            start = event_ms(field);
        } else if fmt.end == Some(idx) {
            end = event_ms(field);
        }
        if fmt.style == Some(idx) {
            style_name = Some(field);
        }
        if idx == text_col {
            text = Some(field);
        }
    }
    let dialogue_text = text?;
    let base_style = style_name
        .and_then(canonical_style_key)
        .and_then(|key| state.styles.get(&key))
        .cloned()
        .unwrap_or_default();

    let mut builder = LineBuilder::new(&state.styles, base_style, state.hard_soft_break);
    scan_dialogue_text(&mut builder, dialogue_text);
    Some(Event {
        field: dialogue_text,
        interval: start.zip(end).filter(|(start, end)| start < end),
        line: builder.finish(),
    })
}

/// ASS uses centiseconds. Matroska's synthetic header uses a colon before them.
fn event_ms(raw: &str) -> Option<u32> {
    let (clock, fraction) = raw.trim().rsplit_once(['.', ':'])?;
    let (hours, rest) = clock.split_once(':')?;
    let (minutes, seconds) = rest.split_once(':')?;
    let minutes = minutes.parse::<u32>().ok()?;
    let seconds = seconds.parse::<u32>().ok()?;
    if minutes >= 60
        || seconds >= 60
        || fraction.len() != 2
        || !fraction.bytes().all(|b| b.is_ascii_digit())
    {
        return None;
    }
    hours
        .parse::<u32>()
        .ok()?
        .checked_mul(60)?
        .checked_add(minutes)?
        .checked_mul(60)?
        .checked_add(seconds)?
        .checked_mul(1000)?
        .checked_add(parse_centiseconds_ms(fraction)?)
}

/// Scan dialogue text in a single linear pass, processing `{...}` override blocks and text escapes.
fn scan_dialogue_text(builder: &mut LineBuilder<'_>, mut rest: &str) {
    while !rest.is_empty() {
        let Some((before, after_open)) = rest.split_once('{') else {
            emit_text(builder, rest);
            break;
        };
        emit_text(builder, before);
        let Some((block, after_close)) = after_open.split_once('}') else {
            // No closing brace remains anywhere in `after_open`: emit literally in O(n).
            emit_text(builder, "{");
            emit_text(builder, after_open);
            break;
        };
        apply_override_block(builder, block);
        rest = after_close;
    }
}

/// Emit display text outside override blocks, expanding `\N`, `\n` and `\h` unless in drawing mode.
fn emit_text(builder: &mut LineBuilder<'_>, chunk: &str) {
    if builder.drawing_mode || chunk.is_empty() {
        return;
    }
    let mut rest = chunk;
    while !rest.is_empty() {
        let Some((plain, after_bs)) = rest.split_once('\\') else {
            builder.push_str(rest);
            break;
        };
        builder.push_str(plain);
        let mut chars = after_bs.chars();
        match chars.next() {
            Some('N') => {
                builder.push_char('\n');
                rest = chars.as_str();
            }
            Some('n') => {
                builder.push_char(if builder.hard_soft_break { '\n' } else { ' ' });
                rest = chars.as_str();
            }
            Some('h') => {
                builder.push_char('\u{00A0}');
                rest = chars.as_str();
            }
            Some(_) => {
                builder.push_char('\\');
                rest = after_bs;
            }
            None => {
                builder.push_char('\\');
                break;
            }
        }
    }
}

/// Parse and apply all top-level backslash tags inside a single `{...}` override block.
fn apply_override_block(builder: &mut LineBuilder<'_>, block: &str) {
    let Some((_, mut rest)) = block.split_once('\\') else {
        return;
    };
    while !rest.is_empty() {
        let (tag, next) = split_next_tag(rest);
        if builder.tags_seen < MAX_TAGS_PER_LINE {
            builder.tags_seen = builder.tags_seen.saturating_add(1);
            apply_tag(builder, tag);
        } else if tag.starts_with('p') {
            // Drawing coordinates must never become visible when the style budget runs out.
            apply_tag(builder, tag);
        } else if tag.starts_with('r') {
            builder.drawing_mode = false;
        }
        let Some(tail) = next else {
            break;
        };
        rest = tail;
    }
}

/// Split off the first tag up to the next backslash outside parentheses (so `\t(...)` stays intact).
fn split_next_tag(rest: &str) -> (&str, Option<&str>) {
    let mut depth: usize = 0;
    for (byte_idx, ch) in rest.char_indices() {
        match ch {
            '(' => depth = depth.saturating_add(1),
            ')' => depth = depth.saturating_sub(1),
            '\\' if depth == 0 => {
                if let Some((tag, after_bs)) = rest.split_at_checked(byte_idx) {
                    let next = after_bs.strip_prefix('\\').unwrap_or("");
                    return (tag, Some(next));
                }
            }
            _ => {}
        }
    }
    (rest, None)
}

/// Apply one supported ASS override tag; ignore unsupported or malformed tags safely.
fn apply_tag(builder: &mut LineBuilder<'_>, raw_tag: &str) {
    let tag = raw_tag.trim_end();
    if let Some(arg) = tag.strip_prefix("alpha") {
        apply_alpha_override(builder, arg);
    } else if let Some(arg) = tag.strip_prefix("1c") {
        apply_rgb_override(builder, arg);
    } else if let Some(arg) = tag.strip_prefix("1a") {
        apply_alpha_override(builder, arg);
    } else if let Some(arg) = tag.strip_prefix("fn") {
        let name = arg.trim();
        if name.is_empty() {
            builder.current.font.clone_from(&builder.active_style.font);
        } else if name.len() <= MAX_NAME_BYTES {
            builder.current.font = Some(name.to_owned());
        }
    } else if let Some(arg) = tag.strip_prefix("fs") {
        if arg.is_empty() {
            builder.current.size = builder.active_style.size;
        } else if let Some(size) = parse_font_size(arg) {
            builder.current.size = Some(size);
        }
    } else if let Some(arg) = tag.strip_prefix("kt") {
        apply_karaoke_offset(builder, arg);
    } else if let Some(arg) = tag
        .strip_prefix("kf")
        .or_else(|| tag.strip_prefix("ko"))
        .or_else(|| tag.strip_prefix('k'))
        .or_else(|| tag.strip_prefix('K'))
    {
        apply_karaoke_duration(builder, arg);
    } else if let Some(arg) = tag.strip_prefix('c') {
        apply_rgb_override(builder, arg);
    } else if let Some(arg) = tag.strip_prefix('b') {
        if arg.is_empty() {
            builder.current.bold = builder.active_style.bold;
        } else if let Some(bold) = parse_bold_value(arg) {
            builder.current.bold = Some(bold);
        }
    } else if let Some(arg) = tag.strip_prefix('i') {
        if arg.is_empty() {
            builder.current.italic = builder.active_style.italic;
        } else if let Some(italic) = parse_toggle_value(arg) {
            builder.current.italic = Some(italic);
        }
    } else if let Some(arg) = tag.strip_prefix('u') {
        if arg.is_empty() {
            builder.current.underline = builder.active_style.underline;
        } else if let Some(underline) = parse_toggle_value(arg) {
            builder.current.underline = Some(underline);
        }
    } else if let Some(arg) = tag.strip_prefix('s') {
        if arg.is_empty() {
            builder.current.strike = builder.active_style.strike;
        } else if let Some(strike) = parse_toggle_value(arg) {
            builder.current.strike = Some(strike);
        }
    } else if let Some(arg) = tag.strip_prefix('p') {
        if arg.is_empty() {
            builder.drawing_mode = false;
        } else if let Ok(level) = arg.parse::<i32>() {
            builder.drawing_mode = level > 0;
        }
    } else if let Some(arg) = tag.strip_prefix('r') {
        apply_reset(builder, arg);
    }
}

/// Apply `\c` or `\1c`, resetting RGB to the active style when `arg` is empty.
fn apply_rgb_override(builder: &mut LineBuilder<'_>, arg: &str) {
    if arg.is_empty() {
        builder.current.rgb = builder.active_style.rgb;
    } else if let Some((rgb, _)) = parse_ass_hex(arg) {
        builder.current.rgb = Some(rgb);
    }
}

/// Apply `\alpha` or `\1a`, resetting alpha to the active style when `arg` is empty.
fn apply_alpha_override(builder: &mut LineBuilder<'_>, arg: &str) {
    if arg.is_empty() {
        builder.current.alpha = builder.active_style.alpha;
    } else if let Some(alpha) = parse_inline_alpha(arg) {
        builder.current.alpha = Some(alpha);
    }
}

/// Apply `\r` or `\r<style>`, clearing inline overrides and drawing mode.
fn apply_reset(builder: &mut LineBuilder<'_>, arg: &str) {
    let name = arg.trim();
    if name.is_empty() {
        builder.active_style = builder.line_style.clone();
    } else if let Some(named) = canonical_style_key(name).and_then(|key| builder.styles.get(&key)) {
        builder.active_style = named.clone();
    } else {
        builder.active_style = builder.line_style.clone();
    }
    builder.current.reset_visual_from(&builder.active_style);
    builder.drawing_mode = false;
}

/// Advance the karaoke clock by `arg` centiseconds and activate `[start_ms, end_ms)`.
fn apply_karaoke_duration(builder: &mut LineBuilder<'_>, arg: &str) {
    let Some(duration_ms) = parse_centiseconds_ms(arg) else {
        return;
    };
    let start = builder.karaoke_clock_ms;
    let Some(end) = start.checked_add(duration_ms) else {
        return;
    };
    builder.karaoke_clock_ms = end;
    builder.current.karaoke_ms = Some((start, end));
}

/// Jump the karaoke clock to `arg` centiseconds from line start (`\kt`).
fn apply_karaoke_offset(builder: &mut LineBuilder<'_>, arg: &str) {
    let Some(offset_ms) = parse_centiseconds_ms(arg) else {
        return;
    };
    builder.karaoke_clock_ms = offset_ms;
    builder.current.karaoke_ms = None;
}

/// Parse an unsigned centisecond integer into milliseconds, rejecting negatives and overflow.
fn parse_centiseconds_ms(raw: &str) -> Option<u32> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    trimmed.parse::<u32>().ok()?.checked_mul(MS_PER_CENTISECOND)
}

/// Parse a positive integer or rounded decimal font size in ASS units.
fn parse_font_size(raw: &str) -> Option<u16> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let value = if let Some((whole, frac)) = trimmed.split_once('.') {
        if whole.is_empty()
            || !whole.bytes().all(|b| b.is_ascii_digit())
            || !frac.bytes().all(|b| b.is_ascii_digit())
        {
            return None;
        }
        let base = whole.parse::<u16>().ok()?;
        let round_up = usize::from(frac.as_bytes().first().is_some_and(|&b| b >= b'5'));
        let bump = u16::try_from(round_up).ok()?;
        base.checked_add(bump)?
    } else {
        if !trimmed.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        trimmed.parse::<u16>().ok()?
    };
    (value > 0).then_some(value)
}

/// Parse an ASS hex colour (`&HAABBGGRR&`, `&HBBGGRR&`, `HBBGGRR`) into `(rgb, ass_alpha)`.
fn parse_ass_hex(raw: &str) -> Option<(u32, u8)> {
    let trimmed = raw.trim();
    let after_amp = trimmed.strip_prefix('&').unwrap_or(trimmed);
    let after_h = after_amp
        .strip_prefix('H')
        .or_else(|| after_amp.strip_prefix('h'))?;
    let hex = after_h.strip_suffix('&').unwrap_or(after_h);
    if hex.is_empty()
        || hex.len() > MAX_COLOR_HEX_DIGITS
        || !hex.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return None;
    }
    let raw_val = u32::from_str_radix(hex, 16).ok()?;
    let r = raw_val & 0xFF;
    let g = (raw_val >> 8) & 0xFF;
    let b = (raw_val >> 16) & 0xFF;
    let ass_alpha = u8::try_from((raw_val >> 24) & 0xFF).ok()?;
    Some(((r << 16) | (g << 8) | b, ass_alpha))
}

/// Parse a style `PrimaryColour` field (ASS hex or SSA decimal) into `(rgb, straight_alpha)`.
fn parse_style_color(raw: &str) -> Option<(u32, u8)> {
    let trimmed = raw.trim();
    if let Some((rgb, ass_alpha)) = parse_ass_hex(trimmed) {
        // ASS alpha is inverted (0x00 opaque, 0xFF transparent); bitwise NOT equals 255 - ass_alpha.
        return Some((rgb, !ass_alpha));
    }
    let dec = trimmed.parse::<i64>().ok()?;
    let bits = if dec < 0 {
        i32::try_from(dec).ok()?.cast_unsigned()
    } else {
        u32::try_from(dec).ok()?
    };
    let r = bits & 0xFF;
    let g = (bits >> 8) & 0xFF;
    let b = (bits >> 16) & 0xFF;
    let ass_alpha = u8::try_from((bits >> 24) & 0xFF).ok()?;
    Some(((r << 16) | (g << 8) | b, !ass_alpha))
}

/// Parse an ASS inline alpha (`&HAA&`, `HAA`) into straight alpha (`0xFF` opaque, `0x00` transparent).
fn parse_inline_alpha(raw: &str) -> Option<u8> {
    let trimmed = raw.trim();
    let after_amp = trimmed.strip_prefix('&').unwrap_or(trimmed);
    let after_h = after_amp
        .strip_prefix('H')
        .or_else(|| after_amp.strip_prefix('h'))?;
    let hex = after_h.strip_suffix('&').unwrap_or(after_h);
    if hex.is_empty()
        || hex.len() > MAX_ALPHA_HEX_DIGITS
        || !hex.bytes().all(|b| b.is_ascii_hexdigit())
    {
        return None;
    }
    let ass_alpha = u8::from_str_radix(hex, 16).ok()?;
    Some(!ass_alpha)
}

/// Parse an ASS bold value (`0` off, `-1`/`1` on, or weight `>= 550`).
fn parse_bold_value(raw: &str) -> Option<bool> {
    let value = raw.trim().parse::<i32>().ok()?;
    Some(value == 1 || !(0..BOLD_WEIGHT_MIN).contains(&value))
}

/// Parse an ASS boolean flag (`0` off, non-zero on).
fn parse_toggle_value(raw: &str) -> Option<bool> {
    let value = raw.trim().parse::<i32>().ok()?;
    Some(value != 0)
}

#[cfg(test)]
mod tests {
    //! spec: docs/specs/player.spec.md#styled-dialogue
    //! INV-PLAYBACK-001

    use super::{
        Line, MAX_HEADER_BYTES, MAX_LINE_BYTES, MAX_LINES, MAX_NAME_BYTES, MAX_RUNS_PER_LINE,
        MAX_SAMPLE_BYTES, MAX_STYLES, MAX_TAGS_PER_LINE, Run, styled,
    };
    use std::fmt::Write as _;

    /// Decode a UTF-16 half-open range from `text` to confirm Android/Swift span alignment.
    fn slice_utf16(text: &str, start: usize, end: usize) -> String {
        let units: Vec<u16> = text.encode_utf16().collect();
        String::from_utf16(&units[start..end]).unwrap()
    }

    /// Build a default empty `Run` on `[start, end)` for concise test expectations.
    fn run(start: usize, end: usize) -> Run {
        Run {
            start,
            end,
            font: None,
            color: None,
            bold: None,
            italic: None,
            underline: None,
            strike: None,
            size: None,
            karaoke_ms: None,
        }
    }

    /// Drawing suppression remains active when no more typography changes are accepted.
    /// spec: docs/specs/player.spec.md#styled-dialogue
    #[test]
    fn drawing_suppression_outlives_the_typography_budget() {
        let tags = r"\an8".repeat(MAX_TAGS_PER_LINE);
        let sample = format!("Format: Text\nDialogue: Hi{{{tags}\\p1}}m 0 0 l 10 10{{\\p0}}there");
        let lines = styled("", &sample);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "Hithere");
    }

    /// Mixed inline emphasis, font, size and commas work with Matroska's eleven-column Format line.
    /// spec: docs/specs/player.spec.md#styled-dialogue
    #[test]
    fn mixed_inline_emphasis_font_and_size_with_matroska_format() {
        let sample = "\
Format: Start, End, ReadOrder, Layer, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 0:00:00:00,0:00:00:00,0,0,Default,,0,0,0,,Plain, {\\b1}bold{\\i1\\u1\\s1} all{\\b400\\i0\\u0\\s0} off {\\fnNoto Sans JP\\fs42.5\\b700}big{\\fn\\fs\\b} end";

        let lines = styled("", sample);
        assert_eq!(lines.len(), 1);
        let line = &lines[0];
        assert_eq!(line.text, "Plain, bold all off big end");
        assert_eq!(
            line.runs,
            vec![
                Run {
                    bold: Some(true),
                    ..run(7, 11)
                },
                Run {
                    bold: Some(true),
                    italic: Some(true),
                    underline: Some(true),
                    strike: Some(true),
                    ..run(11, 15)
                },
                Run {
                    bold: Some(false),
                    italic: Some(false),
                    underline: Some(false),
                    strike: Some(false),
                    ..run(15, 20)
                },
                Run {
                    font: Some("Noto Sans JP".to_owned()),
                    bold: Some(true),
                    italic: Some(false),
                    underline: Some(false),
                    strike: Some(false),
                    size: Some(43),
                    ..run(20, 23)
                },
                Run {
                    italic: Some(false),
                    underline: Some(false),
                    strike: Some(false),
                    ..run(23, 27)
                },
            ]
        );
        assert_eq!(slice_utf16(&line.text, 7, 11), "bold");
        assert_eq!(slice_utf16(&line.text, 20, 23), "big");
    }

    /// UTF-16 ranges stay accurate across CJK, Arabic and emoji surrogate pairs.
    /// spec: docs/specs/player.spec.md#styled-dialogue
    #[test]
    fn unicode_utf16_surrogate_pairs_and_multilingual_runs() {
        let sample =
            "Dialogue: 0,0:00:00.00,0:00:05.00,Default,,0,0,0,,🎵{\\b1}雪𝄞{\\i1}ماء😀{\\r}!";
        let lines = styled("", sample);
        assert_eq!(lines.len(), 1);
        let line = &lines[0];
        assert_eq!(line.text, "🎵雪𝄞ماء😀!");
        // 🎵 = 2 UTF-16 units; 雪 = 1; 𝄞 (U+1D11E) = 2; ماء = 3; 😀 = 2; ! = 1.
        assert_eq!(
            line.runs,
            vec![
                Run {
                    bold: Some(true),
                    ..run(2, 5)
                },
                Run {
                    bold: Some(true),
                    italic: Some(true),
                    ..run(5, 10)
                },
            ]
        );
        assert_eq!(slice_utf16(&line.text, 2, 5), "雪𝄞");
        assert_eq!(slice_utf16(&line.text, 5, 10), "ماء😀");
    }

    /// ASS BGR colours with inverted alpha and SSA decimal/AlphaLevel convert to straight ARGB.
    /// spec: docs/specs/player.spec.md#styled-dialogue
    #[test]
    fn colors_convert_ass_bgr_inverted_alpha_and_preserve_channels() {
        let header = "\
[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut
Style: Red,Arial,48,&H000000FF,&H000000FF,&H00000000,&H00000000,0,0,0,0
Style: HalfBlue,Arial,48,&H80FF0000,&H000000FF,&H00000000,&H00000000,0,0,0,0
[V4 Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, TertiaryColour, BackColour, Bold, Italic, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, AlphaLevel, Encoding
Style: LegacyYellow,Arial,36,65535,0,0,0,0,0,1,2,2,2,10,10,10,128,1
Style: SignedNeg,Arial,36,-2130706433,0,0,0,0,0,1,2,2,2,10,10,10,0,1";

        let sample = "\
Dialogue: 0,0:00:00.00,0:00:02.00,Red,,0,0,0,,A{\\1a&H80&}B{\\1c&H00FF00&\\2c&HFF0000&\\3a&HFF&}C{\\1a}D{\\c}E
Dialogue: 0,0:00:02.00,0:00:04.00,HalfBlue,,0,0,0,,X{\\c&H0000FF&}Y
Dialogue: 0,0:00:04.00,0:00:06.00,LegacyYellow,,0,0,0,,Z
Dialogue: 0,0:00:06.00,0:00:08.00,SignedNeg,,0,0,0,,W
Dialogue: 0,0:00:08.00,0:00:10.00,Unknown,,0,0,0,,{\\alpha&H80&}F{\\c&HFF0000&}G{\\alpha}H";

        let lines = styled(header, sample);
        assert_eq!(lines.len(), 5);

        let colors: Vec<Option<u32>> = lines[0].runs.iter().map(|r| r.color).collect();
        assert_eq!(
            colors,
            vec![
                Some(0xFFFF_0000), // A: opaque red
                Some(0x7FFF_0000), // B: 50% red
                Some(0x7F00_FF00), // C: 50% green (preserved alpha; \2c and \3a ignored)
                Some(0xFF00_FF00), // D: opaque green (\1a reset to style alpha)
                Some(0xFFFF_0000), // E: opaque red (\c reset to style rgb)
            ]
        );

        let half_blue_colors: Vec<Option<u32>> = lines[1].runs.iter().map(|r| r.color).collect();
        assert_eq!(half_blue_colors, vec![Some(0x7F00_00FF), Some(0x7FFF_0000)]);

        assert_eq!(lines[2].runs[0].color, Some(0x7FFF_FF00));
        assert_eq!(lines[3].runs[0].color, Some(0x7FFF_FFFF));

        let alpha_only: Vec<Option<u32>> = lines[4].runs.iter().map(|r| r.color).collect();
        assert_eq!(
            alpha_only,
            vec![
                Some(0x7FFF_FFFF), // F: alpha-only defaults RGB to white
                Some(0x7F00_00FF), // G: blue with preserved alpha
                Some(0xFF00_00FF), // H: blue with reset alpha (opaque)
            ]
        );
    }

    /// Named styles resolve case-insensitively with optional `*`, and `\r` resets or switches style.
    /// spec: docs/specs/player.spec.md#styled-dialogue
    #[test]
    fn reset_restores_line_style_and_switches_named_styles() {
        let header = "\
[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, Bold, Italic, Underline, StrikeOut
Style: *Default,Inter,40,&H00FFFFFF,0,0,0,0
Style: Emphasis,Georgia,52,&H0000FFFF,-1,-1,0,0
Style: emphasis,Georgia,54,&H0000FFFF,-1,0,1,0
[Events]
Dialogue: 0,0:00:00.00,0:00:01.00,Default,,0,0,0,,Header dialogue must never emit";

        let sample = "\
Comment: 0,0:00:00.00,0:00:01.00,Default,,0,0,0,,Ignored comment
Dialogue: 0,0:00:01.00,0:00:05.00,default,,0,0,0,,A{\\b1\\fnMono}B{\\r}C{\\rEmphasis}D{\\b0}E{\\b}F{\\rMissing}G";

        let lines = styled(header, sample);
        assert_eq!(lines.len(), 1);
        let line = &lines[0];
        assert_eq!(line.text, "ABCDEFG");
        assert_eq!(line.runs.len(), 7);

        // A: Default
        assert_eq!(line.runs[0].font.as_deref(), Some("Inter"));
        assert_eq!(line.runs[0].size, Some(40));
        assert_eq!(line.runs[0].bold, Some(false));
        // B: inline override
        assert_eq!(line.runs[1].font.as_deref(), Some("Mono"));
        assert_eq!(line.runs[1].bold, Some(true));
        // C: \r restores Default
        assert_eq!(line.runs[2].font.as_deref(), Some("Inter"));
        assert_eq!(line.runs[2].bold, Some(false));
        // D: \rEmphasis switches to later `emphasis` definition (size 54, bold, underline)
        assert_eq!(line.runs[3].font.as_deref(), Some("Georgia"));
        assert_eq!(line.runs[3].size, Some(54));
        assert_eq!(line.runs[3].bold, Some(true));
        assert_eq!(line.runs[3].underline, Some(true));
        // E: \b0 overrides Emphasis bold
        assert_eq!(line.runs[4].bold, Some(false));
        // F: empty \b resets to active style (Emphasis -> bold true)
        assert_eq!(line.runs[5].bold, Some(true));
        // G: \rMissing falls back to line's original style (Default)
        assert_eq!(line.runs[6].font.as_deref(), Some("Inter"));
        assert_eq!(line.runs[6].size, Some(40));
        assert_eq!(line.runs[6].bold, Some(false));
    }

    /// Full ASS file in `sample` with empty `header` and header-styles + sample-format handoff both work.
    /// spec: docs/specs/player.spec.md#styled-dialogue
    #[test]
    fn full_file_in_sample_and_header_to_sample_section_reset() {
        let full_file = "\u{feff}[Script Info]\r\nScriptType: v4.00+\r\n\r\n[V4+ Styles]\r\nFormat: Name, Fontname, Fontsize, PrimaryColour, Bold\r\nStyle: Title,Roboto,60,&H00FF0000,-1\r\n\r\n[Events]\r\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\r\nDialogue: 0,0:00:00.00,0:00:03.00,Title,,0,0,0,,Opening\r\n";
        let from_full = styled("", full_file);
        assert_eq!(from_full.len(), 1);
        assert_eq!(from_full[0].text, "Opening");
        assert_eq!(from_full[0].runs[0].font.as_deref(), Some("Roboto"));
        assert_eq!(from_full[0].runs[0].color, Some(0xFF00_00FF));
        assert_eq!(from_full[0].runs[0].bold, Some(true));

        // Header ends in [V4+ Styles]; sample starts directly with an Events Format: line.
        let header = "[V4+ Styles]\nFormat: Name, Fontname\nStyle: Main,Helvetica";
        let sample = "Format: Start, End, Style, Text\nDialogue: 0,1,Main,Hello";
        let from_split = styled(header, sample);
        assert_eq!(from_split.len(), 1);
        assert_eq!(from_split[0].text, "Hello");
        assert_eq!(from_split[0].runs[0].font.as_deref(), Some("Helvetica"));
    }

    /// Unsupported tags, comments, animated `\t(...)` transforms and `\p` vector drawings never leak.
    /// spec: docs/specs/player.spec.md#styled-dialogue
    /// INV-PLAYBACK-001
    #[test]
    fn inv_playback_001_strips_unsupported_tags_transforms_and_drawings() {
        let sample = "\
Dialogue: 0,0:00:00.00,0:00:05.00,Default,,0,0,0,,{\\an8\\pos(100,200)\\move(0,0,10,10)\\fad(50,50)\\bord3\\be1\\blur2\\shad4\\fscx120\\fscy80\\fsp2\\frz45\\clip(0,0,10,10)\\iclip(0,0,10,10)\\pbo-5\\t(0,500,\\c&H0000FF&\\b1)}Safe{comment only}{\\an2} text
Dialogue: 0,0:00:05.00,0:00:06.00,Default,,0,0,0,,{\\p1}m 0 0 l 100 0 100 100 0 100{\\p0}
Dialogue: 0,0:00:06.00,0:00:08.00,Default,,0,0,0,,{\\b1}Keep {\\p2}m 0 0 l 50 50{\\p0}me {\\p1}drop{\\r}back";

        let lines = styled("", sample);
        assert_eq!(
            lines,
            vec![
                Line {
                    base_size: None,
                    text: "Safe text".to_owned(),
                    runs: Vec::new(),
                },
                Line {
                    base_size: None,
                    text: "Keep me back".to_owned(),
                    runs: vec![Run {
                        bold: Some(true),
                        ..run(0, 8)
                    }],
                },
            ]
        );
    }

    /// Line breaks expand `\N`, `\h`, unknown escapes and respect `WrapStyle: 2` for `\n`.
    /// spec: docs/specs/player.spec.md#styled-dialogue
    #[test]
    fn line_breaks_hard_soft_wrapstyle_and_hard_space() {
        let dialogue = "Dialogue: 0,0:00:00.00,0:00:05.00,Default,,0,0,0,,One\\NTwo\\nThree\\hFour\\\\NFive\\x\\";

        let default_wrap = styled("[Script Info]\nWrapStyle: 0", dialogue);
        assert_eq!(default_wrap.len(), 1);
        assert_eq!(
            default_wrap[0].text,
            "One\nTwo Three\u{00A0}Four\\\nFive\\x\\"
        );

        let hard_wrap = styled("[Script Info]\nWrapStyle: 2", dialogue);
        assert_eq!(hard_wrap.len(), 1);
        assert_eq!(
            hard_wrap[0].text,
            "One\nTwo\nThree\u{00A0}Four\\\nFive\\x\\"
        );
    }

    /// Karaoke tags decode centisecond intervals relative to line start across delays and variants.
    /// spec: docs/specs/player.spec.md#styled-dialogue
    #[test]
    fn karaoke_intervals_relative_to_line_with_delays_and_variants() {
        let sample = "\
Dialogue: 0,0:00:00.00,0:00:05.00,Default,,0,0,0,,{\\k20}{\\k50}He{\\b1}l{\\kf30}lo {\\K40}wo{\\ko60}rld{\\k0}!{\\kt300}{\\k25}end{\\k-5}{\\k999999999}ok";

        let lines = styled("", sample);
        assert_eq!(lines.len(), 1);
        let line = &lines[0];
        assert_eq!(line.text, "Hello world!endok");
        assert_eq!(
            line.runs,
            vec![
                Run {
                    karaoke_ms: Some((200, 700)),
                    ..run(0, 2)
                },
                Run {
                    bold: Some(true),
                    karaoke_ms: Some((200, 700)),
                    ..run(2, 3)
                },
                Run {
                    bold: Some(true),
                    karaoke_ms: Some((700, 1_000)),
                    ..run(3, 6)
                },
                Run {
                    bold: Some(true),
                    karaoke_ms: Some((1_000, 1_400)),
                    ..run(6, 8)
                },
                Run {
                    bold: Some(true),
                    karaoke_ms: Some((1_400, 2_000)),
                    ..run(8, 11)
                },
                Run {
                    bold: Some(true),
                    karaoke_ms: Some((2_000, 2_000)),
                    ..run(11, 12)
                },
                Run {
                    bold: Some(true),
                    karaoke_ms: Some((3_000, 3_250)),
                    ..run(12, 17)
                },
            ]
        );
    }

    /// Malformed syntax, invalid tag arguments and missing format columns fail closed safely.
    /// spec: docs/specs/player.spec.md#styled-dialogue
    #[test]
    fn malformed_inputs_fail_closed_without_panicking() {
        assert_eq!(styled("", ""), Vec::<Line>::new());

        // Format without a Text column skips subsequent dialogues cleanly.
        let bad_format = "Format: Start, End, Style\nDialogue: 0,1,Default,ignored";
        assert_eq!(styled("", bad_format), Vec::<Line>::new());

        let sample = "\
Dialogue: too,few,cols
Dialogue: 0,0:00:00.00,0:00:02.00,Default,,0,0,0,,{\\fs0\\fs-5\\fs99999\\fs65535.5\\fs1.2.3\\c&HZZZZ&\\1a&H100&\\bfoo\\ibar\\ubaz\\squx\\t(0,100,\\b1}A}B{unclosed \\b1";
        let lines = styled("", sample);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].text, "A}B{unclosed \\b1");
        assert_eq!(lines[0].runs, Vec::<Run>::new());
    }

    /// Hostile sizes, counts, deep repetitions and oversized names stay within bounded budgets.
    /// spec: docs/specs/player.spec.md#styled-dialogue
    #[test]
    fn hostile_limits_bound_memory_and_runtime() {
        let over_header = "a".repeat(MAX_HEADER_BYTES + 1);
        let simple = "Dialogue: 0,0:00:00.00,0:00:01.00,Default,,0,0,0,,ok";
        assert_eq!(styled(&over_header, simple), Vec::<Line>::new());

        let over_sample = "a".repeat(MAX_SAMPLE_BYTES + 1);
        assert_eq!(styled("", &over_sample), Vec::<Line>::new());

        // Exact 1 MiB sample boundary is accepted.
        let prefix = "Format: Text\nDialogue: ";
        let mut exact_sample = String::with_capacity(MAX_SAMPLE_BYTES);
        exact_sample.push_str(prefix);
        exact_sample.push_str(&"x".repeat(MAX_SAMPLE_BYTES - prefix.len()));
        assert_eq!(exact_sample.len(), MAX_SAMPLE_BYTES);
        let exact_lines = styled("", &exact_sample);
        assert_eq!(exact_lines.len(), 1);
        assert_eq!(exact_lines[0].text.len(), MAX_LINE_BYTES);

        // Style cap: first MAX_STYLES stored; extra distinct styles dropped.
        let mut style_header = String::from("[V4+ Styles]\nFormat: Name, Fontname\n");
        for idx in 0..=(MAX_STYLES + 5) {
            writeln!(style_header, "Style: S{idx},Font{idx}").unwrap();
        }
        let overflow_style = format!(
            "Dialogue: 0,0:00:00.00,0:00:01.00,S0,,0,0,0,,A\nDialogue: 0,0:00:00.00,0:00:01.00,S{MAX_STYLES},,0,0,0,,B"
        );
        let style_lines = styled(&style_header, &overflow_style);
        assert_eq!(style_lines.len(), 2);
        assert_eq!(style_lines[0].runs[0].font.as_deref(), Some("Font0"));
        assert_eq!(style_lines[1].runs, Vec::<Run>::new());

        // Line count cap.
        let mut many_lines = String::from("Format: Text\n");
        for _ in 0..(MAX_LINES + 10) {
            many_lines.push_str("Dialogue: x\n");
        }
        assert_eq!(styled("", &many_lines).len(), MAX_LINES);

        // Single-line byte cap respects UTF-8 boundaries.
        let long_cjk = format!("Format: Text\nDialogue: {}", "雪".repeat(MAX_LINE_BYTES));
        let capped_text = styled("", &long_cjk);
        assert_eq!(capped_text.len(), 1);
        assert!(capped_text[0].text.len() <= MAX_LINE_BYTES);
        assert_eq!(capped_text[0].text.len(), (MAX_LINE_BYTES / 3) * 3);

        // Runs-per-line cap and oversized font name rejection.
        let mut many_runs = String::from("Format: Text\nDialogue: ");
        for idx in 0..(MAX_RUNS_PER_LINE + 40) {
            many_runs.push_str(if idx % 2 == 0 { "{\\b1}a" } else { "{\\b0}b" });
        }
        let run_lines = styled("", &many_runs);
        assert_eq!(run_lines.len(), 1);
        assert_eq!(run_lines[0].runs.len(), MAX_RUNS_PER_LINE);

        let ok_font_name = "F".repeat(MAX_NAME_BYTES);
        let ok_font = format!("Format: Text\nDialogue: {{\\fn{ok_font_name}}}hello");
        let ok_font_lines = styled("", &ok_font);
        assert_eq!(
            ok_font_lines[0].runs[0].font.as_deref(),
            Some(ok_font_name.as_str())
        );

        let long_font = format!(
            "Format: Text\nDialogue: {{\\fn{}}}hello",
            "F".repeat(MAX_NAME_BYTES + 1)
        );
        let font_lines = styled("", &long_font);
        assert_eq!(font_lines.len(), 1);
        assert_eq!(font_lines[0].runs, Vec::<Run>::new());

        // Tags beyond MAX_TAGS_PER_LINE stop mutating style while keeping text intact.
        let mut many_tags = String::from("Format: Text\nDialogue: {");
        for _ in 0..MAX_TAGS_PER_LINE {
            many_tags.push_str("\\an8");
        }
        many_tags.push_str("\\b1}plain");
        let tag_lines = styled("", &many_tags);
        assert_eq!(tag_lines.len(), 1);
        assert_eq!(tag_lines[0].text, "plain");
        assert_eq!(tag_lines[0].runs, Vec::<Run>::new());

        // Many unclosed braces run in linear time without quadratic scanning.
        let braces = format!("Format: Text\nDialogue: {}", "{".repeat(50_000));
        let brace_lines = styled("", &braces);
        assert_eq!(brace_lines.len(), 1);
        assert_eq!(brace_lines[0].text.len(), MAX_LINE_BYTES);
    }
    /// Native matching must never lose speech adjacent to vector art or truncate long text.
    /// spec: docs/specs/player.spec.md#styled-dialogue
    #[test]
    fn maps_mixed_drawings_without_truncating_native_cues() {
        let mixed = r"{\p1}m 0 0 l 1 1{\p0}Hello";
        let drawing = r"{\p1}m 0 1";
        let sample = format!(
            "Format: Text\nDialogue: {mixed}\nDialogue: {drawing}\nDialogue: {}",
            "x".repeat(17 * 1024)
        );
        let lines = super::mapped("", &sample);
        assert_eq!(lines.len(), 2);
        assert_eq!(lines[0].field, mixed);
        assert_eq!(lines[0].line.as_ref().unwrap().text, "Hello");
        assert_eq!(lines[1].field, drawing);
        assert!(lines[1].line.is_none());
    }

    /// Event clocks survive native overlap slicing in either column order.
    /// spec: docs/specs/player.spec.md#styled-dialogue
    #[test]
    fn maps_sample_relative_clocks() {
        let rows = super::mapped(
            "",
            "Format: End, Start, Text\nDialogue: 0:00:04.00,0:00:00:00,a\nDialogue: 0:00:02.01,0:00:01.05,b\nDialogue: 0:00:02.01,0:60:00.01,c",
        );
        assert_eq!(rows[0].interval, Some((0, 4000)));
        assert_eq!(rows[1].interval, Some((1050, 2010)));
        assert_eq!(rows[2].interval, None);
        assert_eq!(super::event_ms("99999999:00:00.00"), None);
    }
}
