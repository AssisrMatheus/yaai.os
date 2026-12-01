//! Native media descriptions and independently observed sink formats.
//! spec: docs/specs/player.spec.md

use core::fmt;

/// A source-resolved endpoint for a native player. May contain credentials.
#[derive(Clone, PartialEq, Eq)]
pub struct NativeLocator(String);

impl NativeLocator {
    /// Wrap a nonempty endpoint supplied by the source.
    #[must_use]
    pub fn new(endpoint: String) -> Option<Self> {
        (!endpoint.trim().is_empty()).then_some(Self(endpoint))
    }

    /// Pass the endpoint to the native adapter.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for NativeLocator {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("NativeLocator(<redacted>)")
    }
}

/// Container of the delivered media.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Container {
    /// ISO base media file.
    Mp4,
    /// Matroska (MKV).
    Matroska,
    /// MPEG transport stream.
    MpegTs,
    /// `WebM` container.
    WebM,
    /// Other container.
    Other,
}

/// Video encoding of the delivered media.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoCodec {
    /// High Efficiency Video Coding.
    Hevc,
    /// Advanced Video Coding.
    Avc,
    /// AV1.
    Av1,
    /// VP9.
    Vp9,
    /// Other video codec.
    Other,
}

/// Dynamic range declared by the source.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VideoFormat {
    /// Standard dynamic range.
    Sdr,
    /// HDR10.
    Hdr10,
    /// HDR10+.
    Hdr10Plus,
    /// Dolby Vision profile 5.
    DolbyVision5,
    /// Dolby Vision profile 7.
    DolbyVision7,
    /// Dolby Vision profile 8.1.
    DolbyVision81,
    /// Other video format.
    Other,
}

/// Signal mode reported by the display path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DisplayMode {
    /// Standard dynamic range.
    Sdr,
    /// HDR10.
    Hdr10,
    /// HDR10+.
    Hdr10Plus,
    /// Dolby Vision.
    DolbyVision,
}

/// Audio encoding described by the source or receiver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AudioCodec {
    /// Linear PCM.
    Pcm,
    /// AAC.
    Aac,
    /// Dolby Digital.
    Ac3,
    /// Dolby Digital Plus.
    Eac3,
    /// Dolby `TrueHD`.
    TrueHd,
    /// DTS core.
    Dts,
    /// DTS-HD Master Audio.
    DtsHdMa,
    /// Other audio codec.
    Other,
}

/// Audio carried by a track or reported by a receiver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AudioFormat {
    /// Encoded or decoded audio representation.
    pub codec: AudioCodec,
    /// Channel count when available.
    pub channels: Option<u8>,
    /// Dolby Atmos metadata when reported.
    pub atmos: Option<bool>,
}

/// The audio route observed at the sink.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReceiverOutput {
    /// Decoded PCM with reported channel count.
    Pcm(Option<u8>),
    /// Encoded bitstream observed at the receiver.
    Passthrough(AudioFormat),
}
