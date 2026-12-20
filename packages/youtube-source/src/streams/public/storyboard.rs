//! Parse and fetch bounded `YouTube` seek preview sprite sheets for one recording.
//!
//! Storyboard discovery runs on the same matched public player response already
//! fetched for playback and never performs extra player requests. Signed template
//! parts stay private and are never exposed through `Debug`, logs or errors.
//! spec: docs/specs/tv-streams.spec.md#recording-seek-previews

use std::{collections::BTreeSet, fmt};

use serde_json::Value;

use super::{AGENT, ResolveError, TIMEOUT, allowed};
use crate::{Request, Response, SourceError, VideoId, perform};

/// Approved HTTPS storyboard origin and video-scoped path prefix.
const STORYBOARD_PREFIX: &str = "https://i.ytimg.com/sb/";
/// Exact approved host verified after URL parsing.
const STORYBOARD_HOST: &str = "i.ytimg.com";
/// Upper bound on a raw storyboard specification string.
const MAX_SPEC_BYTES: usize = 16 * 1024;
/// Upper bound on any constructed sprite-sheet HTTPS address.
const MAX_ADDRESS: usize = 16 * 1024;
/// Upper bound on resolution tiers in one storyboard specification.
const MAX_LEVELS: usize = 16;
/// Maximum digits in the storyboard version token (`storyboard3_L$L`).
const MAX_VERSION_DIGITS: usize = 3;
/// Maximum width or height of one preview thumbnail in pixels.
const MAX_THUMB_DIMENSION: u32 = 1920;
/// Maximum columns or rows in one sprite-sheet grid.
const MAX_GRID_SIDE: u32 = 64;
/// Maximum preview cells in one sprite sheet.
const MAX_CELLS_PER_SHEET: u32 = 1024;
/// Maximum width or height of one full sprite sheet in pixels.
const MAX_SHEET_DIMENSION: u32 = 8192;
/// Maximum preview frames across one recording.
const MAX_FRAMES: u32 = 100_000;
/// Maximum addressable sprite sheets for one recording.
const MAX_SHEETS: u32 = 10_000;
/// Maximum milliseconds represented by a single preview frame.
const MAX_INTERVAL_MS: u64 = 3_600_000;
/// Maximum bytes in a sheet filename stem template.
const MAX_NAME_LEN: usize = 32;
/// Maximum bytes in a per-level signature token.
const MAX_SIGNATURE_LEN: usize = 256;
/// Maximum downloaded JPEG sprite sheet size in bytes.
const MAX_SHEET_BYTES: usize = 2 * 1024 * 1024;
/// Milliseconds per second for `lengthSeconds` fallback arithmetic.
const MS_PER_SECOND: u64 = 1_000;
/// Exact number of `#`-delimited fields in a recording storyboard tier.
const LEVEL_FIELD_COUNT: usize = 8;
/// Minimum bytes required for a JPEG SOI header plus at least one marker code.
const MIN_JPEG_BYTES: usize = 4;
/// Required leading bytes of a JPEG image (SOI followed by marker introducer).
const JPEG_MAGIC: &[u8] = &[0xff, 0xd8, 0xff];

/// How a zero-based sheet number maps into the validated filename stem.
enum SheetName {
    /// Fixed single-sheet stem (`default`), valid only when `sheet_count == 1`.
    Fixed(String),
    /// Indexed sheet stem split around `$M` (for example `M` + `""` for `M$M`).
    Indexed {
        /// Literal stem prefix before the decimal sheet number.
        prefix: String,
        /// Literal stem suffix after the decimal sheet number.
        suffix: String,
    },
}

/// Validated storyboard base URL split into approved path parts and optional query.
struct BaseUrl<'a> {
    /// Digits between `storyboard` and `_L$L` (for example `"3"`).
    version: &'a str,
    /// Optional validated query string without its leading `?`.
    query: Option<&'a str>,
}

/// Ranking key preferring explicit intervals, larger thumbnails and denser grids.
type LevelRank = (bool, u32, u32, u32);

/// Validated preview sprite-sheet locator and grid geometry for one recording.
///
/// Signed URL parts are private and redacted from [`fmt::Debug`].
/// spec: docs/specs/tv-streams.spec.md#recording-seek-previews
pub struct Storyboard {
    /// Validated `https://i.ytimg.com/sb/<video_id>/storyboard<n>_L<L>/` prefix.
    path_prefix: String,
    /// Validated filename stem template isolated from host, directory and query.
    sheet_name: SheetName,
    /// Validated query string starting with `?` and ending with `sigh=<signature>`.
    query: String,
    /// Duration per thumbnail frame in milliseconds (always at least 1).
    interval_ms: u64,
    /// Total valid thumbnail frames across all sheets (always at least 1).
    frame_count: u32,
    /// Validated sprite-sheet grid columns (always at least 1).
    columns: u32,
    /// Validated sprite-sheet grid rows (always at least 1).
    rows: u32,
    /// Total addressable sprite sheets (always at least 1).
    sheet_count: u32,
}

impl fmt::Debug for Storyboard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Storyboard").finish_non_exhaustive()
    }
}

impl Storyboard {
    /// Map a playback position in milliseconds to `(sheet, cell, columns, rows)`.
    ///
    /// Both `sheet` and `cell` are zero-based, with `cell` laid out row-major within
    /// a `columns` by `rows` sprite sheet. Returns `None` when `position_ms` falls
    /// past the storyboard's frame coverage or overflows index arithmetic.
    /// spec: docs/specs/tv-streams.spec.md#recording-seek-previews
    #[must_use]
    pub fn frame(&self, position_ms: u64) -> Option<(u32, u32, u32, u32)> {
        let index = position_ms.checked_div(self.interval_ms)?;
        let index = u32::try_from(index).ok()?;
        if index >= self.frame_count {
            return None;
        }
        let cells_per_sheet = self.columns.checked_mul(self.rows)?;
        let sheet = index.checked_div(cells_per_sheet)?;
        let cell = index.checked_rem(cells_per_sheet)?;
        (sheet < self.sheet_count).then_some((sheet, cell, self.columns, self.rows))
    }

    /// Fetch one bounded JPEG sprite sheet through the anonymous verified HTTPS transport.
    ///
    /// Performs one blocking GET request with no credentials, cookies or redirects,
    /// a five-second timeout and a 2 MiB size limit.
    ///
    /// # Errors
    /// Returns [`ResolveError::Invalid`] before I/O for an out-of-range sheet number,
    /// or when the response exceeds the byte cap or is not a valid `image/jpeg` payload.
    /// Returns [`ResolveError::Unavailable`] on transport, redirect or non-200 HTTP failures.
    /// spec: docs/specs/tv-streams.spec.md#recording-seek-previews
    pub fn sheet(&self, number: u32) -> Result<Vec<u8>, ResolveError> {
        let endpoint = self.sheet_url(number).ok_or(ResolveError::Invalid)?;
        let response = perform(&Request {
            endpoint: &endpoint,
            body: None,
            bearer: None,
            page: None,
            user_agent: Some(AGENT),
            timeout: TIMEOUT,
            limit: MAX_SHEET_BYTES,
        })
        .map_err(map_transport_error)?;
        validate_jpeg(response)
    }

    /// Build the exact approved HTTPS address for one in-range sheet number.
    fn sheet_url(&self, number: u32) -> Option<String> {
        if number >= self.sheet_count {
            return None;
        }
        let url = match &self.sheet_name {
            SheetName::Fixed(name) => {
                if number != 0 {
                    return None;
                }
                format!("{}{name}.jpg{}", self.path_prefix, self.query)
            }
            SheetName::Indexed { prefix, suffix } => {
                format!(
                    "{}{prefix}{number}{suffix}.jpg{}",
                    self.path_prefix, self.query
                )
            }
        };
        (url.len() <= MAX_ADDRESS).then_some(url)
    }
}

/// Discover the best validated recording storyboard from one matched public player response.
///
/// Returns `None` for live broadcasts, missing specifications or any malformed data so
/// previews never block playback.
/// spec: docs/specs/tv-streams.spec.md#recording-seek-previews
pub(super) fn discover(player: &Value, video: &str) -> Option<Storyboard> {
    if video.len() != 11 || VideoId::try_from(video).is_err() {
        return None;
    }
    let details = &player["videoDetails"];
    if player
        .pointer("/playabilityStatus/status")
        .and_then(Value::as_str)
        != Some("OK")
        || details["videoId"] != video
        || details["isLive"] == true
        || details["isUpcoming"] == true
        || !allowed(player)
        || !allowed(&player["streamingData"])
    {
        return None;
    }
    let spec = player
        .pointer("/storyboards/playerStoryboardSpecRenderer/spec")
        .and_then(Value::as_str)?;
    let length_ms = parse_length_ms(&details["lengthSeconds"]);
    parse_spec(spec, video, length_ms)
}

/// Parse a recording storyboard specification and return the highest-ranked valid level.
fn parse_spec(spec: &str, video: &str, length_ms: Option<u64>) -> Option<Storyboard> {
    if spec.is_empty() || spec.len() > MAX_SPEC_BYTES {
        return None;
    }
    let mut sections = spec.split('|');
    let base = parse_base_url(sections.next()?, video)?;
    let mut best: Option<(LevelRank, Storyboard)> = None;
    let mut level_count: usize = 0;
    for (level_index, raw_level) in sections.enumerate() {
        level_count = level_count.checked_add(1)?;
        if level_count > MAX_LEVELS {
            return None;
        }
        if let Some((rank, candidate)) =
            parse_level(&base, video, level_index, raw_level, length_ms)
            && best.as_ref().is_none_or(|(prior, _)| rank > *prior)
        {
            best = Some((rank, candidate));
        }
    }
    best.map(|(_, storyboard)| storyboard)
}

/// Validate the exact `i.ytimg.com` video-bound storyboard base URL before any parsing.
fn parse_base_url<'a>(raw: &'a str, video: &str) -> Option<BaseUrl<'a>> {
    if raw.len() > MAX_ADDRESS
        || !raw
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && !matches!(byte, b'\\' | b'#' | b';'))
    {
        return None;
    }
    let rest = raw.strip_prefix(STORYBOARD_PREFIX)?;
    let (path, query) = match rest.split_once('?') {
        Some((path, query)) => (path, Some(query)),
        None => (rest, None),
    };
    let mut segments = path.split('/');
    let seg_video = segments.next()?;
    let seg_level = segments.next()?;
    let seg_file = segments.next()?;
    if segments.next().is_some() || seg_video != video || seg_file != "$N.jpg" {
        return None;
    }
    let version = seg_level.strip_prefix("storyboard")?.strip_suffix("_L$L")?;
    if version.is_empty()
        || version.len() > MAX_VERSION_DIGITS
        || !version.bytes().all(|byte| byte.is_ascii_digit())
    {
        return None;
    }
    if let Some(query_str) = query
        && !valid_base_query(query_str)
    {
        return None;
    }
    Some(BaseUrl { version, query })
}

/// Accept unique lowercase base query keys excluding `sigh` with safe, well-formed values.
fn valid_base_query(query: &str) -> bool {
    if query.is_empty() {
        return false;
    }
    let mut keys = BTreeSet::new();
    for field in query.split('&') {
        let Some((key, value)) = field.split_once('=') else {
            return false;
        };
        if key.is_empty()
            || key == "sigh"
            || !key
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'_')
            || !keys.insert(key)
            || !valid_query_value(value)
        {
            return false;
        }
    }
    true
}

/// Validate a non-empty query parameter value, including any percent-encoded octets.
fn valid_query_value(value: &str) -> bool {
    if value.is_empty() {
        return false;
    }
    let mut bytes = value.bytes();
    while let Some(byte) = bytes.next() {
        if byte == b'%' {
            let (Some(high), Some(low)) = (bytes.next(), bytes.next()) else {
                return false;
            };
            let Some(decoded) = decode_hex_pair(high, low) else {
                return false;
            };
            if decoded.is_ascii_control() || matches!(decoded, b'#' | b'\\') {
                return false;
            }
        } else if !(byte.is_ascii_alphanumeric()
            || matches!(
                byte,
                b'-' | b'_' | b'.' | b'~' | b'=' | b'+' | b'/' | b'$' | b':'
            ))
        {
            return false;
        }
    }
    true
}

/// Decode two ASCII hexadecimal digits into one octet.
fn decode_hex_pair(high: u8, low: u8) -> Option<u8> {
    let pair = [high, low];
    let text = core::str::from_utf8(&pair).ok()?;
    if !text.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return None;
    }
    u8::from_str_radix(text, 16).ok()
}

/// Parse and validate one `#`-delimited storyboard level while preserving its `$L` index.
fn parse_level(
    base: &BaseUrl<'_>,
    video: &str,
    level_index: usize,
    raw: &str,
    length_ms: Option<u64>,
) -> Option<(LevelRank, Storyboard)> {
    let mut fields = raw.split('#');
    let mut parts = [""; LEVEL_FIELD_COUNT];
    for slot in &mut parts {
        *slot = fields.next()?;
    }
    if fields.next().is_some() {
        return None;
    }
    let [
        raw_width,
        raw_height,
        raw_count,
        raw_cols,
        raw_rows,
        raw_interval,
        raw_name,
        raw_sig,
    ] = parts;

    let width = parse_decimal_u32(raw_width)?;
    let height = parse_decimal_u32(raw_height)?;
    let frame_count = parse_decimal_u32(raw_count)?;
    let columns = parse_decimal_u32(raw_cols)?;
    let rows = parse_decimal_u32(raw_rows)?;
    let raw_interval_ms = parse_decimal_u64(raw_interval)?;

    if !(1..=MAX_THUMB_DIMENSION).contains(&width)
        || !(1..=MAX_THUMB_DIMENSION).contains(&height)
        || !(1..=MAX_FRAMES).contains(&frame_count)
        || !(1..=MAX_GRID_SIDE).contains(&columns)
        || !(1..=MAX_GRID_SIDE).contains(&rows)
    {
        return None;
    }

    let cells_per_sheet = columns.checked_mul(rows)?;
    if !(1..=MAX_CELLS_PER_SHEET).contains(&cells_per_sheet) {
        return None;
    }
    let sheet_width = width.checked_mul(columns)?;
    let sheet_height = height.checked_mul(rows)?;
    if sheet_width > MAX_SHEET_DIMENSION || sheet_height > MAX_SHEET_DIMENSION {
        return None;
    }
    let sheet_count = frame_count
        .checked_sub(1)?
        .checked_div(cells_per_sheet)?
        .checked_add(1)?;
    if !(1..=MAX_SHEETS).contains(&sheet_count) {
        return None;
    }

    let (explicit_interval, interval_ms) = if raw_interval_ms > 0 {
        (true, raw_interval_ms)
    } else {
        let total_ms = length_ms?;
        let derived = total_ms
            .checked_sub(1)?
            .checked_div(u64::from(frame_count))?
            .checked_add(1)?;
        (false, derived)
    };
    if !(1..=MAX_INTERVAL_MS).contains(&interval_ms) {
        return None;
    }
    let _ = interval_ms.checked_mul(u64::from(frame_count))?; // Guard total span arithmetic.

    let sheet_name = parse_sheet_name(raw_name, sheet_count)?;
    let signature = parse_signature(raw_sig)?;

    let path_prefix = format!(
        "{STORYBOARD_PREFIX}{video}/storyboard{}_L{level_index}/",
        base.version
    );
    let query = match base.query {
        Some(existing) => format!("?{existing}&sigh={signature}"),
        None => format!("?sigh={signature}"),
    };

    let storyboard = Storyboard {
        path_prefix,
        sheet_name,
        query,
        interval_ms,
        frame_count,
        columns,
        rows,
        sheet_count,
    };

    let first_url = storyboard.sheet_url(0)?;
    let last_sheet = sheet_count.checked_sub(1)?;
    let last_url = storyboard.sheet_url(last_sheet)?;
    if !approved_sheet_url(&first_url, video) || !approved_sheet_url(&last_url, video) {
        return None;
    }

    Some((
        (explicit_interval, width, height, cells_per_sheet),
        storyboard,
    ))
}

/// Parse an unsigned decimal `u32` rejecting signs, whitespace and empty strings.
fn parse_decimal_u32(raw: &str) -> Option<u32> {
    if raw.is_empty() || !raw.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    raw.parse().ok()
}

/// Parse an unsigned decimal `u64` rejecting signs, whitespace and empty strings.
fn parse_decimal_u64(raw: &str) -> Option<u64> {
    if raw.is_empty() || !raw.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    raw.parse().ok()
}

/// Parse optional `videoDetails.lengthSeconds` into positive milliseconds.
fn parse_length_ms(value: &Value) -> Option<u64> {
    let seconds = value
        .as_str()
        .and_then(parse_decimal_u64)
        .or_else(|| value.as_u64())?;
    (seconds > 0)
        .then(|| seconds.checked_mul(MS_PER_SECOND))
        .flatten()
}

/// Validate the `$N` filename stem so interpolation stays within one safe segment.
fn parse_sheet_name(raw: &str, sheet_count: u32) -> Option<SheetName> {
    if raw.is_empty() || raw.len() > MAX_NAME_LEN {
        return None;
    }
    if let Some((prefix, suffix)) = raw.split_once("$M") {
        let valid_part = |part: &str| {
            part.bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
        };
        if !valid_part(prefix) || !valid_part(suffix) {
            return None;
        }
        return Some(SheetName::Indexed {
            prefix: prefix.to_owned(),
            suffix: suffix.to_owned(),
        });
    }
    if raw == "default" && sheet_count == 1 {
        return Some(SheetName::Fixed(raw.to_owned()));
    }
    None
}

/// Validate one per-level `sigh` token without allowing query or path metacharacters.
fn parse_signature(raw: &str) -> Option<&str> {
    if !(1..=MAX_SIGNATURE_LEN).contains(&raw.len()) {
        return None;
    }
    raw.bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'$' | b'='))
        .then_some(raw)
}

/// Verify a concrete sheet URL through the URL parser before accepting a storyboard tier.
fn approved_sheet_url(raw: &str, video: &str) -> bool {
    if raw.len() > MAX_ADDRESS {
        return false;
    }
    let expected_prefix = format!("/sb/{video}/storyboard");
    url::Url::parse(raw).is_ok_and(|parsed| {
        parsed.as_str() == raw
            && parsed.scheme() == "https"
            && parsed.host_str() == Some(STORYBOARD_HOST)
            && parsed.port().is_none()
            && parsed.username().is_empty()
            && parsed.password().is_none()
            && parsed.fragment().is_none()
            && parsed.path().starts_with(&expected_prefix)
            && parsed
                .path()
                .rsplit_once('.')
                .is_some_and(|(_, ext)| ext == "jpg")
            && parsed.query().is_some()
    })
}

/// Map adapter transport errors to redacted playback resolution errors.
fn map_transport_error(error: SourceError) -> ResolveError {
    match error {
        SourceError::InvalidResponse | SourceError::InvalidVideoId | SourceError::InvalidQuery => {
            ResolveError::Invalid
        }
        SourceError::MissingConfiguration
        | SourceError::Transport
        | SourceError::Http(_)
        | SourceError::MembershipPending
        | SourceError::Unauthorized
        | SourceError::Revoked
        | SourceError::InsufficientScope
        | SourceError::NoRefreshToken => ResolveError::Unavailable,
    }
}

/// Accept only an HTTP 200 bounded `image/jpeg` payload with JPEG SOI magic bytes.
fn validate_jpeg(response: Response) -> Result<Vec<u8>, ResolveError> {
    if response.status != 200 {
        return Err(ResolveError::Unavailable);
    }
    if response.body.len() > MAX_SHEET_BYTES {
        return Err(ResolveError::Invalid);
    }
    let media_type = response
        .content_type
        .as_deref()
        .and_then(|value| value.split(';').next())
        .map(str::trim);
    if !media_type.is_some_and(|value| value.eq_ignore_ascii_case("image/jpeg")) {
        return Err(ResolveError::Invalid);
    }
    if response.body.len() < MIN_JPEG_BYTES || !response.body.starts_with(JPEG_MAGIC) {
        return Err(ResolveError::Invalid);
    }
    Ok(response.body)
}

#[cfg(test)]
mod tests {
    //! Offline storyboard fixtures exercise parsing, URL safety, grid arithmetic and JPEG validation.
    use super::*;
    use serde_json::json;

    /// Synthetic video ID matching `VideoId` length and character rules.
    const VIDEO: &str = "9Umm2MAKsMc";

    /// Build a matched public recording response with an optional storyboard spec and duration.
    fn recording_player(spec: &str, length_seconds: Option<&str>) -> Value {
        let mut details = json!({"videoId": VIDEO});
        if let Some(length) = length_seconds {
            details["lengthSeconds"] = json!(length);
        }
        json!({
            "playabilityStatus": {"status": "OK"},
            "videoDetails": details,
            "storyboards": {
                "playerStoryboardSpecRenderer": {
                    "spec": spec
                }
            },
            "streamingData": {}
        })
    }

    /// Selects the highest-resolution timed tier, preserves `sqp`, interpolates `$L`/`$N`/`$M`
    /// without mutating `$M`/`$L`/`$N` inside `sigh`, redacts `Debug`, and computes exact grid bounds.
    /// spec: docs/specs/tv-streams.spec.md#recording-seek-previews
    #[test]
    fn parses_real_shaped_spec_interpolates_safely_and_computes_frames() {
        let sqp = "-oaymwENSDfyq4qpAwVwAcABBqLzl_8DBgjuuL7IBg==";
        let sig_l3 = "rs$M9_L$L_N$N_AOn4CLAIoMcJOQGe7LofhlIl3nOEZDoQxA";
        let spec = format!(
            "https://i.ytimg.com/sb/{VIDEO}/storyboard3_L$L/$N.jpg?sqp={sqp}\
             |48#27#100#10#10#0#default#rs$AOn4CLBvF4nAG9jq8RtTtKkaEYRSoM_Smg\
             |80#45#355#10#10#10000#M$M#rs$AOn4CLAPdBbyHYzLmyX9pokmSyJ2K26DAw\
             |160#90#355#5#5#10000#M$M#rs$AOn4CLCKZUDHRSWvWlK-4LTORa96ns1SUg\
             |320#180#355#3#3#10000#M$M#{sig_l3}"
        );
        let player = recording_player(&spec, Some("3537"));
        let sb = discover(&player, VIDEO).expect("valid storyboard");

        assert_eq!(sb.frame(0), Some((0, 0, 3, 3)));
        assert_eq!(sb.frame(9_999), Some((0, 0, 3, 3)));
        assert_eq!(sb.frame(10_000), Some((0, 1, 3, 3)));
        assert_eq!(sb.frame(89_999), Some((0, 8, 3, 3)));
        assert_eq!(sb.frame(90_000), Some((1, 0, 3, 3)));
        // Frame 354 is the last valid frame: 354 / 9 = 39, 354 % 9 = 3 (40 sheets total: 0..=39).
        assert_eq!(sb.frame(3_540_000), Some((39, 3, 3, 3)));
        assert_eq!(sb.frame(3_549_999), Some((39, 3, 3, 3)));
        assert_eq!(sb.frame(3_550_000), None);
        assert_eq!(sb.frame(u64::MAX), None);

        assert_eq!(
            sb.sheet_url(0).as_deref(),
            Some(
                format!(
                    "https://i.ytimg.com/sb/{VIDEO}/storyboard3_L3/M0.jpg?sqp={sqp}&sigh={sig_l3}"
                )
                .as_str()
            )
        );
        assert_eq!(
            sb.sheet_url(39).as_deref(),
            Some(
                format!(
                    "https://i.ytimg.com/sb/{VIDEO}/storyboard3_L3/M39.jpg?sqp={sqp}&sigh={sig_l3}"
                )
                .as_str()
            )
        );
        assert_eq!(sb.sheet_url(40), None);
        assert_eq!(sb.sheet(40), Err(ResolveError::Invalid));
        assert_eq!(sb.sheet(u32::MAX), Err(ResolveError::Invalid));

        let debug = format!("{sb:?}");
        assert_eq!(debug, "Storyboard { .. }");
        assert!(!debug.contains("ytimg"));
        assert!(!debug.contains("sigh"));
        assert!(!debug.contains(sqp));
        assert!(!debug.contains(sig_l3));
    }

    /// Supports base URLs without an existing query string and preserves original `$L` indices
    /// when an earlier or later tier is ineligible.
    /// spec: docs/specs/tv-streams.spec.md#recording-seek-previews
    #[test]
    fn supports_queryless_base_url_and_preserves_level_indices_across_skipped_tiers() {
        let spec = format!(
            "https://i.ytimg.com/sb/{VIDEO}/storyboard3_L$L/$N.jpg\
             |48#27#100#10#10#0#default#vpw4l5h3xmm2AkCT6nMZbvFIyJw\
             |80#45#90#10#10#2000#M$M#hCWDvBSbgeV52mPYmOHjgdLFI1o\
             |160#90#90#5#5#2000#M$M#ys1MKEnwYXA1QAcFiugAA_cZ81Q\
             |320#180#90#0#3#2000#M$M#bad_zero_cols"
        );
        let sb = discover(&recording_player(&spec, None), VIDEO).expect("L2 fallback");
        assert_eq!(sb.frame(0), Some((0, 0, 5, 5)));
        assert_eq!(sb.frame(49_999), Some((0, 24, 5, 5)));
        assert_eq!(sb.frame(50_000), Some((1, 0, 5, 5)));
        assert_eq!(sb.frame(179_999), Some((3, 14, 5, 5)));
        assert_eq!(sb.frame(180_000), None);
        assert_eq!(
            sb.sheet_url(3).as_deref(),
            Some(
                format!(
                    "https://i.ytimg.com/sb/{VIDEO}/storyboard3_L2/M3.jpg?sigh=ys1MKEnwYXA1QAcFiugAA_cZ81Q"
                )
                .as_str()
            )
        );
        assert_eq!(sb.sheet_url(4), None);
    }

    /// Zero-interval `default` overview sheets derive a positive interval from `lengthSeconds`
    /// and fail cleanly when duration is absent or when `default` spans multiple sheets.
    /// spec: docs/specs/tv-streams.spec.md#recording-seek-previews
    #[test]
    fn derives_interval_for_single_sheet_default_overview_only_with_valid_length() {
        let spec = format!(
            "https://i.ytimg.com/sb/{VIDEO}/storyboard3_L$L/$N.jpg\
             |48#27#100#10#10#0#default#vpw4l5h3xmm2AkCT6nMZbvFIyJw"
        );
        assert!(discover(&recording_player(&spec, None), VIDEO).is_none());
        assert!(discover(&recording_player(&spec, Some("0")), VIDEO).is_none());
        assert!(discover(&recording_player(&spec, Some("bad")), VIDEO).is_none());

        let sb = discover(&recording_player(&spec, Some("200")), VIDEO).expect("L0 default");
        assert_eq!(sb.frame(0), Some((0, 0, 10, 10)));
        assert_eq!(sb.frame(198_000), Some((0, 99, 10, 10)));
        assert_eq!(sb.frame(200_000), None);
        assert_eq!(
            sb.sheet_url(0).as_deref(),
            Some(
                format!(
                    "https://i.ytimg.com/sb/{VIDEO}/storyboard3_L0/default.jpg?sigh=vpw4l5h3xmm2AkCT6nMZbvFIyJw"
                )
                .as_str()
            )
        );
        assert_eq!(sb.sheet(1), Err(ResolveError::Invalid));

        let multi_sheet_default = format!(
            "https://i.ytimg.com/sb/{VIDEO}/storyboard3_L$L/$N.jpg\
             |48#27#101#10#10#2000#default#vpw4l5h3xmm2AkCT6nMZbvFIyJw"
        );
        assert!(discover(&recording_player(&multi_sheet_default, Some("202")), VIDEO).is_none());
    }

    /// Rejects untrusted hosts, wrong video IDs, traversal, bad paths, duplicate or uppercase
    /// query keys, query/path injection in names or signatures, and live storyboard formats.
    /// spec: docs/specs/tv-streams.spec.md#recording-seek-previews
    #[test]
    fn rejects_unapproved_origins_cross_video_paths_and_injection() {
        let valid_tier = "160#90#25#5#5#2000#M$M#rs$AOn4CLValidSig";
        for bad_base in [
            format!("http://i.ytimg.com/sb/{VIDEO}/storyboard3_L$L/$N.jpg"),
            format!("https://i.ytimg.com:443/sb/{VIDEO}/storyboard3_L$L/$N.jpg"),
            format!("https://user@i.ytimg.com/sb/{VIDEO}/storyboard3_L$L/$N.jpg"),
            format!("https://i.ytimg.com.evil.invalid/sb/{VIDEO}/storyboard3_L$L/$N.jpg"),
            format!("https://i1.ytimg.com/sb/{VIDEO}/storyboard3_L$L/$N.jpg"),
            format!("https://i9.ytimg.com/sb/{VIDEO}/storyboard3_L$L/$N.jpg"),
            format!("https://i.ytimg.com/vi/{VIDEO}/storyboard3_L$L/$N.jpg"),
            "https://i.ytimg.com/sb/OTHERVIDEO1/storyboard3_L$L/$N.jpg".to_owned(),
            format!("https://i.ytimg.com/sb/{VIDEO}/../OTHERVIDEO1/storyboard3_L$L/$N.jpg"),
            format!("https://i.ytimg.com/sb/{VIDEO}/storyboard_L$L/$N.jpg"),
            format!("https://i.ytimg.com/sb/{VIDEO}/storyboard3_L$L/$N.png"),
            format!("https://i.ytimg.com/sb/{VIDEO}/storyboard3_L$L/$N.jpg/extra"),
            format!("https://i.ytimg.com/sb/{VIDEO}/storyboard3_L$L/$N.jpg#frag"),
            format!("https://i.ytimg.com/sb/{VIDEO}\\storyboard3_L$L/$N.jpg"),
            format!("https://i.ytimg.com/sb/{VIDEO}/storyboard3_L$L/$N.jpg?"),
            format!("https://i.ytimg.com/sb/{VIDEO}/storyboard3_L$L/$N.jpg?sqp="),
            format!("https://i.ytimg.com/sb/{VIDEO}/storyboard3_L$L/$N.jpg?sqp=a&sqp=b"),
            format!("https://i.ytimg.com/sb/{VIDEO}/storyboard3_L$L/$N.jpg?sigh=injected"),
            format!("https://i.ytimg.com/sb/{VIDEO}/storyboard3_L$L/$N.jpg?Sqp=upper"),
            format!("https://i.ytimg.com/sb/{VIDEO}/storyboard3_L$L/$N.jpg?sqp=a;sigh=b"),
            format!("https://i.ytimg.com/sb/{VIDEO}/storyboard3_L$L/$N.jpg?sqp=a b"),
            format!("https://i.ytimg.com/sb/{VIDEO}/storyboard3_L$L/$N.jpg?sqp=a'b"),
            format!("https://i.ytimg.com/sb/{VIDEO}/storyboard3_L$L/$N.jpg?sqp=a<b"),
            format!("https://i.ytimg.com/sb/{VIDEO}/storyboard3_L$L/$N.jpg?sqp=a%ZZ"),
            format!("https://i.ytimg.com/sb/{VIDEO}/storyboard3_L$L/$N.jpg?sqp=a%00"),
            format!("https://i.ytimg.com/sb/{VIDEO}/storyboard_live_90_3x3_b1/M$M.jpg"),
        ] {
            let spec = format!("{bad_base}|{valid_tier}");
            assert!(
                discover(&recording_player(&spec, Some("60")), VIDEO).is_none(),
                "expected rejection for base URL: {bad_base}"
            );
        }

        let good_base = format!("https://i.ytimg.com/sb/{VIDEO}/storyboard3_L$L/$N.jpg");
        for bad_tier in [
            "160#90#25#5#5#2000#../evil$M#rs$AOn4CLValidSig",
            "160#90#25#5#5#2000#M$M/evil#rs$AOn4CLValidSig",
            "160#90#25#5#5#2000#M$M$M#rs$AOn4CLValidSig",
            "160#90#25#5#5#2000#M$M?x=1#rs$AOn4CLValidSig",
            "160#90#25#5#5#2000#other#rs$AOn4CLValidSig",
            "160#90#25#5#5#2000#M$M#",
            "160#90#25#5#5#2000#M$M#sig&evil=1",
            "160#90#25#5#5#2000#M$M#sig#frag",
            "160#90#25#5#5#2000#M$M#sig?x=1",
            "160#90#25#5#5#2000#M$M#sig;x=1",
            "160#90#25#5#5#2000#M$M#sig%26evil=1",
            "160#90#25#5#5#2000#M$M#sig/path",
            "160#90#25#5#5#2000#M$M#sig space",
            "160#90#25#5#5#2000#M$M#sig\nline",
        ] {
            let spec = format!("{good_base}|{bad_tier}");
            assert!(
                discover(&recording_player(&spec, Some("60")), VIDEO).is_none(),
                "expected rejection for tier: {bad_tier}"
            );
        }

        let live_spec = format!(
            "https://i.ytimg.com/sb/{VIDEO}/storyboard_live_90_3x3_b1/M$M.jpg?rs=AOn4CL#159#90#3#3"
        );
        assert!(discover(&recording_player(&live_spec, Some("60")), VIDEO).is_none());
    }

    /// Rejects invalid dimensions, zero/overflow grid values, bad field counts, signed integers,
    /// oversized specs, live/upcoming/ad-marked responses and video ID mismatches.
    /// spec: docs/specs/tv-streams.spec.md#recording-seek-previews
    #[test]
    fn rejects_invalid_geometry_overflows_and_ineligible_responses() {
        let base = format!("https://i.ytimg.com/sb/{VIDEO}/storyboard3_L$L/$N.jpg");
        for bad_tier in [
            "160#90#25#5#5#2000#M$M",
            "160#90#25#5#5#2000#M$M#sig#extra",
            "0#90#25#5#5#2000#M$M#sig",
            "160#0#25#5#5#2000#M$M#sig",
            "1921#90#25#5#5#2000#M$M#sig",
            "160#1921#25#5#5#2000#M$M#sig",
            "160#90#0#5#5#2000#M$M#sig",
            "160#90#100001#5#5#2000#M$M#sig",
            "160#90#25#0#5#2000#M$M#sig",
            "160#90#25#5#0#2000#M$M#sig",
            "160#90#25#65#5#2000#M$M#sig",
            "160#90#25#33#33#2000#M$M#sig",
            "1000#90#25#9#5#2000#M$M#sig",
            "160#1000#25#5#9#2000#M$M#sig",
            "160#90#20000#1#1#2000#M$M#sig",
            "160#90#25#5#5#3600001#M$M#sig",
            "+160#90#25#5#5#2000#M$M#sig",
            "160#90#4294967296#5#5#2000#M$M#sig",
            "160#90#25#5#5#18446744073709551616#M$M#sig",
        ] {
            let spec = format!("{base}|{bad_tier}");
            assert!(
                discover(&recording_player(&spec, Some("60")), VIDEO).is_none(),
                "expected geometry rejection for tier: {bad_tier}"
            );
        }

        let valid_spec = format!("{base}|160#90#25#5#5#2000#M$M#sig");
        let mut live = recording_player(&valid_spec, Some("60"));
        live["videoDetails"]["isLive"] = json!(true);
        assert!(discover(&live, VIDEO).is_none());

        let mut upcoming = recording_player(&valid_spec, Some("60"));
        upcoming["videoDetails"]["isUpcoming"] = json!(true);
        assert!(discover(&upcoming, VIDEO).is_none());

        let mut with_ads = recording_player(&valid_spec, Some("60"));
        with_ads["adPlacements"] = json!([{}]);
        assert!(discover(&with_ads, VIDEO).is_none());

        let mut unplayable = recording_player(&valid_spec, Some("60"));
        unplayable["playabilityStatus"]["status"] = json!("UNPLAYABLE");
        assert!(discover(&unplayable, VIDEO).is_none());

        let valid_player = recording_player(&valid_spec, Some("60"));
        assert!(discover(&valid_player, "OTHERVIDEO1").is_none());
        assert!(discover(&valid_player, "short").is_none());

        let too_many_levels = format!("{base}{}", "|160#90#25#5#5#2000#M$M#sig".repeat(17));
        assert!(discover(&recording_player(&too_many_levels, Some("60")), VIDEO).is_none());

        let oversized_spec = format!(
            "{base}?sqp={}|160#90#25#5#5#2000#M$M#sig",
            "a".repeat(MAX_SPEC_BYTES)
        );
        assert!(discover(&recording_player(&oversized_spec, Some("60")), VIDEO).is_none());

        // Exact ties between valid tiers preserve the first tier.
        let tied_spec =
            format!("{base}|160#90#25#5#5#2000#M$M#first_sig|160#90#25#5#5#2000#M$M#second_sig");
        let tied = discover(&recording_player(&tied_spec, Some("60")), VIDEO).expect("tied tier");
        assert_eq!(
            tied.sheet_url(0).as_deref(),
            Some(
                format!("https://i.ytimg.com/sb/{VIDEO}/storyboard3_L0/M0.jpg?sigh=first_sig")
                    .as_str()
            )
        );
    }

    /// Accepts only HTTP 200 bounded `image/jpeg` bodies starting with JPEG SOI bytes,
    /// rejecting redirects, non-JPEG media types, bad magic bytes and oversized payloads.
    /// spec: docs/specs/tv-streams.spec.md#recording-seek-previews
    #[test]
    fn validates_bounded_jpeg_responses_and_rejects_redirects_or_wrong_content() {
        let valid_jpeg = vec![0xff, 0xd8, 0xff, 0xe0, 0x00, 0x10];
        let ok_response = Response {
            status: 200,
            content_type: Some("image/jpeg; charset=binary".to_owned()),
            body: valid_jpeg.clone(),
        };
        assert_eq!(validate_jpeg(ok_response), Ok(valid_jpeg.clone()));

        let mut at_limit = valid_jpeg;
        at_limit.resize(MAX_SHEET_BYTES, 0x00);
        assert_eq!(
            validate_jpeg(Response {
                status: 200,
                content_type: Some("IMAGE/JPEG".to_owned()),
                body: at_limit.clone(),
            }),
            Ok(at_limit.clone())
        );

        at_limit.push(0x00);
        assert_eq!(
            validate_jpeg(Response {
                status: 200,
                content_type: Some("image/jpeg".to_owned()),
                body: at_limit,
            }),
            Err(ResolveError::Invalid)
        );

        for status in [204, 301, 302, 403, 404, 500] {
            assert_eq!(
                validate_jpeg(Response {
                    status,
                    content_type: Some("image/jpeg".to_owned()),
                    body: vec![0xff, 0xd8, 0xff, 0xe0],
                }),
                Err(ResolveError::Unavailable)
            );
        }

        for content_type in [
            None,
            Some("text/html"),
            Some("image/png"),
            Some("image/webp"),
        ] {
            assert_eq!(
                validate_jpeg(Response {
                    status: 200,
                    content_type: content_type.map(str::to_owned),
                    body: vec![0xff, 0xd8, 0xff, 0xe0],
                }),
                Err(ResolveError::Invalid)
            );
        }

        for bad_body in [
            b"".as_slice(),
            b"\xff\xd8",
            b"\xff\xd8\xff",
            b"\x89PNG\r\n\x1a\n",
            b"RIFF\x00\x00\x00\x00WEBP",
            b"<html>error</html>",
        ] {
            assert_eq!(
                validate_jpeg(Response {
                    status: 200,
                    content_type: Some("image/jpeg".to_owned()),
                    body: bad_body.to_vec(),
                }),
                Err(ResolveError::Invalid)
            );
        }

        assert_eq!(
            map_transport_error(SourceError::InvalidResponse),
            ResolveError::Invalid
        );
        assert_eq!(
            map_transport_error(SourceError::Transport),
            ResolveError::Unavailable
        );
    }
}
