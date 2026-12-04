//! Drive a recording native adapter through the production session boundary.
//! spec: docs/specs/player.spec.md

#![cfg(test)]

use yaai_player::{
    AudioCodec, AudioFormat, AudioTrack, Container, DisplayMode, NativeCommand, NativeLocator,
    NativeText, OutputTracks, PlaybackEvent, PlaybackPlan, PlaybackState, PlayerCommand,
    PlayerControl, PlayerError, PlayerSession, ReceiverOutput, Rejection, StreamCandidate,
    SubtitleDelivery, SubtitleSelection, SubtitleTrack, TextFormat, TextOrigin, TrackId,
    VideoCodec, VideoFormat, VideoSubtitles,
};

fn id(name: &str) -> TrackId {
    TrackId(name.into())
}
fn select(name: &str) -> SubtitleSelection {
    SubtitleSelection::Track(id(name))
}
fn locator(value: &str) -> NativeLocator {
    NativeLocator::new(value.into()).unwrap()
}
fn resource(origin: TextOrigin, format: TextFormat) -> NativeText {
    NativeText::Resource {
        origin,
        format,
        locator: locator("https://media.invalid/text"),
    }
}
fn candidate() -> StreamCandidate {
    StreamCandidate {
        locator: locator("https://media.invalid/movie"),
        container: Container::Matroska,
        codec: VideoCodec::Hevc,
        video: VideoFormat::DolbyVision7,
        video_subtitles: VideoSubtitles::Separate,
        audio: vec![AudioTrack {
            id: id("a1"),
            format: AudioFormat {
                codec: AudioCodec::TrueHd,
                channels: Some(8),
                atmos: Some(true),
            },
        }],
        subtitles: [
            ("en", SubtitleDelivery::Text(NativeText::Embedded)),
            ("pgs", SubtitleDelivery::Bitmap),
            (
                "fr",
                SubtitleDelivery::Text(resource(TextOrigin::Converted, TextFormat::WebVtt)),
            ),
            (
                "de",
                SubtitleDelivery::Text(resource(TextOrigin::Extracted, TextFormat::Srt)),
            ),
        ]
        .into_iter()
        .map(|(name, delivery)| SubtitleTrack {
            id: id(name),
            language: None,
            delivery,
        })
        .collect(),
    }
}

#[derive(Debug, Default)]
struct FakePlayer {
    opened: Option<PlaybackPlan>,
    selections: Vec<Option<(TrackId, NativeText)>>,
    audio: Vec<AudioTrack>,
    seeks: Vec<u64>,
    play: Vec<bool>,
}
impl PlayerControl for FakePlayer {
    fn open(&mut self, plan: &PlaybackPlan) -> Result<(), PlayerError> {
        self.opened = Some(plan.clone());
        Ok(())
    }
    fn command(&mut self, command: NativeCommand<'_>) -> Result<(), PlayerError> {
        match command {
            NativeCommand::PlayWhenReady(play) => self.play.push(play),
            NativeCommand::Seek(ms) => self.seeks.push(ms),
            NativeCommand::Audio(track) => self.audio.push(track.clone()),
            NativeCommand::Subtitles(text) => self
                .selections
                .push(text.map(|(id, delivery)| (id.clone(), delivery.clone()))),
        }
        Ok(())
    }
}
#[test]
fn upstream_burn_in_never_reaches_native_open() {
    for choice in [SubtitleSelection::Off, select("en"), select("pgs")] {
        let mut source = candidate();
        source.video_subtitles = VideoSubtitles::BurnIn;
        let mut player = FakePlayer::default();
        assert_eq!(
            PlayerSession::open(&mut player, source, &choice).unwrap_err(),
            PlayerError::Rejected(Rejection::BurnIn)
        );
        assert!(player.opened.is_none());
    }
}

#[test]
fn rejects_bitmap_missing_and_ambiguous_tracks_at_open() {
    let source = candidate();
    assert_eq!(
        source
            .selectable_subtitles()
            .map(|t| t.id.0.as_str())
            .collect::<Vec<_>>(),
        ["en", "fr", "de"]
    );
    for (selection, reason) in [
        (select("pgs"), Rejection::Bitmap),
        (select("missing"), Rejection::UnknownTrack),
    ] {
        let mut player = FakePlayer::default();
        assert_eq!(
            PlayerSession::open(&mut player, source.clone(), &selection).unwrap_err(),
            PlayerError::Rejected(reason)
        );
        assert!(player.opened.is_none());
    }
    let mut duplicate = source.clone();
    duplicate.subtitles.extend(source.subtitles);
    assert_eq!(
        duplicate.validate(&SubtitleSelection::Off),
        Err(Rejection::DuplicateTrack)
    );
}

#[test]
fn commands_resolve_within_the_opened_stream() {
    let mut player = FakePlayer::default();
    let source = candidate();
    let mut session = PlayerSession::open(&mut player, source.clone(), &select("en")).unwrap();
    for (command, reason) in [
        (PlayerCommand::Subtitles(select("pgs")), Rejection::Bitmap),
        (
            PlayerCommand::Subtitles(select("x")),
            Rejection::UnknownTrack,
        ),
        (PlayerCommand::Audio(id("x")), Rejection::UnknownTrack),
    ] {
        assert_eq!(
            session.command(&command),
            Err(PlayerError::Rejected(reason))
        );
    }
    for command in [
        PlayerCommand::PlayWhenReady(true),
        PlayerCommand::Seek(1500),
        PlayerCommand::Audio(id("a1")),
        PlayerCommand::Subtitles(select("fr")),
        PlayerCommand::Subtitles(select("de")),
        PlayerCommand::Subtitles(SubtitleSelection::Off),
        PlayerCommand::PlayWhenReady(false),
    ] {
        session.command(&command).unwrap();
    }
    let opened = player.opened.as_ref().unwrap();
    assert_eq!(opened.stream(), &source);
    assert_eq!(opened.selection(), Some(&(id("en"), NativeText::Embedded)));
    assert_eq!(player.play, [true, false]);
    assert_eq!(player.seeks, [1500]);
    assert_eq!(player.audio, source.audio);
    assert_eq!(
        player.selections,
        [
            Some((
                id("fr"),
                resource(TextOrigin::Converted, TextFormat::WebVtt)
            )),
            Some((id("de"), resource(TextOrigin::Extracted, TextFormat::Srt))),
            None
        ]
    );
}

#[test]
fn sink_observations_can_differ_from_delivered_formats() {
    let mut player = FakePlayer::default();
    let _session = PlayerSession::open(&mut player, candidate(), &SubtitleSelection::Off).unwrap();
    let mut state = PlaybackState {
        play_when_ready: true,
        ..PlaybackState::default()
    };
    assert_eq!((state.display, state.receiver), (None, None));
    state.apply(PlaybackEvent::DisplayChanged(Some(DisplayMode::Hdr10)));
    state.apply(PlaybackEvent::ReceiverChanged(Some(ReceiverOutput::Pcm(
        Some(2),
    ))));
    state.apply(PlaybackEvent::PositionChanged(1500));
    state.apply(PlaybackEvent::BufferedChanged(90_000));
    assert_eq!(state.buffered_ms, 90_000);
    state.apply(PlaybackEvent::BufferingChanged(true));
    assert!(!state.is_playing());
    state.apply(PlaybackEvent::BufferingChanged(false));
    let tracks = OutputTracks {
        audio: Some(id("a1")),
        subtitle: None,
    };
    state.apply(PlaybackEvent::OutputChanged(tracks.clone()));
    assert!(state.is_playing());
    assert_eq!((state.position_ms, state.output.clone()), (1500, tracks));
    assert_eq!(
        (state.display, state.receiver),
        (Some(DisplayMode::Hdr10), Some(ReceiverOutput::Pcm(Some(2))))
    );
    state.apply(PlaybackEvent::Ended);
    assert!(!state.is_playing());
    state.apply(PlaybackEvent::Failed(PlayerError::Failed));
    assert_eq!(state.failure, Some(PlayerError::Failed));
}

#[test]
fn hardware_targets_reach_adapter_with_original_container_and_profile() {
    for (container, video) in [
        (Container::Matroska, VideoFormat::Hdr10),
        (Container::Matroska, VideoFormat::Hdr10Plus),
        (Container::Mp4, VideoFormat::DolbyVision5),
        (Container::Matroska, VideoFormat::DolbyVision7),
        (Container::Mp4, VideoFormat::DolbyVision81),
        (Container::Matroska, VideoFormat::DolbyVision81),
    ] {
        for selection in [SubtitleSelection::Off, select("fr")] {
            let source = StreamCandidate {
                container,
                video,
                ..candidate()
            };
            let mut player = FakePlayer::default();
            let _session = PlayerSession::open(&mut player, source, &selection).unwrap();
            let opened = player.opened.unwrap();
            assert_eq!(
                (opened.stream().container, opened.stream().video),
                (container, video)
            );
            assert_eq!(
                opened.stream().locator.as_str(),
                "https://media.invalid/movie"
            );
            assert_eq!(
                opened.selection().is_some(),
                selection != SubtitleSelection::Off
            );
        }
    }
}

#[test]
fn receiver_can_report_bitstream_then_lose_its_reading() {
    let bitstream = ReceiverOutput::Passthrough(AudioFormat {
        codec: AudioCodec::TrueHd,
        channels: Some(8),
        atmos: Some(true),
    });
    let mut state = PlaybackState::default();
    state.apply(PlaybackEvent::ReceiverChanged(Some(bitstream)));
    assert_eq!(state.receiver, Some(bitstream));
    assert_eq!(state.display, None);
    state.apply(PlaybackEvent::DisplayChanged(Some(
        DisplayMode::DolbyVision,
    )));
    state.apply(PlaybackEvent::ReceiverChanged(None));
    assert_eq!(state.receiver, None);
    assert_eq!(state.display, Some(DisplayMode::DolbyVision));
}
