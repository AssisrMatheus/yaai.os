//! Direct source metadata for a trusted player worker.
//! spec: docs/specs/jellyfin-source.spec.md#direct-playback

use super::{
    Error, Jellyfin,
    catalogue::{Item, Kind, label},
    valid_id,
};
use serde::Deserialize;
use serde_json::Value;

/// A media source identifier validated before reuse in requests.
/// spec: docs/specs/jellyfin-source.spec.md#direct-playback
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct SourceId(String);

impl AsRef<str> for SourceId {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl std::str::FromStr for SourceId {
    type Err = Error;
    fn from_str(value: &str) -> Result<Self, Error> {
        if !valid_id(value) {
            return Err(Error::InvalidInput);
        }
        Ok(Self(value.to_owned()))
    }
}

/// A provider stream index within one source.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TrackIndex(pub u32);

/// Embedded audio or text track in source order.
/// spec: docs/specs/jellyfin-source.spec.md#direct-playback
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    /// Forced dialogue even if absent from the display label.
    pub forced: bool,
    /// Captions include hearing assistance.
    pub hearing_impaired: bool,
    /// Provider index.
    pub index: TrackIndex,
    /// Original codec.
    pub codec: String,
    /// Optional language tag.
    pub language: Option<String>,
    /// Display label when supplied.
    pub title: Option<String>,
}

/// Direct static stream. The worker must attach the session authorization
/// header separately and disable redirects.
/// spec: docs/specs/jellyfin-source.spec.md#direct-playback
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Direct {
    /// Same-origin endpoint without credentials.
    pub url: String,
    /// Chosen media source, reported with playback progress.
    pub source: SourceId,
    /// Original media container.
    pub container: String,
    /// First video codec, absent for audio.
    pub video_codec: Option<String>,
    /// Video dynamic range when reported.
    pub dynamic_range: Option<String>,
    /// Dolby Vision profile when reported.
    pub dolby_vision_profile: Option<u8>,
    /// Embedded audio options.
    pub audio: Vec<Track>,
    /// Embedded text subtitle options.
    pub subtitles: Vec<Track>,
    /// External text tracks with generated token-free server addresses.
    pub external: Vec<(Track, String)>,
}

/// Source stream categories understood by the adapter.
#[derive(Deserialize)]
enum Stream {
    /// Picture stream.
    Video,
    /// Sound stream.
    Audio,
    /// Text or image stream.
    Subtitle,
    /// Attachments or unsupported streams.
    #[serde(other)]
    Other,
}

/// Text formats that can be requested without decoding image subtitles.
/// spec: docs/specs/jellyfin-source.spec.md#direct-playback
pub(super) fn text_codec(codec: &str) -> bool {
    matches!(
        codec.to_ascii_lowercase().as_str(),
        "srt" | "subrip" | "webvtt" | "vtt" | "ass" | "ssa" | "mov_text"
    )
}

/// Upper bound on versions offered for one item, so a hostile reply cannot
/// grow the version picker without limit.
/// spec: docs/specs/jellyfin-source.spec.md#direct-playback
const MAX_VERSIONS: usize = 32;

/// Read a positive picture height in pixels; anything else is unknown.
fn height(stream: &Value) -> Option<u32> {
    stream["Height"]
        .as_u64()
        .and_then(|h| u32::try_from(h).ok())
        .filter(|&h| h > 0)
}

/// Keep file-backed subtitles out of embedded track order and return them
/// with the first picture's height. INV-PLAYBACK-001
/// spec: docs/specs/jellyfin-source.spec.md#direct-playback
fn tracks(direct: &mut Direct, streams: &[Value]) -> (Vec<Track>, Option<u32>) {
    let mut files = Vec::new();
    let mut picture = None;
    let mut saw_video = false;
    for stream in streams {
        let external = stream["IsExternal"] == true;
        if external && stream["Type"] != "Subtitle" {
            continue;
        }
        let kind = Stream::deserialize(&stream["Type"]).unwrap_or(Stream::Other);
        if matches!(kind, Stream::Video) && !saw_video {
            saw_video = true;
            direct.video_codec = label(&stream["Codec"]);
            direct.dynamic_range =
                label(&stream["VideoRangeType"]).or_else(|| label(&stream["VideoRange"]));
            direct.dolby_vision_profile = stream["DvProfile"]
                .as_u64()
                .and_then(|p| u8::try_from(p).ok());
            picture = height(stream);
            continue;
        }
        let Some(codec) = label(&stream["Codec"]) else {
            continue;
        };
        let Some(index) = stream["Index"].as_u64().and_then(|i| u32::try_from(i).ok()) else {
            continue;
        };
        let track = Track {
            forced: stream["IsForced"] == true,
            hearing_impaired: stream["IsHearingImpaired"] == true,
            index: TrackIndex(index),
            codec,
            language: label(&stream["Language"]),
            title: label(&stream["DisplayTitle"]),
        };
        match kind {
            Stream::Audio => direct.audio.push(track),
            Stream::Subtitle
                if stream["IsTextSubtitleStream"] != false && text_codec(&track.codec) =>
            {
                if external {
                    files.push(track);
                } else {
                    direct.subtitles.push(track);
                }
            }
            Stream::Subtitle | Stream::Video | Stream::Other => {}
        }
    }
    (files, picture)
}

impl Jellyfin {
    /// Resolve the first direct version without following server-provided URLs.
    /// spec: docs/specs/jellyfin-source.spec.md#direct-playback
    /// # Errors
    /// Returns request or response errors, or unavailable for an unsupported item.
    pub fn playback(&self, item: &Item) -> Result<Direct, Error> {
        self.versions(item, 1)?
            .into_iter()
            .next()
            .map(|(_, direct)| direct)
            .ok_or(Error::Unavailable)
    }

    /// Resolve every distinct direct version of an item from one `PlaybackInfo`
    /// read, in provider order, so the first entry is the one `playback` picks.
    /// Each entry holds the picture height in pixels when known and that
    /// version's complete direct plan with its own audio and text tracks.
    /// spec: docs/specs/jellyfin-source.spec.md#direct-playback
    /// # Errors
    /// Returns request or response errors, or unavailable for an unsupported
    /// item or one with no eligible direct version.
    pub fn play_versions(&self, item: &Item) -> Result<Vec<(Option<u32>, Direct)>, Error> {
        let versions = self.versions(item, MAX_VERSIONS)?;
        if versions.is_empty() {
            return Err(Error::Unavailable);
        }
        Ok(versions)
    }

    /// Collect up to `limit` eligible sources, first occurrence of each
    /// source identifier winning.
    /// spec: docs/specs/jellyfin-source.spec.md#direct-playback
    fn versions(&self, item: &Item, limit: usize) -> Result<Vec<(Option<u32>, Direct)>, Error> {
        let route = match item.kind {
            Kind::Audio => "Audio",
            Kind::Video | Kind::Episode | Kind::Movie => "Videos",
            Kind::Folder
            | Kind::Season
            | Kind::Series
            | Kind::MusicAlbum
            | Kind::MusicArtist
            | Kind::Other => return Err(Error::Unavailable),
        };
        let id = item.id.as_ref();
        let info: Value = self.read(self.server.endpoint(&format!("Items/{id}/PlaybackInfo"))?)?;
        let sources = info
            .get("MediaSources")
            .ok_or(Error::InvalidResponse)?
            .as_array()
            .ok_or(Error::InvalidResponse)?;
        if info.get("ErrorCode").is_some_and(|code| !code.is_null()) {
            return Err(Error::Unavailable);
        }
        let mut versions: Vec<(Option<u32>, Direct)> = Vec::new();
        for source in sources {
            if versions.len() >= limit {
                break;
            }
            if source["SupportsDirectPlay"] != true || source["RequiresOpening"] == true {
                continue;
            }
            let Some(source_id) = source["Id"]
                .as_str()
                .and_then(|s| s.parse::<SourceId>().ok())
            else {
                continue;
            };
            if versions
                .iter()
                .any(|(_, seen)| seen.source.0.eq_ignore_ascii_case(&source_id.0))
            {
                continue;
            }
            let Some(container) = label(&source["Container"]) else {
                continue;
            };
            let mut url = self.server.endpoint(&format!("{route}/{id}/stream"))?;
            // * Only the URL mutation is needed.
            let _ = url
                .query_pairs_mut()
                .append_pair("Static", "true")
                .append_pair("MediaSourceId", source_id.as_ref());
            let mut direct = Direct {
                url: url.into(),
                source: source_id,
                container,
                video_codec: None,
                dynamic_range: None,
                dolby_vision_profile: None,
                audio: Vec::new(),
                subtitles: Vec::new(),
                external: Vec::new(),
            };
            let mut picture = None;
            if let Some(streams) = source["MediaStreams"].as_array() {
                let (files, found) = tracks(&mut direct, streams);
                picture = found;
                if item.kind != Kind::Audio && !files.is_empty() {
                    let timeline =
                        super::timeline::Timeline::new(item.id.clone(), direct.source.clone());
                    direct.external = files
                        .into_iter()
                        .filter_map(|track| {
                            let url = self.subtitle_address(&timeline, &track).ok()?;
                            Some((track, url))
                        })
                        .collect();
                }
            }
            if item.kind == Kind::Audio {
                picture = None;
            }
            versions.push((picture, direct));
        }
        Ok(versions)
    }
}
