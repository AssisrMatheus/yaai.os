//! Plex JSON shapes and the shared request helper.
//!
//! Only fields the adapter reads are declared; unknown fields are ignored. Rows parse one at a time so a bad row
//! drops alone (BP-DATA-005).

use serde::Deserialize;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::PlexError;
use crate::transport::{Request, Transport};

/// Sends `request` and parses a successful body as `R`.
// spec: docs/specs/plex-source.spec.md#transport
pub(crate) fn send_json<T: Transport + ?Sized, R: DeserializeOwned>(
    transport: &T,
    request: &Request,
) -> Result<R, PlexError> {
    let body = send(transport, request)?;
    serde_json::from_slice(&body).map_err(|_| PlexError::Malformed("json"))
}

/// Sends `request` and returns a successful body, mapping status codes to errors.
pub(crate) fn send<T: Transport + ?Sized>(
    transport: &T,
    request: &Request,
) -> Result<Vec<u8>, PlexError> {
    let response = transport.send(request)?;
    match response.status {
        200..=299 => Ok(response.body),
        401 | 403 => Err(PlexError::Unauthorized),
        404 => Err(PlexError::NotFound),
        status => Err(PlexError::Http { status }),
    }
}

/// Parses each value as `R`, dropping those that do not fit.
pub(crate) fn rows<R: DeserializeOwned>(values: Vec<Value>) -> impl Iterator<Item = R> {
    values
        .into_iter()
        .filter_map(|value| serde_json::from_value(value).ok())
}

/// A plex.tv PIN.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Pin {
    /// PIN identifier used for polling.
    pub(crate) id: u64,
    /// Code the person enters at the link page.
    pub(crate) code: String,
    /// Remaining lifetime in seconds.
    #[serde(default)]
    pub(crate) expires_in: Option<i64>,
    /// Account token once authorized.
    #[serde(default)]
    pub(crate) auth_token: Option<String>,
}

/// One entry of the plex.tv resources list.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Resource {
    /// Display name.
    #[serde(default)]
    pub(crate) name: String,
    /// The server's machine identifier.
    #[serde(default)]
    pub(crate) client_identifier: String,
    /// Comma-separated roles, `server` among them for a media server.
    #[serde(default)]
    pub(crate) provides: String,
    /// Server access token.
    #[serde(default)]
    pub(crate) access_token: Option<String>,
    /// Whether the account owns the server.
    #[serde(default)]
    pub(crate) owned: bool,
    /// Server version.
    #[serde(default)]
    pub(crate) product_version: Option<String>,
    /// Addresses the server published.
    #[serde(default)]
    pub(crate) connections: Vec<Value>,
}

/// One published server address.
#[derive(Debug, Deserialize)]
pub(crate) struct ResourceConnection {
    /// Full URI.
    pub(crate) uri: String,
    /// On the same network as the server.
    #[serde(default)]
    pub(crate) local: bool,
    /// Through the Plex relay.
    #[serde(default)]
    pub(crate) relay: bool,
}

/// The `/identity` answer.
#[derive(Debug, Deserialize)]
pub(crate) struct IdentityEnvelope {
    /// The container.
    #[serde(rename = "MediaContainer")]
    pub(crate) container: Identity,
}

/// A server's identity.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Identity {
    /// The answering server's machine identifier.
    #[serde(default)]
    pub(crate) machine_identifier: String,
}

/// The JSON envelope of every library response.
#[derive(Debug, Deserialize)]
pub(crate) struct Envelope {
    /// The container.
    #[serde(rename = "MediaContainer")]
    pub(crate) container: Container,
}

/// A Plex `MediaContainer`.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Container {
    /// Total rows across pages, when paged.
    #[serde(default)]
    pub(crate) total_size: Option<u64>,
    /// Start of this page, when paged.
    #[serde(default)]
    pub(crate) offset: Option<u64>,
    /// Metadata rows.
    #[serde(default, rename = "Metadata")]
    pub(crate) metadata: Vec<Value>,
    /// Directory rows, used by the sections list.
    #[serde(default, rename = "Directory")]
    pub(crate) directory: Vec<Value>,
    /// Hubs, used by search.
    #[serde(default, rename = "Hub")]
    pub(crate) hub: Vec<Value>,
}

/// One library section.
#[derive(Debug, Deserialize)]
pub(crate) struct Section {
    /// Section key.
    #[serde(default)]
    pub(crate) key: String,
    /// Title.
    #[serde(default)]
    pub(crate) title: String,
    /// Section type.
    #[serde(default, rename = "type")]
    pub(crate) kind: String,
}

/// One search hub.
#[derive(Debug, Deserialize)]
pub(crate) struct Hub {
    /// Rows in the hub.
    #[serde(default, rename = "Metadata")]
    pub(crate) metadata: Vec<Value>,
}

/// One metadata row.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Metadata {
    /// Rating key.
    #[serde(default)]
    pub(crate) rating_key: String,
    /// Title.
    #[serde(default)]
    pub(crate) title: String,
    /// Item type.
    #[serde(default, rename = "type")]
    pub(crate) kind: String,
    /// Release year.
    #[serde(default)]
    pub(crate) year: Option<u16>,
    /// External item references. A malformed entry vetoes matching without dropping the row.
    #[serde(rename = "Guid")]
    pub(crate) guids: Option<Value>,
    /// Unvalidated edition label.
    pub(crate) edition_title: Option<Value>,
    /// Unvalidated inclusive episode end.
    pub(crate) index_end: Option<Value>,
    /// Summary.
    #[serde(default)]
    pub(crate) summary: Option<String>,
    /// Duration in milliseconds.
    #[serde(default)]
    pub(crate) duration: Option<u64>,
    /// Resume position in milliseconds.
    #[serde(default)]
    pub(crate) view_offset: Option<u64>,
    /// Completed views.
    #[serde(default)]
    pub(crate) view_count: Option<u64>,
    /// Season or album title.
    #[serde(default)]
    pub(crate) parent_title: Option<String>,
    /// Show or artist title.
    #[serde(default)]
    pub(crate) grandparent_title: Option<String>,
    /// Series identifier on an episode.
    pub(crate) grandparent_rating_key: Option<Value>,
    /// Collection tags supplied in movie metadata.
    #[serde(rename = "Collection")]
    pub(crate) collections: Option<Value>,
    /// Episode, season or track number.
    #[serde(default)]
    pub(crate) index: Option<u32>,
    /// Season or disc number.
    #[serde(default)]
    pub(crate) parent_index: Option<u32>,
    /// Album image on track rows without their own thumbnail.
    #[serde(default)]
    pub(crate) parent_thumb: Option<Value>,
    /// Album metadata key, never an arbitrary path.
    #[serde(default)]
    pub(crate) parent_rating_key: Option<Value>,
    /// Poster path.
    #[serde(default)]
    pub(crate) thumb: Option<String>,
    /// Optional artwork rows. Ignore unknown image shapes.
    #[serde(default, rename = "Image")]
    pub(crate) images: Option<Value>,
    /// Background path.
    #[serde(default)]
    pub(crate) art: Option<String>,
    /// Present when search matched through a related person or tag.
    #[serde(default)]
    pub(crate) reason: Option<Value>,
    /// Media versions.
    #[serde(default, rename = "Media")]
    pub(crate) media: Vec<Media>,
}

/// One media version.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Media {
    /// Container format.
    #[serde(default)]
    pub(crate) container: Option<String>,
    /// Video codec.
    #[serde(default)]
    pub(crate) video_codec: Option<String>,
    /// Duration in milliseconds.
    #[serde(default)]
    pub(crate) duration: Option<u64>,
    /// Unvalidated picture height in pixels; a malformed value is unknown, never a rejected row.
    #[serde(default)]
    pub(crate) height: Option<Value>,
    /// File parts.
    #[serde(default, rename = "Part")]
    pub(crate) parts: Vec<Part>,
}

/// One file part.
#[derive(Debug, Deserialize)]
pub(crate) struct Part {
    /// Checked only when requesting an alternative for a specific file.
    pub(crate) id: Option<Value>,
    /// Download path under `/library/parts/`.
    #[serde(default)]
    pub(crate) key: Option<String>,
    /// Container format.
    #[serde(default)]
    pub(crate) container: Option<String>,
    /// File size in bytes.
    #[serde(default)]
    pub(crate) size: Option<u64>,
    /// Duration in milliseconds.
    #[serde(default)]
    pub(crate) duration: Option<u64>,
    /// Tracks; parsed per row.
    #[serde(default, rename = "Stream")]
    pub(crate) streams: Vec<Value>,
}

/// One track of a part.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Stream {
    /// Stream identifier.
    pub(crate) id: u64,
    /// 1 video, 2 audio, 3 subtitle.
    #[serde(rename = "streamType")]
    pub(crate) kind: u8,
    /// Codec.
    #[serde(default)]
    pub(crate) codec: Option<String>,
    /// ISO language code.
    #[serde(default)]
    pub(crate) language_code: Option<String>,
    /// Human-readable description.
    #[serde(default)]
    pub(crate) display_title: Option<String>,
    /// Track title.
    #[serde(default)]
    pub(crate) title: Option<String>,
    /// Audio channel count.
    #[serde(default)]
    pub(crate) channels: Option<u8>,
    /// Selected by default.
    #[serde(default)]
    pub(crate) default: bool,
    /// Forced subtitle.
    #[serde(default)]
    pub(crate) forced: bool,
    /// Download path for an external subtitle.
    #[serde(default)]
    pub(crate) key: Option<String>,
    /// Colour transfer characteristic.
    #[serde(default)]
    pub(crate) color_trc: Option<String>,
    /// Dolby Vision metadata present.
    #[serde(default, rename = "DOVIPresent")]
    pub(crate) dovi_present: bool,
    /// Closed captions embedded in the video stream.
    #[serde(default)]
    pub(crate) embedded_in_video: Option<Value>,
}

/// The universal transcoder's decision envelope.
// spec: docs/specs/plex-source.spec.md#server-alternatives
#[derive(Debug, Deserialize)]
pub(crate) struct DecisionEnvelope {
    /// The container.
    #[serde(rename = "MediaContainer")]
    pub(crate) container: DecisionContainer,
}

/// A decision container. Rows parse strictly: a malformed decision is rejected whole.
#[derive(Debug, Deserialize)]
pub(crate) struct DecisionContainer {
    /// A general refusal overrides any per-stream instructions.
    #[serde(default, rename = "generalDecisionCode")]
    pub(crate) code: Option<u32>,
    /// Decided rows; the first answers the request.
    #[serde(default, rename = "Metadata")]
    pub(crate) metadata: Vec<DecisionRow>,
}

/// One decided metadata row.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DecisionRow {
    /// Rating key the decision answers for.
    #[serde(default)]
    pub(crate) rating_key: Option<String>,
    /// Decided media versions.
    #[serde(default, rename = "Media")]
    pub(crate) media: Vec<DecisionMedia>,
}

/// One decided media version.
#[derive(Debug, Deserialize)]
pub(crate) struct DecisionMedia {
    /// Decided parts.
    #[serde(default, rename = "Part")]
    pub(crate) parts: Vec<DecisionPart>,
}

/// One decided part.
#[derive(Debug, Deserialize)]
pub(crate) struct DecisionPart {
    /// Original part identifier, required for a file-specific decision.
    pub(crate) id: Option<Value>,
    /// `transcode`, `directplay` or another value.
    #[serde(default)]
    pub(crate) decision: Option<String>,
    /// Delivered streams.
    #[serde(default, rename = "Stream")]
    pub(crate) streams: Vec<DecisionStream>,
}

/// One delivered stream.
#[derive(Debug, Deserialize)]
pub(crate) struct DecisionStream {
    /// 1 video, 2 audio, 3 subtitle.
    #[serde(rename = "streamType")]
    pub(crate) kind: u8,
    /// `copy`, `transcode`, `burn` or another value.
    #[serde(default)]
    pub(crate) decision: Option<String>,
    /// Delivered codec.
    #[serde(default)]
    pub(crate) codec: Option<String>,
}
