//! Assemble a minimal in-memory Matroska clip holding one video sync sample.
//!
//! Takes one validated video `TrackEntry` payload, its matching track number, and a
//! prefix of one `Cluster` starting at the `Cluster` element ID. Returns a self-contained
//! Matroska video with a 1 ms `TimestampScale`, the original `TrackEntry` bytes, and a
//! single rebased sync `SimpleBlock` preserving the original encoded sample bytes.
//! spec: docs/specs/player.spec.md#matroska-sync-sample

/// Maximum accepted `TrackEntry` payload length (`256 KiB`).
const MAX_TRACK_BYTES: usize = 256 * 1024;
/// Maximum accepted `Cluster` input prefix length (`8 MiB`).
const MAX_CLUSTER_BYTES: usize = 8 * 1024 * 1024;

/// Maximum byte width of an EBML Element ID.
const MAX_ID_BYTES: usize = 4;
/// Maximum byte width of an EBML VINT size or track number.
const MAX_VINT_BYTES: usize = 8;
/// Maximum byte width of an EBML unsigned integer element payload.
const MAX_UINT_BYTES: usize = 8;

/// Relative timecode byte width inside a `SimpleBlock` header (signed 16-bit big-endian).
const SIMPLE_BLOCK_TIMECODE_BYTES: usize = 2;
/// Bytes after the track number VINT in a `SimpleBlock` header: 2-byte timecode + 1-byte flags.
const SIMPLE_BLOCK_TAIL_BYTES: usize = SIMPLE_BLOCK_TIMECODE_BYTES + 1;
/// Minimum length of a Matroska video `CodecID` (`"V_"` plus at least one character).
const MIN_VIDEO_CODEC_ID_BYTES: usize = 3;
/// Inclusive ASCII graphic range (`!`' through `'~'`) allowed inside a Matroska `CodecID`.
const MIN_CODEC_ID_ASCII: u8 = 0x21;
/// Upper bound of ASCII graphic characters allowed inside a Matroska `CodecID`.
const MAX_CODEC_ID_ASCII: u8 = 0x7E;
/// All-ones VINT data sentinel values for widths `1..=8` bytes (RFC 8794 section 6).
const VINT_ALL_ONES: [u64; MAX_VINT_BYTES] = [
    0x7F,
    0x3FFF,
    0x001F_FFFF,
    0x0FFF_FFFF,
    0x0007_FFFF_FFFF,
    0x03FF_FFFF_FFFF,
    0x0001_FFFF_FFFF_FFFF,
    0x00FF_FFFF_FFFF_FFFF,
];

/// Matroska `TrackType` value for video tracks.
const TRACK_TYPE_VIDEO: u64 = 1;
/// Matroska `ContentEncodingType` value for compression (as opposed to `1` = encryption).
const CONTENT_ENCODING_TYPE_COMPRESSION: u64 = 0;

/// `SimpleBlock` flag bit 7: sample is a keyframe (sync sample).
const SIMPLE_BLOCK_KEYFRAME_MASK: u8 = 0x80;
/// `SimpleBlock` flag bit 3: sample is invisible (decode-only).
const SIMPLE_BLOCK_INVISIBLE_MASK: u8 = 0x08;
/// `SimpleBlock` flag bits 2..1: lacing mode (nonzero means laced).
const SIMPLE_BLOCK_LACING_MASK: u8 = 0x06;

/// EBML header element ID.
const ID_EBML: u32 = 0x1A45_DFA3;
/// `EBMLVersion` element ID.
const ID_EBML_VERSION: u32 = 0x4286;
/// `EBMLReadVersion` element ID.
const ID_EBML_READ_VERSION: u32 = 0x42F7;
/// `EBMLMaxIDLength` element ID.
const ID_EBML_MAX_ID_LENGTH: u32 = 0x42F2;
/// `EBMLMaxSizeLength` element ID.
const ID_EBML_MAX_SIZE_LENGTH: u32 = 0x42F3;
/// `DocType` element ID.
const ID_DOC_TYPE: u32 = 0x4282;
/// `DocTypeVersion` element ID.
const ID_DOC_TYPE_VERSION: u32 = 0x4287;
/// `DocTypeReadVersion` element ID.
const ID_DOC_TYPE_READ_VERSION: u32 = 0x4285;

/// `Segment` element ID.
const ID_SEGMENT: u32 = 0x1853_8067;
/// `SeekHead` element ID.
const ID_SEEK_HEAD: u32 = 0x114D_9B74;
/// `Info` element ID.
const ID_INFO: u32 = 0x1549_A966;
/// `TimestampScale` element ID.
const ID_TIMESTAMP_SCALE: u32 = 0x002A_D7B1;
/// `MuxingApp` element ID.
const ID_MUXING_APP: u32 = 0x4D80;
/// `WritingApp` element ID.
const ID_WRITING_APP: u32 = 0x5741;

/// `Tracks` element ID.
const ID_TRACKS: u32 = 0x1654_AE6B;
/// `TrackEntry` element ID.
const ID_TRACK_ENTRY: u32 = 0xAE;
/// `TrackNumber` element ID.
const ID_TRACK_NUMBER: u32 = 0xD7;
/// `TrackType` element ID.
const ID_TRACK_TYPE: u32 = 0x83;
/// `CodecID` element ID.
const ID_CODEC_ID: u32 = 0x86;
/// `Video` master element ID.
const ID_VIDEO: u32 = 0xE0;
/// `Audio` master element ID.
const ID_AUDIO: u32 = 0xE1;
/// `ContentEncodings` master element ID.
const ID_CONTENT_ENCODINGS: u32 = 0x6D80;
/// `ContentEncoding` master element ID.
const ID_CONTENT_ENCODING: u32 = 0x6240;
/// `ContentEncodingType` unsigned integer element ID.
const ID_CONTENT_ENCODING_TYPE: u32 = 0x5033;
/// `ContentCompression` master element ID.
const ID_CONTENT_COMPRESSION: u32 = 0x5034;
/// `ContentEncryption` master element ID.
const ID_CONTENT_ENCRYPTION: u32 = 0x5035;

/// `Cluster` element ID.
const ID_CLUSTER: u32 = 0x1F43_B675;
/// Cluster `Timestamp` element ID.
const ID_TIMESTAMP: u32 = 0xE7;
/// `SimpleBlock` element ID.
const ID_SIMPLE_BLOCK: u32 = 0xA3;

/// `Cues` element ID.
const ID_CUES: u32 = 0x1C53_BB6B;
/// `Attachments` element ID.
const ID_ATTACHMENTS: u32 = 0x1941_A469;
/// `Chapters` element ID.
const ID_CHAPTERS: u32 = 0x1043_A770;
/// `Tags` element ID.
const ID_TAGS: u32 = 0x1254_C367;

/// EBML format version written in the output header.
const EBML_VERSION: u8 = 1;
/// Minimum EBML reader version required for the output header.
const EBML_READ_VERSION: u8 = 1;
/// Matroska document type string.
const DOC_TYPE_MATROSKA: &[u8] = b"matroska";
/// Matroska `DocTypeVersion` matching v4 track elements.
const DOC_TYPE_VERSION: u8 = 4;
/// Matroska `DocTypeReadVersion` compatible with v2 readers (`SimpleBlock`).
const DOC_TYPE_READ_VERSION: u8 = 2;
/// `TimestampScale` payload for 1 ms (`1_000_000` ns) in big-endian bytes.
const TIMESTAMP_SCALE_1_MS: [u8; 3] = [0x0F, 0x42, 0x40];
/// Muxing and writing application name recorded in `Info`.
const APP_NAME: &[u8] = b"yaai.os";

/// Decoded EBML element data size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ElementSize {
    /// Finite element payload length in bytes.
    Known(u64),
    /// All-ones VINT sentinel denoting an unknown-size master element.
    Unknown,
}

/// Outcome of inspecting one `SimpleBlock` payload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BlockSample<'a> {
    /// Complete visible unlaced sync sample for the target track.
    Eligible(&'a [u8]),
    /// Valid `SimpleBlock` that does not qualify for the target track.
    Skip,
    /// Malformed `SimpleBlock` header.
    Malformed,
}

/// Decoded EBML element header (ID, size and total header byte length).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct ElementHeader {
    /// Raw EBML element ID including its VINT marker bit.
    id: u32,
    /// Declared payload size or unknown-size sentinel.
    size: ElementSize,
    /// Combined byte length of the ID and size fields.
    header_len: usize,
}

/// Assemble a minimal in-memory Matroska video clip holding one sync `SimpleBlock`.
///
/// `track` must be the exact payload of one video `TrackEntry` element (without its
/// `0xAE` ID or size VINT) whose `TrackNumber` matches `number`. `cluster` must start
/// at a `Cluster` element ID (`0x1F43B675`) and may be truncated after the first
/// complete eligible sync `SimpleBlock` for `number`.
///
/// Returns `None` when inputs exceed budget (`256 KiB` track entry, `8 MiB` cluster),
/// contain malformed or out-of-bounds EBML, describe an encrypted or non-video track,
/// or contain no complete visible unlaced sync `SimpleBlock` for `number`.
/// spec: docs/specs/player.spec.md#matroska-sync-sample
#[must_use]
pub fn clip(track: &[u8], number: u32, cluster: &[u8]) -> Option<Vec<u8>> {
    if number == 0
        || track.is_empty()
        || track.len() > MAX_TRACK_BYTES
        || cluster.is_empty()
        || cluster.len() > MAX_CLUSTER_BYTES
    {
        return None;
    }

    validate_track_entry(track, number)?;
    let sample = find_sync_sample(cluster, number)?;
    build_matroska_clip(track, number, sample)
}

/// Validate one complete `TrackEntry` payload for a clear video track matching `number`.
fn validate_track_entry(track: &[u8], number: u32) -> Option<()> {
    let mut seen_number = false;
    let mut seen_video_type = false;
    let mut seen_codec_id = false;
    let mut pos = 0_usize;

    while pos < track.len() {
        let (id, payload, next) = read_known_element(track, pos)?;
        match id {
            ID_TRACK_NUMBER => {
                if seen_number {
                    return None;
                }
                let parsed = read_uint(payload)?;
                if u32::try_from(parsed).ok()? != number {
                    return None;
                }
                seen_number = true;
            }
            ID_TRACK_TYPE => {
                if seen_video_type {
                    return None;
                }
                if read_uint(payload)? != TRACK_TYPE_VIDEO {
                    return None;
                }
                seen_video_type = true;
            }
            ID_CODEC_ID => {
                if seen_codec_id || !is_video_codec_id(payload) {
                    return None;
                }
                seen_codec_id = true;
            }
            ID_AUDIO | ID_CONTENT_ENCRYPTION => return None,
            ID_VIDEO => validate_ebml_children(payload)?,
            ID_CONTENT_ENCODINGS => validate_content_encodings(payload)?,
            _ => {}
        }
        pos = next;
    }

    if seen_number && seen_video_type && seen_codec_id {
        Some(())
    } else {
        None
    }
}

/// Check that a Matroska `CodecID` payload is a valid ASCII video codec identifier.
fn is_video_codec_id(raw: &[u8]) -> bool {
    // RFC 8794 section 7.4 allows trailing zero-octet padding on ASCII string elements.
    let mut trimmed = raw;
    while let Some(rest) = trimmed.strip_suffix(&[0]) {
        trimmed = rest;
    }
    trimmed.len() >= MIN_VIDEO_CODEC_ID_BYTES
        && trimmed.starts_with(b"V_")
        && trimmed
            .iter()
            .all(|&byte| (MIN_CODEC_ID_ASCII..=MAX_CODEC_ID_ASCII).contains(&byte))
}

/// Validate that `payload` consists solely of well-formed known-size EBML children.
fn validate_ebml_children(payload: &[u8]) -> Option<()> {
    let mut pos = 0_usize;
    while pos < payload.len() {
        let (_, _, next) = read_known_element(payload, pos)?;
        pos = next;
    }
    Some(())
}

/// Validate a `ContentEncodings` master element and reject any encrypted track encoding.
fn validate_content_encodings(payload: &[u8]) -> Option<()> {
    let mut seen_encoding = false;
    let mut pos = 0_usize;

    while pos < payload.len() {
        let (id, child, next) = read_known_element(payload, pos)?;
        match id {
            ID_CONTENT_ENCODING => {
                validate_content_encoding(child)?;
                seen_encoding = true;
            }
            ID_CONTENT_ENCRYPTION => return None,
            _ => {}
        }
        pos = next;
    }

    seen_encoding.then_some(())
}

/// Validate one `ContentEncoding` master element and reject encryption or unknown types.
fn validate_content_encoding(payload: &[u8]) -> Option<()> {
    let mut pos = 0_usize;

    while pos < payload.len() {
        let (id, child, next) = read_known_element(payload, pos)?;
        match id {
            ID_CONTENT_ENCRYPTION => return None,
            ID_CONTENT_ENCODING_TYPE => {
                if read_uint(child)? != CONTENT_ENCODING_TYPE_COMPRESSION {
                    return None;
                }
            }
            ID_CONTENT_COMPRESSION => validate_ebml_children(child)?,
            _ => {}
        }
        pos = next;
    }

    Some(())
}

/// Scan one `Cluster` prefix for the first complete eligible sync `SimpleBlock` sample.
fn find_sync_sample(cluster: &[u8], number: u32) -> Option<&[u8]> {
    let header = read_element_header(cluster, 0)?;
    if header.id != ID_CLUSTER {
        return None;
    }

    let declared_end = match header.size {
        ElementSize::Known(size) => {
            let start_u64 = u64::try_from(header.header_len).ok()?;
            Some(start_u64.checked_add(size)?)
        }
        ElementSize::Unknown => None,
    };

    let scan_limit = match declared_end {
        Some(end) => usize::try_from(end).map_or(cluster.len(), |end| end.min(cluster.len())),
        None => cluster.len(),
    };

    let mut pos = header.header_len;
    while pos < scan_limit {
        let child = read_element_header(cluster, pos)?;
        if is_top_level_element(child.id) {
            return None;
        }
        let ElementSize::Known(child_size) = child.size else {
            return None;
        };

        let payload_start = pos.checked_add(child.header_len)?;
        let payload_start_u64 = u64::try_from(payload_start).ok()?;
        let child_end_u64 = payload_start_u64.checked_add(child_size)?;

        if let Some(end) = declared_end
            && child_end_u64 > end
        {
            return None;
        }

        let child_end = usize::try_from(child_end_u64).ok()?;
        if child_end > scan_limit {
            return None;
        }

        let payload = cluster.get(payload_start..child_end)?;
        match child.id {
            ID_TIMESTAMP => {
                let _ = read_uint(payload)?;
            }
            ID_SIMPLE_BLOCK => match extract_eligible_sample(payload, number) {
                BlockSample::Eligible(sample) => return Some(sample),
                BlockSample::Skip => {}
                BlockSample::Malformed => return None,
            },
            _ => {}
        }
        pos = child_end;
    }

    None
}

/// Parse a `SimpleBlock` payload and classify it as eligible, skippable or malformed.
fn extract_eligible_sample(payload: &[u8], number: u32) -> BlockSample<'_> {
    let Some((ElementSize::Known(track_number_u64), track_len)) = read_vint_size(payload) else {
        return BlockSample::Malformed;
    };
    let Ok(track_number) = u32::try_from(track_number_u64) else {
        return BlockSample::Malformed;
    };
    if track_number == 0 {
        return BlockSample::Malformed;
    }

    let Some(flags_offset) = track_len.checked_add(SIMPLE_BLOCK_TIMECODE_BYTES) else {
        return BlockSample::Malformed;
    };
    let Some(header_len) = track_len.checked_add(SIMPLE_BLOCK_TAIL_BYTES) else {
        return BlockSample::Malformed;
    };
    let Some(&flags) = payload.get(flags_offset) else {
        return BlockSample::Malformed;
    };
    let Some(sample) = payload.get(header_len..) else {
        return BlockSample::Malformed;
    };

    let is_keyframe = (flags & SIMPLE_BLOCK_KEYFRAME_MASK) != 0;
    let is_visible = (flags & SIMPLE_BLOCK_INVISIBLE_MASK) == 0;
    let is_unlaced = (flags & SIMPLE_BLOCK_LACING_MASK) == 0;

    if track_number == number && is_keyframe && is_visible && is_unlaced && !sample.is_empty() {
        BlockSample::Eligible(sample)
    } else {
        BlockSample::Skip
    }
}

/// Return whether `id` is a Matroska Level 0 or Level 1 element that terminates an open `Cluster`.
fn is_top_level_element(id: u32) -> bool {
    matches!(
        id,
        ID_EBML
            | ID_SEGMENT
            | ID_SEEK_HEAD
            | ID_INFO
            | ID_TRACKS
            | ID_CLUSTER
            | ID_CUES
            | ID_ATTACHMENTS
            | ID_CHAPTERS
            | ID_TAGS
    )
}

/// Read one complete known-size EBML element starting at `offset` within `input`.
fn read_known_element(input: &[u8], offset: usize) -> Option<(u32, &[u8], usize)> {
    let header = read_element_header(input, offset)?;
    let ElementSize::Known(size) = header.size else {
        return None;
    };
    let payload_start = offset.checked_add(header.header_len)?;
    let size_usize = usize::try_from(size).ok()?;
    let end = payload_start.checked_add(size_usize)?;
    let payload = input.get(payload_start..end)?;
    Some((header.id, payload, end))
}

/// Read an EBML element ID and size VINT starting at `offset` within `input`.
fn read_element_header(input: &[u8], offset: usize) -> Option<ElementHeader> {
    let slice = input.get(offset..)?;
    let (id, id_len) = read_element_id(slice)?;
    let size_slice = slice.get(id_len..)?;
    let (size, size_len) = read_vint_size(size_slice)?;
    let header_len = id_len.checked_add(size_len)?;
    Some(ElementHeader {
        id,
        size,
        header_len,
    })
}

/// Read a canonical 1-to-4-byte EBML Element ID, keeping its VINT marker bit.
fn read_element_id(input: &[u8]) -> Option<(u32, usize)> {
    let &first = input.first()?;
    if first == 0 {
        return None;
    }
    let len = usize::try_from(first.leading_zeros())
        .ok()?
        .checked_add(1)?;
    if len > MAX_ID_BYTES {
        return None;
    }
    let bytes = input.get(..len)?;
    let id = match bytes {
        [a] => u32::from(*a),
        [a, b] => u32::from(u16::from_be_bytes([*a, *b])),
        [a, b, c] => u32::from_be_bytes([0, *a, *b, *c]),
        [a, b, c, d] => u32::from_be_bytes([*a, *b, *c, *d]),
        _ => return None,
    };
    let (min_data, max_data) = match len {
        1 => (1_u32, 0x7E_u32),
        2 => (0x7F_u32, 0x3FFE_u32),
        3 => (0x3FFF_u32, 0x1F_FFFE_u32),
        4 => (0x1F_FFFF_u32, 0x0FFF_FFFE_u32),
        _ => return None,
    };
    let data = id & (max_data | 1);
    if data < min_data || data > max_data {
        return None;
    }
    Some((id, len))
}

/// Read a 1-to-8-byte EBML VINT data value, returning its decoded size and byte width.
fn read_vint_size(input: &[u8]) -> Option<(ElementSize, usize)> {
    let &first = input.first()?;
    if first == 0 {
        return None;
    }
    let len = usize::try_from(first.leading_zeros())
        .ok()?
        .checked_add(1)?;
    let &all_ones = len.checked_sub(1).and_then(|idx| VINT_ALL_ONES.get(idx))?;
    let marker_mask: u8 = match len {
        1 => 0x7F,
        2 => 0x3F,
        3 => 0x1F,
        4 => 0x0F,
        5 => 0x07,
        6 => 0x03,
        7 => 0x01,
        8 => 0x00,
        _ => return None,
    };
    let bytes = input.get(..len)?;
    let mut padded = [0_u8; MAX_VINT_BYTES];
    let start = MAX_VINT_BYTES.checked_sub(len)?;
    let dst = padded.get_mut(start..)?;
    dst.copy_from_slice(bytes);
    if let Some(lead) = dst.first_mut() {
        *lead &= marker_mask;
    }
    let value = u64::from_be_bytes(padded);
    let size = if value == all_ones {
        ElementSize::Unknown
    } else {
        ElementSize::Known(value)
    };
    Some((size, len))
}

/// Decode a big-endian EBML unsigned integer payload of zero to eight bytes.
fn read_uint(payload: &[u8]) -> Option<u64> {
    let start = MAX_UINT_BYTES.checked_sub(payload.len())?;
    let mut padded = [0_u8; MAX_UINT_BYTES];
    padded.get_mut(start..)?.copy_from_slice(payload);
    Some(u64::from_be_bytes(padded))
}

/// Assemble the complete single-frame Matroska container in one pre-sized allocation.
fn build_matroska_clip(track: &[u8], number: u32, sample: &[u8]) -> Option<Vec<u8>> {
    let ebml_payload_len = element_len(ID_EBML_VERSION, 1)?
        .checked_add(element_len(ID_EBML_READ_VERSION, 1)?)?
        .checked_add(element_len(ID_EBML_MAX_ID_LENGTH, 1)?)?
        .checked_add(element_len(ID_EBML_MAX_SIZE_LENGTH, 1)?)?
        .checked_add(element_len(ID_DOC_TYPE, DOC_TYPE_MATROSKA.len())?)?
        .checked_add(element_len(ID_DOC_TYPE_VERSION, 1)?)?
        .checked_add(element_len(ID_DOC_TYPE_READ_VERSION, 1)?)?;
    let ebml_len = element_len(ID_EBML, ebml_payload_len)?;

    let info_payload_len = element_len(ID_TIMESTAMP_SCALE, TIMESTAMP_SCALE_1_MS.len())?
        .checked_add(element_len(ID_MUXING_APP, APP_NAME.len())?)?
        .checked_add(element_len(ID_WRITING_APP, APP_NAME.len())?)?;
    let info_len = element_len(ID_INFO, info_payload_len)?;

    let track_entry_len = element_len(ID_TRACK_ENTRY, track.len())?;
    let tracks_len = element_len(ID_TRACKS, track_entry_len)?;

    let track_vint_len = vint_len(u64::from(number))?;
    let block_payload_len = track_vint_len
        .checked_add(SIMPLE_BLOCK_TAIL_BYTES)?
        .checked_add(sample.len())?;
    let block_len = element_len(ID_SIMPLE_BLOCK, block_payload_len)?;
    let cluster_timestamp_len = element_len(ID_TIMESTAMP, 1)?;
    let cluster_payload_len = cluster_timestamp_len.checked_add(block_len)?;
    let cluster_len = element_len(ID_CLUSTER, cluster_payload_len)?;

    let segment_payload_len = info_len.checked_add(tracks_len)?.checked_add(cluster_len)?;
    let segment_len = element_len(ID_SEGMENT, segment_payload_len)?;
    let total_len = ebml_len.checked_add(segment_len)?;

    let mut out = Vec::with_capacity(total_len);

    push_header(&mut out, ID_EBML, ebml_payload_len)?;
    push_bytes_element(&mut out, ID_EBML_VERSION, &[EBML_VERSION])?;
    push_bytes_element(&mut out, ID_EBML_READ_VERSION, &[EBML_READ_VERSION])?;
    push_bytes_element(
        &mut out,
        ID_EBML_MAX_ID_LENGTH,
        &[u8::try_from(MAX_ID_BYTES).ok()?],
    )?;
    push_bytes_element(
        &mut out,
        ID_EBML_MAX_SIZE_LENGTH,
        &[u8::try_from(MAX_VINT_BYTES).ok()?],
    )?;
    push_bytes_element(&mut out, ID_DOC_TYPE, DOC_TYPE_MATROSKA)?;
    push_bytes_element(&mut out, ID_DOC_TYPE_VERSION, &[DOC_TYPE_VERSION])?;
    push_bytes_element(&mut out, ID_DOC_TYPE_READ_VERSION, &[DOC_TYPE_READ_VERSION])?;

    push_header(&mut out, ID_SEGMENT, segment_payload_len)?;

    push_header(&mut out, ID_INFO, info_payload_len)?;
    push_bytes_element(&mut out, ID_TIMESTAMP_SCALE, &TIMESTAMP_SCALE_1_MS)?;
    push_bytes_element(&mut out, ID_MUXING_APP, APP_NAME)?;
    push_bytes_element(&mut out, ID_WRITING_APP, APP_NAME)?;

    push_header(&mut out, ID_TRACKS, track_entry_len)?;
    push_bytes_element(&mut out, ID_TRACK_ENTRY, track)?;

    push_header(&mut out, ID_CLUSTER, cluster_payload_len)?;
    push_bytes_element(&mut out, ID_TIMESTAMP, &[0])?;
    push_header(&mut out, ID_SIMPLE_BLOCK, block_payload_len)?;
    push_vint(&mut out, u64::from(number))?;
    out.extend_from_slice(&[0x00, 0x00, SIMPLE_BLOCK_KEYFRAME_MASK]);
    out.extend_from_slice(sample);

    Some(out)
}

/// Compute the total serialized byte length of an EBML element with `payload_len` bytes.
fn element_len(id: u32, payload_len: usize) -> Option<usize> {
    let size_u64 = u64::try_from(payload_len).ok()?;
    id_len(id)
        .checked_add(vint_len(size_u64)?)?
        .checked_add(payload_len)
}

/// Return the encoded byte width (`1..=4`) of an EBML Element ID.
fn id_len(id: u32) -> usize {
    if id <= 0xFF {
        1
    } else if id <= 0xFFFF {
        2
    } else if id <= 0xFF_FFFF {
        3
    } else {
        4
    }
}

/// Return the shortest valid EBML VINT width (`1..=8`) that represents `value` without all-ones.
fn vint_len(value: u64) -> Option<usize> {
    VINT_ALL_ONES
        .iter()
        .position(|&limit| value < limit)
        .and_then(|idx| idx.checked_add(1))
}

/// Append an EBML element ID and payload size VINT to `out`.
fn push_header(out: &mut Vec<u8>, id: u32, payload_len: usize) -> Option<()> {
    push_id(out, id);
    let size_u64 = u64::try_from(payload_len).ok()?;
    push_vint(out, size_u64)
}

/// Append a complete EBML element with a fixed byte payload to `out`.
fn push_bytes_element(out: &mut Vec<u8>, id: u32, payload: &[u8]) -> Option<()> {
    push_header(out, id, payload.len())?;
    out.extend_from_slice(payload);
    Some(())
}

/// Append a big-endian 1-to-4-byte EBML Element ID to `out`.
fn push_id(out: &mut Vec<u8>, id: u32) {
    let [a, b, c, d] = id.to_be_bytes();
    if id <= 0xFF {
        out.push(d);
    } else if id <= 0xFFFF {
        out.extend_from_slice(&[c, d]);
    } else if id <= 0xFF_FFFF {
        out.extend_from_slice(&[b, c, d]);
    } else {
        out.extend_from_slice(&[a, b, c, d]);
    }
}

/// Append the shortest valid EBML VINT encoding of `value` to `out`.
fn push_vint(out: &mut Vec<u8>, value: u64) -> Option<()> {
    let len = vint_len(value)?;
    let marker: u8 = match len {
        1 => 0x80,
        2 => 0x40,
        3 => 0x20,
        4 => 0x10,
        5 => 0x08,
        6 => 0x04,
        7 => 0x02,
        8 => 0x01,
        _ => return None,
    };
    let full = value.to_be_bytes();
    let start = MAX_VINT_BYTES.checked_sub(len)?;
    let slice = full.get(start..)?;
    let (&lead, rest) = slice.split_first()?;
    out.push(lead | marker);
    out.extend_from_slice(rest);
    Some(())
}

#[cfg(test)]
#[expect(
    clippy::arithmetic_side_effects,
    reason = "Test fixtures and assertions construct and inspect known byte layouts"
)]
mod tests {
    use super::*;

    /// `CodecPrivate` element ID used in test fixtures.
    const ID_CODEC_PRIVATE: u32 = 0x63A2;
    /// `PixelWidth` element ID used in test fixtures.
    const ID_PIXEL_WIDTH: u32 = 0xB0;
    /// `PixelHeight` element ID used in test fixtures.
    const ID_PIXEL_HEIGHT: u32 = 0xBA;
    /// `FlagLacing` element ID used in test fixtures.
    const ID_FLAG_LACING: u32 = 0x9C;
    /// `BlockGroup` element ID used in test fixtures.
    const ID_BLOCK_GROUP: u32 = 0xA0;
    /// `Block` element ID used in test fixtures.
    const ID_BLOCK: u32 = 0xA1;
    /// `ContentCompAlgo` element ID used in test fixtures.
    const ID_CONTENT_COMP_ALGO: u32 = 0x4254;
    /// `ContentEncAlgo` element ID used in test fixtures.
    const ID_CONTENT_ENC_ALGO: u32 = 0x47E1;

    /// Build a raw EBML element from `id` and `payload`.
    fn elem(id: u32, payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        push_bytes_element(&mut out, id, payload).unwrap();
        out
    }

    /// Encode a minimal big-endian unsigned integer payload.
    fn uint_bytes(value: u64) -> Vec<u8> {
        let bytes = value.to_be_bytes();
        let first = bytes.iter().position(|&b| b != 0).unwrap_or(7);
        bytes[first..].to_vec()
    }

    /// Build a `TrackEntry` payload with `TrackNumber`, `TrackType`, `CodecID`, optional
    /// `CodecPrivate`, `Video` dimensions and any extra raw child elements.
    fn make_track_entry(
        number: u32,
        track_type: u64,
        codec_id: &[u8],
        codec_private: Option<&[u8]>,
        extra: &[u8],
    ) -> Vec<u8> {
        let mut payload = Vec::new();
        payload.extend_from_slice(&elem(ID_TRACK_NUMBER, &uint_bytes(u64::from(number))));
        payload.extend_from_slice(&elem(ID_TRACK_TYPE, &uint_bytes(track_type)));
        payload.extend_from_slice(&elem(ID_FLAG_LACING, &[1]));
        payload.extend_from_slice(&elem(ID_CODEC_ID, codec_id));
        if let Some(private) = codec_private {
            payload.extend_from_slice(&elem(ID_CODEC_PRIVATE, private));
        }
        let mut video = Vec::new();
        video.extend_from_slice(&elem(ID_PIXEL_WIDTH, &uint_bytes(1920)));
        video.extend_from_slice(&elem(ID_PIXEL_HEIGHT, &uint_bytes(1080)));
        payload.extend_from_slice(&elem(ID_VIDEO, &video));
        payload.extend_from_slice(extra);
        payload
    }

    /// Build one `SimpleBlock` element with track number VINT, relative timecode, flags and sample.
    fn make_simple_block(
        track_number: u32,
        rel_timecode: i16,
        flags: u8,
        sample: &[u8],
    ) -> Vec<u8> {
        let mut payload = Vec::new();
        push_vint(&mut payload, u64::from(track_number)).unwrap();
        payload.extend_from_slice(&rel_timecode.to_be_bytes());
        payload.push(flags);
        payload.extend_from_slice(sample);
        elem(ID_SIMPLE_BLOCK, &payload)
    }

    /// Build a finite `Cluster` element with the given `timestamp` and child bytes.
    fn make_cluster(timestamp: u64, children: &[u8]) -> Vec<u8> {
        let mut body = elem(ID_TIMESTAMP, &uint_bytes(timestamp));
        body.extend_from_slice(children);
        elem(ID_CLUSTER, &body)
    }

    /// Build an unknown-size `Cluster` (`0x01FFFFFFFFFFFFFF`) with the given `timestamp` and child bytes.
    fn make_unknown_size_cluster(timestamp: u64, children: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        push_id(&mut out, ID_CLUSTER);
        out.extend_from_slice(&[0x01, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF, 0xFF]);
        out.extend_from_slice(&elem(ID_TIMESTAMP, &uint_bytes(timestamp)));
        out.extend_from_slice(children);
        out
    }

    /// Parse all sequential known-size EBML elements from `slice` into `(id, payload)` pairs.
    fn parse_children(slice: &[u8]) -> Vec<(u32, &[u8])> {
        let mut out = Vec::new();
        let mut pos = 0;
        while pos < slice.len() {
            let (id, payload, next) = read_known_element(slice, pos).expect("valid EBML child");
            out.push((id, payload));
            pos = next;
        }
        assert_eq!(pos, slice.len());
        out
    }

    /// Independently inspect a generated Matroska clip and verify its exact structure and values.
    fn assert_valid_clip(
        bytes: &[u8],
        expected_track: &[u8],
        expected_number: u32,
        expected_sample: &[u8],
    ) {
        let top = parse_children(bytes);
        assert_eq!(top.len(), 2, "expected EBML header and Segment");
        assert_eq!(top[0].0, ID_EBML);
        assert_eq!(top[1].0, ID_SEGMENT);

        let ebml_children = parse_children(top[0].1);
        assert_eq!(ebml_children.len(), 7);
        assert_eq!(ebml_children[0], (ID_EBML_VERSION, &[1][..]));
        assert_eq!(ebml_children[1], (ID_EBML_READ_VERSION, &[1][..]));
        assert_eq!(ebml_children[2], (ID_EBML_MAX_ID_LENGTH, &[4][..]));
        assert_eq!(ebml_children[3], (ID_EBML_MAX_SIZE_LENGTH, &[8][..]));
        assert_eq!(ebml_children[4], (ID_DOC_TYPE, b"matroska".as_slice()));
        assert_eq!(ebml_children[5], (ID_DOC_TYPE_VERSION, &[4][..]));
        assert_eq!(ebml_children[6], (ID_DOC_TYPE_READ_VERSION, &[2][..]));

        let seg_children = parse_children(top[1].1);
        assert_eq!(seg_children.len(), 3, "expected Info, Tracks and Cluster");
        assert_eq!(seg_children[0].0, ID_INFO);
        assert_eq!(seg_children[1].0, ID_TRACKS);
        assert_eq!(seg_children[2].0, ID_CLUSTER);

        let info_children = parse_children(seg_children[0].1);
        assert_eq!(info_children[0].0, ID_TIMESTAMP_SCALE);
        assert_eq!(read_uint(info_children[0].1), Some(1_000_000));
        assert_eq!(info_children[1], (ID_MUXING_APP, b"yaai.os".as_slice()));
        assert_eq!(info_children[2], (ID_WRITING_APP, b"yaai.os".as_slice()));

        let tracks_children = parse_children(seg_children[1].1);
        assert_eq!(tracks_children.len(), 1);
        assert_eq!(tracks_children[0].0, ID_TRACK_ENTRY);
        assert_eq!(
            tracks_children[0].1, expected_track,
            "TrackEntry payload must be preserved verbatim"
        );

        let cluster_children = parse_children(seg_children[2].1);
        assert_eq!(cluster_children.len(), 2);
        assert_eq!(cluster_children[0].0, ID_TIMESTAMP);
        assert_eq!(
            read_uint(cluster_children[0].1),
            Some(0),
            "Cluster timestamp must be rebased to 0"
        );
        assert_eq!(cluster_children[1].0, ID_SIMPLE_BLOCK);

        let block = cluster_children[1].1;
        let (ElementSize::Known(track_num), num_len) = read_vint_size(block).unwrap() else {
            panic!("SimpleBlock track number must be known VINT");
        };
        assert_eq!(track_num, u64::from(expected_number));
        assert_eq!(
            &block[num_len..num_len + 2],
            &[0x00, 0x00],
            "SimpleBlock relative timestamp must be rebased to 0"
        );
        assert_eq!(
            block[num_len + 2],
            SIMPLE_BLOCK_KEYFRAME_MASK,
            "SimpleBlock flags must carry only keyframe bit"
        );
        assert_eq!(
            &block[num_len + 3..],
            expected_sample,
            "SimpleBlock sample bytes must be preserved verbatim"
        );
    }

    /// Codec case exercised by the valid clip test.
    struct CodecCase<'a> {
        /// Matroska `CodecID` bytes.
        codec_id: &'a [u8],
        /// Optional `CodecPrivate` payload.
        codec_private: Option<&'a [u8]>,
        /// Track number written into both `TrackEntry` and `SimpleBlock`.
        number: u32,
    }

    /// spec: docs/specs/player.spec.md#matroska-sync-sample
    #[test]
    fn builds_valid_clip_for_avc_hevc_and_vp9_preserving_exact_bytes() {
        let avc_private = [
            0x01, 0x64, 0x00, 0x28, 0xFF, 0xE1, 0x00, 0x04, 0x67, 0x64, 0x00, 0x28,
        ];
        let hevc_private = [
            0x01, 0x01, 0x60, 0x00, 0x00, 0x03, 0x00, 0x90, 0x00, 0x00, 0x00, 0x00,
        ];
        let sample = [
            0x00, 0x00, 0x00, 0x05, 0x65, 0x88, 0x84, 0x21, 0xA0, 0xDE, 0xAD, 0xBE, 0xEF,
        ];

        let cases = [
            CodecCase {
                codec_id: b"V_MPEG4/ISO/AVC",
                codec_private: Some(&avc_private),
                number: 1,
            },
            CodecCase {
                codec_id: b"V_MPEGH/ISO/HEVC",
                codec_private: Some(&hevc_private),
                number: 2,
            },
            CodecCase {
                codec_id: b"V_VP9",
                codec_private: None,
                number: 127,
            },
            CodecCase {
                codec_id: b"V_VP9",
                codec_private: None,
                number: 16_383,
            },
        ];

        for case in cases {
            let track = make_track_entry(
                case.number,
                TRACK_TYPE_VIDEO,
                case.codec_id,
                case.codec_private,
                &[],
            );
            let block = make_simple_block(case.number, -42, SIMPLE_BLOCK_KEYFRAME_MASK, &sample);
            let cluster = make_cluster(98_765, &block);

            let produced = clip(&track, case.number, &cluster).expect("valid video clip");
            assert_valid_clip(&produced, &track, case.number, &sample);
        }
    }

    /// spec: docs/specs/player.spec.md#matroska-sync-sample
    #[test]
    fn skips_mixed_tracks_block_groups_and_non_key_blocks_before_first_sync_sample() {
        let track = make_track_entry(
            3,
            TRACK_TYPE_VIDEO,
            b"V_MPEGH/ISO/HEVC",
            Some(&[0x01, 0x02]),
            &[],
        );
        let wanted = [0x11, 0x22, 0x33, 0x44, 0x55];
        let later = [0x99, 0x88, 0x77];

        let mut children = Vec::new();
        // Laced audio block on track 2.
        children.extend_from_slice(&make_simple_block(2, 0, 0x82, &[0xAA, 0xBB]));
        // Subtitle BlockGroup on track 4.
        let subtitle_block = elem(ID_BLOCK, &[0x84, 0x00, 0x00, 0x00, b'h', b'i']);
        children.extend_from_slice(&elem(ID_BLOCK_GROUP, &subtitle_block));
        // Non-keyframe video block on track 3.
        children.extend_from_slice(&make_simple_block(3, 10, 0x00, &[0xCC, 0xDD]));
        // Invisible keyframe video block on track 3 (decode-only).
        children.extend_from_slice(&make_simple_block(3, 20, 0x88, &[0xEE, 0xFF]));
        // First eligible sync block on track 3.
        children.extend_from_slice(&make_simple_block(3, 33, 0x81, &wanted));
        // Second sync block on track 3 must not be selected.
        children.extend_from_slice(&make_simple_block(3, 66, 0x80, &later));

        let cluster = make_cluster(12_345, &children);
        let produced = clip(&track, 3, &cluster).expect("first eligible sync block selected");
        assert_valid_clip(&produced, &track, 3, &wanted);
    }

    /// spec: docs/specs/player.spec.md#matroska-sync-sample
    #[test]
    fn accepts_cluster_truncated_after_first_complete_eligible_block() {
        let track = make_track_entry(1, TRACK_TYPE_VIDEO, b"V_MPEG4/ISO/AVC", Some(&[0x01]), &[]);
        let wanted = [0x42, 0x43, 0x44, 0x45];

        let mut children = Vec::new();
        children.extend_from_slice(&make_simple_block(1, 0, 0x80, &wanted));
        children.extend_from_slice(&make_simple_block(1, 40, 0x00, &[0x7F; 200]));
        let full_cluster = make_cluster(5_000, &children);

        // Truncate midway through the second SimpleBlock.
        let prefix = &full_cluster[..full_cluster.len() - 150];
        let produced = clip(&track, 1, prefix).expect("truncated tail after first sync block");
        assert_valid_clip(&produced, &track, 1, &wanted);
    }

    /// spec: docs/specs/player.spec.md#matroska-sync-sample
    #[test]
    fn accepts_unknown_size_cluster_and_stops_at_next_top_level_element() {
        let track = make_track_entry(1, TRACK_TYPE_VIDEO, b"V_VP9", None, &[]);
        let wanted = [0x82, 0x49, 0x83, 0x42];

        let ok_cluster = make_unknown_size_cluster(777, &make_simple_block(1, 5, 0x80, &wanted));
        let produced = clip(&track, 1, &ok_cluster).expect("unknown-size cluster with sync block");
        assert_valid_clip(&produced, &track, 1, &wanted);

        // First cluster has no video sync block; second cluster does, but must not be entered.
        let mut two_clusters =
            make_unknown_size_cluster(777, &make_simple_block(2, 0, 0x80, &[0xAA]));
        two_clusters.extend_from_slice(&make_cluster(
            1_000,
            &make_simple_block(1, 0, 0x80, &wanted),
        ));
        assert_eq!(clip(&track, 1, &two_clusters), None);
    }

    /// spec: docs/specs/player.spec.md#matroska-sync-sample
    #[test]
    fn stops_at_known_cluster_end_without_crossing_into_next_cluster() {
        let track = make_track_entry(1, TRACK_TYPE_VIDEO, b"V_VP9", None, &[]);
        let mut two_clusters = make_cluster(1_000, &make_simple_block(1, 0, 0x00, &[0x01]));
        two_clusters.extend_from_slice(&make_cluster(
            2_000,
            &make_simple_block(1, 0, 0x80, &[0x02]),
        ));
        assert_eq!(clip(&track, 1, &two_clusters), None);
    }

    /// spec: docs/specs/player.spec.md#matroska-sync-sample
    #[test]
    fn allows_header_stripping_compression_and_rejects_encrypted_tracks() {
        let compression = elem(ID_CONTENT_COMPRESSION, &elem(ID_CONTENT_COMP_ALGO, &[3]));
        let compressed_encoding = elem(
            ID_CONTENT_ENCODINGS,
            &elem(ID_CONTENT_ENCODING, &compression),
        );
        let compressed_track = make_track_entry(
            1,
            TRACK_TYPE_VIDEO,
            b"V_MPEG4/ISO/AVC",
            Some(&[1]),
            &compressed_encoding,
        );
        let cluster = make_cluster(0, &make_simple_block(1, 0, 0x80, &[0x65, 0x01]));
        let produced =
            clip(&compressed_track, 1, &cluster).expect("clear compressed track allowed");
        assert_valid_clip(&produced, &compressed_track, 1, &[0x65, 0x01]);

        // Rejected: ContentEncryption element inside ContentEncoding.
        let encryption = elem(ID_CONTENT_ENCRYPTION, &elem(ID_CONTENT_ENC_ALGO, &[5]));
        let encrypted_encodings = elem(
            ID_CONTENT_ENCODINGS,
            &elem(ID_CONTENT_ENCODING, &encryption),
        );
        let encrypted_track = make_track_entry(
            1,
            TRACK_TYPE_VIDEO,
            b"V_MPEG4/ISO/AVC",
            Some(&[1]),
            &encrypted_encodings,
        );
        assert_eq!(clip(&encrypted_track, 1, &cluster), None);

        // Rejected: ContentEncodingType = 1 (encryption) even without ContentEncryption child.
        let enc_type = elem(ID_CONTENT_ENCODING_TYPE, &[1]);
        let enc_type_encodings = elem(ID_CONTENT_ENCODINGS, &elem(ID_CONTENT_ENCODING, &enc_type));
        let enc_type_track = make_track_entry(
            1,
            TRACK_TYPE_VIDEO,
            b"V_MPEG4/ISO/AVC",
            Some(&[1]),
            &enc_type_encodings,
        );
        assert_eq!(clip(&enc_type_track, 1, &cluster), None);

        // Rejected: empty ContentEncodings element.
        let empty_encodings = elem(ID_CONTENT_ENCODINGS, &[]);
        let empty_enc_track = make_track_entry(
            1,
            TRACK_TYPE_VIDEO,
            b"V_MPEG4/ISO/AVC",
            Some(&[1]),
            &empty_encodings,
        );
        assert_eq!(clip(&empty_enc_track, 1, &cluster), None);
    }

    /// spec: docs/specs/player.spec.md#matroska-sync-sample
    #[test]
    fn rejects_non_video_mismatched_number_wrapped_entry_and_missing_fields() {
        let cluster = make_cluster(0, &make_simple_block(1, 0, 0x80, &[0x10, 0x20]));

        // Audio track type.
        let audio = make_track_entry(1, 2, b"A_AAC", None, &[]);
        assert_eq!(clip(&audio, 1, &cluster), None);

        // Subtitle track type.
        let sub = make_track_entry(1, 17, b"S_TEXT/ASS", None, &[]);
        assert_eq!(clip(&sub, 1, &cluster), None);

        // Video track type but non-video CodecID.
        let bad_codec = make_track_entry(1, TRACK_TYPE_VIDEO, b"A_OPUS", None, &[]);
        assert_eq!(clip(&bad_codec, 1, &cluster), None);

        // Mismatched track number.
        let track = make_track_entry(2, TRACK_TYPE_VIDEO, b"V_VP9", None, &[]);
        assert_eq!(clip(&track, 1, &cluster), None);
        assert_eq!(clip(&track, 0, &cluster), None);

        // Wrapped in TrackEntry (0xAE) element header instead of raw payload.
        let wrapped = elem(
            ID_TRACK_ENTRY,
            &make_track_entry(1, TRACK_TYPE_VIDEO, b"V_VP9", None, &[]),
        );
        assert_eq!(clip(&wrapped, 1, &cluster), None);

        // TrackEntry carrying an Audio master element.
        let with_audio =
            make_track_entry(1, TRACK_TYPE_VIDEO, b"V_VP9", None, &elem(ID_AUDIO, &[]));
        assert_eq!(clip(&with_audio, 1, &cluster), None);

        // Missing CodecID.
        let mut missing_codec = elem(ID_TRACK_NUMBER, &[1]);
        missing_codec.extend_from_slice(&elem(ID_TRACK_TYPE, &[1]));
        assert_eq!(clip(&missing_codec, 1, &cluster), None);

        // Duplicate TrackNumber.
        let dup_num = make_track_entry(
            1,
            TRACK_TYPE_VIDEO,
            b"V_VP9",
            None,
            &elem(ID_TRACK_NUMBER, &[1]),
        );
        assert_eq!(clip(&dup_num, 1, &cluster), None);
    }

    /// spec: docs/specs/player.spec.md#matroska-sync-sample
    #[test]
    fn rejects_lacing_non_sync_empty_sample_and_truncated_target_block() {
        let track = make_track_entry(1, TRACK_TYPE_VIDEO, b"V_VP9", None, &[]);

        // All three lacing modes (Xiph 0x02, Fixed-size 0x04, EBML 0x06) must be rejected.
        for lacing in [0x02_u8, 0x04, 0x06] {
            let block = make_simple_block(1, 0, SIMPLE_BLOCK_KEYFRAME_MASK | lacing, &[0x01, 0x02]);
            assert_eq!(clip(&track, 1, &make_cluster(0, &block)), None);
        }

        // Non-keyframe only.
        let non_key = make_simple_block(1, 0, 0x00, &[0x01, 0x02]);
        assert_eq!(clip(&track, 1, &make_cluster(0, &non_key)), None);

        // Empty sample payload.
        let empty_sample = make_simple_block(1, 0, SIMPLE_BLOCK_KEYFRAME_MASK, &[]);
        assert_eq!(clip(&track, 1, &make_cluster(0, &empty_sample)), None);

        // Truncated inside the only eligible SimpleBlock.
        let full = make_cluster(0, &make_simple_block(1, 0, 0x80, &[0xAA; 32]));
        assert_eq!(clip(&track, 1, &full[..full.len() - 1]), None);
    }

    /// spec: docs/specs/player.spec.md#matroska-sync-sample
    #[test]
    fn rejects_malformed_ebml_invalid_bounds_and_oversized_inputs() {
        let track = make_track_entry(1, TRACK_TYPE_VIDEO, b"V_VP9", None, &[]);
        let valid_cluster = make_cluster(0, &make_simple_block(1, 0, 0x80, &[0x01]));

        // Cluster not starting at Cluster ID.
        assert_eq!(clip(&track, 1, &elem(ID_INFO, &[])), None);

        // Truncated track entry child.
        let mut bad_track = track.clone();
        bad_track.extend_from_slice(&[0x63, 0xA2, 0x85, 0x01, 0x02]);
        assert_eq!(clip(&bad_track, 1, &valid_cluster), None);

        // Unknown-size child inside TrackEntry.
        let mut unknown_child_track = track.clone();
        unknown_child_track.extend_from_slice(&[0xE0, 0xFF]);
        assert_eq!(clip(&unknown_child_track, 1, &valid_cluster), None);

        // Child SimpleBlock size exceeds known Cluster size.
        let mut invalid_bounds_cluster = Vec::new();
        push_id(&mut invalid_bounds_cluster, ID_CLUSTER);
        invalid_bounds_cluster.push(0x84); // cluster size = 4
        invalid_bounds_cluster.extend_from_slice(&[0xA3, 0x88, 0x81, 0x00, 0x00, 0x80, 1, 2, 3, 4]);
        assert_eq!(clip(&track, 1, &invalid_bounds_cluster), None);

        // Oversized inputs rejected before parsing.
        let huge_track = vec![0_u8; MAX_TRACK_BYTES + 1];
        assert_eq!(clip(&huge_track, 1, &valid_cluster), None);
        let huge_cluster = vec![0_u8; MAX_CLUSTER_BYTES + 1];
        assert_eq!(clip(&track, 1, &huge_cluster), None);
        assert_eq!(clip(&[], 1, &valid_cluster), None);
        assert_eq!(clip(&track, 1, &[]), None);

        // Non-shortest Element ID (0x407E encodes 0x7E which fits in 1 byte) rejected.
        let mut non_shortest_track = track.clone();
        non_shortest_track.extend_from_slice(&[0x40, 0x7E, 0x80]);
        assert_eq!(clip(&non_shortest_track, 1, &valid_cluster), None);

        // Oversized Cluster Timestamp (> 8 bytes) rejected.
        let bad_ts_cluster = elem(
            ID_CLUSTER,
            &[
                elem(ID_TIMESTAMP, &[0; 9]),
                make_simple_block(1, 0, 0x80, &[0x01]),
            ]
            .concat(),
        );
        assert_eq!(clip(&track, 1, &bad_ts_cluster), None);

        // Malformed SimpleBlock headers (track 0, all-ones VINT, truncated header) rejected.
        for bad_block_payload in [
            &[0x80, 0x00, 0x00, 0x80, 1][..],
            &[0xFF, 0, 0, 0x80, 1],
            &[0x81, 0],
        ] {
            let bad_cluster = make_cluster(0, &elem(ID_SIMPLE_BLOCK, bad_block_payload));
            assert_eq!(clip(&track, 1, &bad_cluster), None);
        }
    }

    /// spec: docs/specs/player.spec.md#matroska-sync-sample
    #[test]
    fn accepts_trailing_nul_padded_codec_id_and_non_shortest_cluster_size() {
        let track = make_track_entry(1, TRACK_TYPE_VIDEO, b"V_VP9\0\0", None, &[]);
        let block = make_simple_block(1, 0, 0x80, &[0xDE, 0xAD]);
        let ts = elem(ID_TIMESTAMP, &[0x01, 0x00]);
        let body_len = ts.len() + block.len();

        // Encode Cluster size in an 8-byte non-shortest EBML VINT, as mkvmerge/ffmpeg do.
        let mut cluster = Vec::new();
        push_id(&mut cluster, ID_CLUSTER);
        let mut size_bytes = (body_len as u64).to_be_bytes();
        size_bytes[0] |= 0x01;
        cluster.extend_from_slice(&size_bytes);
        cluster.extend_from_slice(&ts);
        cluster.extend_from_slice(&block);

        let produced = clip(&track, 1, &cluster).expect("padded CodecID and 8-byte Cluster size");
        assert_valid_clip(&produced, &track, 1, &[0xDE, 0xAD]);
    }

    /// Pin the exact wire bytes of a minimal Matroska clip independently of internal helpers.
    /// spec: docs/specs/player.spec.md#matroska-sync-sample
    #[test]
    fn emits_exact_rfc9559_matroska_wire_bytes() {
        // Minimal VP9 TrackEntry payload: TrackNumber=1, TrackType=1, CodecID="V_VP9".
        let track: [u8; 13] = [
            0xD7, 0x81, 0x01, // TrackNumber = 1
            0x83, 0x81, 0x01, // TrackType = 1 (video)
            0x86, 0x85, b'V', b'_', b'V', b'P', b'9', // CodecID = "V_VP9"
        ];
        // Input Cluster: Timestamp = 0x1234, SimpleBlock track=1, rel_ts=+250 (0x00FA), flags=0x80, sample=[0xAB, 0xCD].
        let cluster: [u8; 17] = [
            0x1F, 0x43, 0xB6, 0x75, 0x8C, // Cluster (size = 12)
            0xE7, 0x82, 0x12, 0x34, // Timestamp = 4660
            0xA3, 0x86, // SimpleBlock (size = 6)
            0x81, 0x00, 0xFA, 0x80, 0xAB, 0xCD,
        ];

        let produced = clip(&track, 1, &cluster).expect("minimal VP9 clip");

        let expected: Vec<u8> = [
            // EBML Header (40 bytes): ID 0x1A45DFA3, size 35 (0xA3)
            &[
                0x1A, 0x45, 0xDF, 0xA3, 0xA3, //
                0x42, 0x86, 0x81, 0x01, // EBMLVersion = 1
                0x42, 0xF7, 0x81, 0x01, // EBMLReadVersion = 1
                0x42, 0xF2, 0x81, 0x04, // EBMLMaxIDLength = 4
                0x42, 0xF3, 0x81, 0x08, // EBMLMaxSizeLength = 8
                0x42, 0x82, 0x88, b'm', b'a', b't', b'r', b'o', b's', b'k', b'a', // DocType
                0x42, 0x87, 0x81, 0x04, // DocTypeVersion = 4
                0x42, 0x85, 0x81, 0x02, // DocTypeReadVersion = 2
            ][..],
            // Segment: ID 0x18538067, size 68 (0xC4 = 0x80 | 0x44)
            // Info (32) + Tracks (20) + Cluster (16) = 68 bytes.
            &[0x18, 0x53, 0x80, 0x67, 0xC4][..],
            // Info (32 bytes): ID 0x1549A966, size 27 (0x9B)
            &[
                0x15, 0x49, 0xA9, 0x66, 0x9B, //
                0x2A, 0xD7, 0xB1, 0x83, 0x0F, 0x42, 0x40, // TimestampScale = 1_000_000 ns
                0x4D, 0x80, 0x87, b'y', b'a', b'a', b'i', b'.', b'o', b's', // MuxingApp
                0x57, 0x41, 0x87, b'y', b'a', b'a', b'i', b'.', b'o', b's', // WritingApp
            ][..],
            // Tracks (20 bytes): ID 0x1654AE6B, size 15 (0x8F)
            &[0x16, 0x54, 0xAE, 0x6B, 0x8F][..],
            // TrackEntry (15 bytes): ID 0xAE, size 13 (0x8D) + original track bytes
            &[0xAE, 0x8D][..],
            &track[..],
            // Cluster (16 bytes): ID 0x1F43B675, size 11 (0x8B)
            &[
                0x1F, 0x43, 0xB6, 0x75, 0x8B, //
                0xE7, 0x81, 0x00, // Timestamp = 0
                0xA3, 0x86, // SimpleBlock (size = 6)
                0x81, 0x00, 0x00, 0x80, 0xAB, 0xCD, // track=1, rel_ts=0, keyframe, sample
            ][..],
        ]
        .concat();

        assert_eq!(produced, expected);
    }
}
