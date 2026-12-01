//! Plan a native subtitle selection against a source candidate.
//! spec: docs/specs/player.spec.md

use std::io::{self, Write};
use yaai_player::{
    Container, NativeLocator, NativeText, StreamCandidate, SubtitleDelivery, SubtitleSelection,
    SubtitleTrack, TrackId, VideoCodec, VideoFormat, VideoSubtitles,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let stream = StreamCandidate {
        locator: NativeLocator::new("https://media.invalid/movie.mkv".into())
            .ok_or("empty endpoint")?,
        container: Container::Matroska,
        codec: VideoCodec::Hevc,
        video: VideoFormat::Hdr10,
        video_subtitles: VideoSubtitles::Separate,
        audio: vec![],
        subtitles: vec![SubtitleTrack {
            id: TrackId("en".into()),
            language: Some("en".into()),
            delivery: SubtitleDelivery::Text(NativeText::Embedded),
        }],
    };
    let mut out = io::stdout().lock();
    for track in stream.selectable_subtitles() {
        writeln!(out, "offer {:?} ({:?})", track.id, track.language)?;
    }
    let plan = stream.validate(&SubtitleSelection::Track(TrackId("en".into())))?;
    writeln!(out, "selected {:?}", plan.selection())?;
    Ok(())
}
