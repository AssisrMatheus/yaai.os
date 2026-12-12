//! Server-converted HLS alternatives on the chosen Plex server, and stopping their sessions.
// spec: docs/specs/plex-source.spec.md#server-alternatives

use std::fmt::Write as _;

use super::{AUDIO_STREAM, PlexServerClient, SUBTITLE_STREAM, VIDEO_STREAM};
use crate::transport::Transport;
use crate::wire::{self, DecisionEnvelope, DecisionStream, Metadata, Stream};
use crate::{ItemKey, PlexError};

/// Universal transcoder decision route.
const DECISION: &str = "/video/:/transcode/universal/decision";
/// Universal transcoder HLS playlist route.
const START: &str = "/video/:/transcode/universal/start.m3u8";
/// Universal transcoder session stop route.
const STOP: &str = "/video/:/transcode/universal/stop";
/// Header and query name that ties requests to one playback session.
const SESSION_HEADER: &str = "X-Plex-Session-Identifier";
/// Identity header whose value the transcoder profile replaces.
const PLATFORM_HEADER: &str = "X-Plex-Platform";
/// Platform whose base profile the explicit transcode target extends, as Moonfin sends.
const PROFILE_PLATFORM: &str = "Generic";
/// Video codec of a converted video stream.
const CONVERTED_VIDEO: &str = "h264";
/// Audio codec of a converted audio stream.
const CONVERTED_AUDIO: &str = "aac";
/// Longest accepted codec name.
const MAX_CODEC_CHARS: usize = 32;

/// Server processing requested for one alternative, in fallback order.
// spec: docs/specs/plex-source.spec.md#server-alternatives
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    /// Copy the original video and audio into new segments.
    Remux,
    /// Copy the video and convert the audio to AAC.
    ConvertAudio,
    /// Last resort: convert the video to H.264 and the audio to AAC.
    ConvertVideo,
}

impl Delivery {
    /// Whether the original video is copied.
    const fn copies_video(self) -> bool {
        !matches!(self, Self::ConvertVideo)
    }

    /// Whether the original audio is copied.
    const fn copies_audio(self) -> bool {
        matches!(self, Self::Remux)
    }
}

/// Plex file identity shared by fresh metadata and a transcoder decision.
// spec: docs/specs/plex-source.spec.md#server-alternatives-for-a-selected-file
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PartId(std::num::NonZeroU64);

impl PartId {
    /// The decision can echo the metadata integer as its exact decimal representation.
    fn matches(self, value: Option<&serde_json::Value>) -> bool {
        value.is_some_and(|v| {
            v.as_u64() == Some(self.0.get()) || v.as_str().is_some_and(|s| s == self.0.to_string())
        })
    }

    /// Reject absent, malformed or unset identifiers before comparing files.
    fn parse(value: Option<&serde_json::Value>) -> Result<Self, PlexError> {
        value
            .and_then(serde_json::Value::as_u64)
            .and_then(std::num::NonZeroU64::new)
            .map(Self)
            .ok_or(PlexError::NoAlternative)
    }
}

/// The part direct playback chooses, as the alternative needs it.
#[derive(Debug)]
struct Source {
    /// Position before filtering or deduplicating the metadata.
    media_index: usize,
    /// Part the decision must identify for a file-specific request.
    part_id: Option<PartId>,
    /// Original video codec, when named safely.
    video: Option<String>,
    /// Original audio codecs in provider order without repeats.
    audio: Vec<String>,
    /// Whether the part has any audio track, so a decision may not drop audio.
    has_audio: bool,
}

/// Accept only a hyphenated hexadecimal UUID, `8-4-4-4-12`.
// spec: docs/specs/plex-source.spec.md#server-alternatives
fn valid_uuid(value: &str) -> bool {
    value.len() == 36
        && value.bytes().enumerate().all(|(at, byte)| match at {
            8 | 13 | 18 | 23 => byte == b'-',
            _ => byte.is_ascii_hexdigit(),
        })
}

/// A lowercase codec name safe inside a profile directive, or `None`.
fn codec_name(raw: &str) -> Option<String> {
    let name = raw.to_ascii_lowercase();
    let safe = !name.is_empty()
        && name.len() <= MAX_CODEC_CHARS
        && name
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'_' | b'-'));
    safe.then_some(name)
}

/// Appends `value` percent-encoded, keeping only unreserved bytes; a space becomes `%20`, never `+`.
// spec: docs/specs/plex-source.spec.md#server-alternatives
fn encode(value: &str, out: &mut String) {
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~') {
            out.push(char::from(byte));
        } else {
            // * Writing to a String cannot fail.
            let _ = write!(out, "%{byte:02X}");
        }
    }
}

/// Whether one delivered stream is copied, or converted to `target`, as requested.
fn delivered(stream: &DecisionStream, copy: bool, target: &str) -> bool {
    match stream.decision.as_deref() {
        Some("copy") => copy,
        Some("transcode") => {
            !copy
                && stream
                    .codec
                    .as_deref()
                    .is_some_and(|codec| codec.eq_ignore_ascii_case(target))
        }
        _ => false,
    }
}

/// Accept a decision only when it delivers exactly what `delivery` asked for, without subtitles.
// spec: docs/specs/plex-source.spec.md#server-alternatives
fn accept(
    reply: &DecisionEnvelope,
    item: &ItemKey,
    delivery: Delivery,
    source: &Source,
) -> Result<(), PlexError> {
    if !matches!(reply.container.code, Some(1000 | 1001)) {
        return Err(PlexError::NoAlternative);
    }
    let row = reply
        .container
        .metadata
        .first()
        .filter(|row| row.rating_key.as_deref() == Some(item.as_str()))
        .ok_or(PlexError::NoAlternative)?;
    let part = row
        .media
        .first()
        .and_then(|media| media.parts.first())
        .filter(|part| part.decision.as_deref() == Some("transcode"))
        .ok_or(PlexError::NoAlternative)?;
    if let Some(id) = source.part_id
        && !id.matches(part.id.as_ref())
    {
        return Err(PlexError::NoAlternative);
    }
    let (mut video, mut audio) = (false, false);
    for stream in &part.streams {
        // * INV-PLAYBACK-001: only an explicit ignore excludes a listed subtitle from the video.
        let expected = match stream.kind {
            SUBTITLE_STREAM => stream.decision.as_deref() == Some("ignore"),
            VIDEO_STREAM => {
                video = true;
                delivered(stream, delivery.copies_video(), CONVERTED_VIDEO)
            }
            AUDIO_STREAM => {
                audio = true;
                delivered(stream, delivery.copies_audio(), CONVERTED_AUDIO)
            }
            _ => false,
        };
        if !expected {
            return Err(PlexError::NoAlternative);
        }
    }
    if !video || audio != source.has_audio {
        return Err(PlexError::NoAlternative);
    }
    Ok(())
}

impl<T: Transport> PlexServerClient<T> {
    /// Asks the server for an HLS alternative of `item`'s direct part under `session`, and returns the
    /// token-free playlist address once its decision matches `delivery`.
    ///
    /// The player attaches the server token header separately. A rejected decision stops `session`.
    ///
    /// # Errors
    ///
    /// Returns [`PlexError::InvalidInput`] for a session that is not a hyphenated UUID,
    /// [`PlexError::NoAlternative`] when the direct part is not the first media part or the decision differs,
    /// or another [`PlexError`] when a request fails or answers malformed.
    // spec: docs/specs/plex-source.spec.md#server-alternatives
    pub fn alternative(
        &self,
        item: &ItemKey,
        session: &str,
        delivery: Delivery,
    ) -> Result<String, PlexError> {
        self.negotiate(item, session, delivery, None)
    }

    /// Requests an HLS alternative for the exact direct playback URL in `file`.
    /// Returns the token-free playlist address and stops the session on a rejected decision.
    ///
    /// # Errors
    ///
    /// Returns [`PlexError::NoAlternative`] if fresh metadata or the decision cannot identify
    /// the file. Other failures are the same as for [`Self::alternative`].
    // spec: docs/specs/plex-source.spec.md#server-alternatives-for-a-selected-file
    pub fn alternative_for_file(
        &self,
        item: &ItemKey,
        session: &str,
        delivery: Delivery,
        file: &str,
    ) -> Result<String, PlexError> {
        self.negotiate(item, session, delivery, Some(file))
    }

    /// Negotiate one session for the selected file or the first media row.
    // spec: docs/specs/plex-source.spec.md#server-alternatives
    fn negotiate(
        &self,
        item: &ItemKey,
        session: &str,
        delivery: Delivery,
        file: Option<&str>,
    ) -> Result<String, PlexError> {
        if !valid_uuid(session) {
            return Err(PlexError::InvalidInput("session"));
        }
        let source = self.first_part(item, file)?;
        let query = self.alternative_query(item, session, delivery, &source)?;
        let mut decision = self.request(DECISION)?;
        decision.url.set_query(Some(&query));
        for (name, value) in &mut decision.headers {
            if *name == PLATFORM_HEADER {
                PROFILE_PLATFORM.clone_into(value);
            }
        }
        decision.headers.push((SESSION_HEADER, session.to_owned()));
        let outcome = wire::send_json::<_, DecisionEnvelope>(&self.transport, &decision)
            .and_then(|reply| accept(&reply, item, delivery, &source));
        if let Err(error) = outcome {
            // * The decision may have opened the session; the original failure is what the caller needs.
            let _ = self.stop_encoding(session);
            return Err(error);
        }
        let mut start = self
            .base
            .join(START)
            .map_err(|_| PlexError::InvalidInput("path"))?;
        start.set_query(Some(&query));
        Ok(start.into())
    }

    /// Stops the server's conversion for one exact alternative session. Discard the bounded response without decoding it.
    ///
    /// # Errors
    ///
    /// Returns [`PlexError::InvalidInput`] for a session that is not a hyphenated UUID, or another
    /// [`PlexError`] when the server rejects the stop.
    // spec: docs/specs/plex-source.spec.md#server-alternatives
    pub fn stop_encoding(&self, session: &str) -> Result<(), PlexError> {
        if !valid_uuid(session) {
            return Err(PlexError::InvalidInput("session"));
        }
        let mut request = self.request(STOP)?;
        // * Only the URL mutation is needed.
        let _ = request
            .url
            .query_pairs_mut()
            .append_pair("session", session);
        // * The stop's body carries nothing the caller needs.
        let _ = wire::send(&self.transport, &request)?;
        Ok(())
    }

    /// Resolve the safe first part of the requested version against the current media order.
    // spec: docs/specs/plex-source.spec.md#server-alternatives-for-a-selected-file
    fn first_part(&self, item: &ItemKey, file: Option<&str>) -> Result<Source, PlexError> {
        let container =
            self.container(&self.request(&format!("/library/metadata/{}", item.as_str()))?)?;
        let Some(row) = container.metadata.into_iter().next() else {
            return Err(PlexError::NotFound);
        };
        let row: Metadata =
            serde_json::from_value(row).map_err(|_| PlexError::Malformed("metadata"))?;
        if row.rating_key != item.as_str() {
            return Err(PlexError::Malformed("metadata item"));
        }
        let (media_index, video_codec, part) = row
            .media
            .into_iter()
            .enumerate()
            .take_while(|(index, _)| file.is_some() || *index == 0)
            .find_map(|(index, media)| {
                let part = media.parts.into_iter().next()?;
                let url = self.on_server(part.key.as_deref()?, "/library/parts/")?;
                file.is_none_or(|file| file == url.as_str()).then_some((
                    index,
                    media.video_codec,
                    part,
                ))
            })
            .ok_or(PlexError::NoAlternative)?;
        let part_id = if file.is_some() {
            Some(PartId::parse(part.id.as_ref())?)
        } else {
            None
        };
        let streams: Vec<Stream> = part
            .streams
            .into_iter()
            .map(serde_json::from_value)
            .collect::<Result<_, _>>()
            .map_err(|_| PlexError::NoAlternative)?;
        let video = streams
            .iter()
            .find(|s| s.kind == VIDEO_STREAM)
            .ok_or(PlexError::NoAlternative)?;
        let video = video
            .codec
            .as_deref()
            .or(video_codec.as_deref())
            .and_then(codec_name);
        let mut audio: Vec<String> = Vec::new();
        for name in streams
            .iter()
            .filter(|s| s.kind == AUDIO_STREAM)
            .filter_map(|s| s.codec.as_deref().and_then(codec_name))
        {
            if !audio.contains(&name) {
                audio.push(name);
            }
        }
        let has_audio = streams.iter().any(|s| s.kind == AUDIO_STREAM);
        Ok(Source {
            media_index,
            part_id,
            video,
            audio,
            has_audio,
        })
    }

    /// The query shared by the decision and the playlist. It never holds a token.
    // spec: docs/specs/plex-source.spec.md#server-alternatives
    fn alternative_query(
        &self,
        item: &ItemKey,
        session: &str,
        delivery: Delivery,
        source: &Source,
    ) -> Result<String, PlexError> {
        let video = if delivery.copies_video() {
            source.video.clone().ok_or(PlexError::NoAlternative)?
        } else {
            CONVERTED_VIDEO.to_owned()
        };
        let audio = if delivery.copies_audio() && !source.audio.is_empty() {
            source.audio.join(",")
        } else {
            CONVERTED_AUDIO.to_owned()
        };
        let flag = |on: bool| if on { "1" } else { "0" };
        let path = format!("/library/metadata/{}", item.as_str());
        let profile = format!(
            "add-transcode-target(type=videoProfile&context=streaming&protocol=hls&container=mpegts\
             &videoCodec={video}&audioCodec={audio})"
        );
        let identity = &self.identity;
        let media_index = source.media_index.to_string();
        let pairs = [
            ("path", path.as_str()),
            ("mediaIndex", media_index.as_str()),
            ("partIndex", "0"),
            ("protocol", "hls"),
            ("fastSeek", "1"),
            ("directPlay", "0"),
            ("directStream", flag(delivery.copies_video())),
            ("directStreamAudio", flag(delivery.copies_audio())),
            // * INV-PLAYBACK-001: no subtitle reaches the picture; text stays on its own endpoints.
            ("subtitles", "none"),
            ("session", session),
            (SESSION_HEADER, session),
            ("X-Plex-Product", identity.product.as_str()),
            ("X-Plex-Version", identity.version.as_str()),
            (
                "X-Plex-Client-Identifier",
                identity.client_identifier.as_str(),
            ),
            ("X-Plex-Device-Name", identity.device_name.as_str()),
            (PLATFORM_HEADER, PROFILE_PLATFORM),
            ("X-Plex-Client-Profile-Extra", profile.as_str()),
        ];
        let mut query = String::new();
        for (name, value) in pairs {
            if !query.is_empty() {
                query.push('&');
            }
            encode(name, &mut query);
            query.push('=');
            encode(value, &mut query);
        }
        Ok(query)
    }
}

#[cfg(test)]
mod tests;
