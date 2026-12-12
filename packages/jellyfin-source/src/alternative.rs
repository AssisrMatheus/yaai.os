//! Server-converted HLS addresses for a video whose direct stream failed.
//! Builds addresses without I/O and stops the server's encodings by session.
//! spec: docs/specs/jellyfin-source.spec.md#video-alternatives

use super::{Error, Jellyfin, playback::TrackIndex, timeline::Method, timeline::Timeline};

/// Server processing requested for one alternative, in fallback order.
/// spec: docs/specs/jellyfin-source.spec.md#video-alternatives
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Delivery {
    /// Copy the original video and audio into new segments.
    Remux,
    /// Copy the video and convert the selected audio.
    ConvertAudio,
    /// Last resort: convert both video and audio.
    ConvertVideo,
}

/// Stereo AAC used whenever audio is converted.
const AAC: [(&str, &str); 4] = [
    ("AudioCodec", "aac"),
    ("AllowAudioStreamCopy", "false"),
    ("MaxAudioChannels", "2"),
    ("AudioBitRate", "192000"),
];

impl Delivery {
    /// Codec options for the HLS playlist request.
    /// spec: docs/specs/jellyfin-source.spec.md#video-alternatives
    fn options(self) -> Vec<(&'static str, &'static str)> {
        match self {
            Self::Remux => vec![("VideoCodec", "copy"), ("AudioCodec", "copy")],
            Self::ConvertAudio => [("VideoCodec", "copy")].into_iter().chain(AAC).collect(),
            Self::ConvertVideo => [
                ("VideoCodec", "h264"),
                ("AllowVideoStreamCopy", "false"),
                ("MaxWidth", "1920"),
                ("MaxHeight", "1080"),
                ("VideoBitRate", "8000000"),
            ]
            .into_iter()
            .chain(AAC)
            .collect(),
        }
    }

    /// Method reported while this alternative plays.
    const fn method(self) -> Method {
        match self {
            Self::Remux => Method::DirectStream,
            Self::ConvertAudio | Self::ConvertVideo => Method::Transcode,
        }
    }
}

/// Accept only a hyphenated hexadecimal UUID, `8-4-4-4-12`.
/// spec: docs/specs/jellyfin-source.spec.md#video-alternatives
fn valid_uuid(value: &str) -> bool {
    value.len() == 36
        && value.bytes().enumerate().all(|(at, byte)| match at {
            8 | 13 | 18 | 23 => byte == b'-',
            _ => byte.is_ascii_hexdigit(),
        })
}

impl Jellyfin {
    /// Build a separate ASS or `WebVTT` address for a text track from the direct plan.
    /// spec: docs/specs/jellyfin-source.spec.md#video-alternatives
    /// # Errors
    /// Reject image and unknown codecs, or an invalid server address.
    pub fn subtitle_address(
        &self,
        timeline: &Timeline,
        track: &super::playback::Track,
    ) -> Result<String, Error> {
        if !super::playback::text_codec(&track.codec) {
            return Err(Error::InvalidInput);
        }
        let item = timeline.item().as_ref();
        let source = timeline.source().as_ref();
        let TrackIndex(index) = track.index;
        let format =
            if track.codec.eq_ignore_ascii_case("ass") || track.codec.eq_ignore_ascii_case("ssa") {
                "ass"
            } else {
                "vtt"
            };
        Ok(self
            .server
            .endpoint(&format!(
                "Videos/{item}/{source}/Subtitles/{index}/Stream.{format}"
            ))?
            .into())
    }

    /// Address of a server-converted HLS playlist for the timeline's video,
    /// then bind the timeline to `session` and restart its reports.
    /// No request is sent. The caller's player worker attaches the
    /// authorization header separately.
    /// spec: docs/specs/jellyfin-source.spec.md#video-alternatives
    /// # Errors
    /// Returns invalid input for a malformed or reused session, or a timeline
    /// whose accepted start has not been stopped. The timeline is unchanged.
    pub fn alternative(
        &self,
        timeline: &mut Timeline,
        session: &str,
        mode: Delivery,
        audio: Option<TrackIndex>,
    ) -> Result<String, Error> {
        if !valid_uuid(session) || !timeline.can_rebind(session) {
            return Err(Error::InvalidInput);
        }
        let item = timeline.item().as_ref();
        let mut url = self.server.endpoint(&format!("Videos/{item}/main.m3u8"))?;
        {
            let mut query = url.query_pairs_mut();
            // * Only the URL mutations are needed.
            let _ = query
                .append_pair("DeviceId", &self.server.device)
                .append_pair("PlaySessionId", session)
                .append_pair("MediaSourceId", timeline.source().as_ref())
                .append_pair("SegmentContainer", match mode {
                    Delivery::ConvertVideo => "mp4",
                    Delivery::Remux | Delivery::ConvertAudio => "ts",
                })
                // * INV-PLAYBACK-001: no subtitle in the picture, text stays separate.
                .append_pair("SubtitleMethod", "External")
                .append_pair("SubtitleStreamIndex", "-1")
                .append_pair("AlwaysBurnInSubtitleWhenTranscoding", "false")
                .extend_pairs(mode.options());
            if let Some(TrackIndex(index)) = audio {
                let _ = query.append_pair("AudioStreamIndex", &index.to_string());
            }
        }
        timeline.rebind(session, mode.method());
        Ok(url.into())
    }

    /// Stop this device's server encodings for one alternative session.
    /// The reply body is never read.
    /// spec: docs/specs/jellyfin-source.spec.md#video-alternatives
    /// # Errors
    /// Returns invalid input for a malformed session, or the request's
    /// authorization, HTTP or transport error.
    pub fn stop_encoding(&self, session: &str) -> Result<(), Error> {
        if !valid_uuid(session) {
            return Err(Error::InvalidInput);
        }
        let mut url = self.server.endpoint("Videos/ActiveEncodings")?;
        // * Only the URL mutation is needed.
        let _ = url
            .query_pairs_mut()
            .append_pair("DeviceId", &self.server.device)
            .append_pair("PlaySessionId", session);
        self.server
            .submit(self.server.client.delete(url), self.authorization())
    }
}

#[cfg(test)]
mod tests {
    //! Alternative addresses and encoding stops against an offline endpoint.
    use super::*;
    use crate::timeline::PlaybackState;
    use reqwest::{Method as Verb, StatusCode, header::AUTHORIZATION};
    use serde_json::Value;
    use std::{cell::RefCell, collections::BTreeMap, time::Duration};

    /// Reverse-proxy prefix every address must keep.
    const BASE: &str = "https://media.invalid/jellyfin";
    /// First fresh session.
    const ONE: &str = "0f8fad5b-d9cb-469f-a165-70867728950e";
    /// Second fresh session.
    const TWO: &str = "7C9E6679-7425-40DE-944B-E07FC1F90AE7";

    /// One request observed by the fixture.
    #[derive(Debug, Clone, PartialEq)]
    struct Seen {
        /// HTTP method.
        verb: Verb,
        /// URL path including the configured prefix.
        path: String,
        /// Raw query string.
        query: Option<String>,
        /// JSON body, or null when absent.
        body: Value,
    }

    thread_local! {
        /// Each request seen since `start`.
        static SEEN: RefCell<Vec<Seen>> = const { RefCell::new(Vec::new()) };
        /// Status returned for each request.
        static STATUS: RefCell<StatusCode> = const { RefCell::new(StatusCode::NO_CONTENT) };
    }

    /// Record a request and answer with the queued status.
    fn fixture(request: &reqwest::blocking::Request) -> (StatusCode, Vec<u8>) {
        let header = &request.headers()[AUTHORIZATION];
        assert!(header.is_sensitive());
        assert!(
            header
                .to_str()
                .unwrap()
                .ends_with(r#"Token="private-token""#)
        );
        let body = request
            .body()
            .and_then(|body| body.as_bytes())
            .map_or(Value::Null, |bytes| serde_json::from_slice(bytes).unwrap());
        SEEN.with(|seen| {
            seen.borrow_mut().push(Seen {
                verb: request.method().clone(),
                path: request.url().path().to_owned(),
                query: request.url().query().map(str::to_owned),
                body,
            });
        });
        (
            STATUS.with(|status| *status.borrow()),
            b"secret body".to_vec(),
        )
    }

    /// Fresh offline client and direct timeline.
    fn start(status: StatusCode) -> (Jellyfin, Timeline) {
        SEEN.with(|seen| seen.borrow_mut().clear());
        STATUS.with(|queued| *queued.borrow_mut() = status);
        let mut client = Jellyfin::restore(BASE, "tv-1", "user", "private-token").unwrap();
        client.server.fixture = Some(fixture);
        let timeline = Timeline::new("film".parse().unwrap(), "source".parse().unwrap());
        (client, timeline)
    }

    /// Requests sent since `start`.
    fn seen() -> Vec<Seen> {
        SEEN.with(|seen| seen.borrow().clone())
    }

    /// Decoded query pairs of an address, keyed by name, without repeats.
    fn query(address: &str) -> BTreeMap<String, String> {
        let url = reqwest::Url::parse(address).unwrap();
        let pairs: Vec<_> = url.query_pairs().into_owned().collect();
        let map: BTreeMap<_, _> = pairs.iter().cloned().collect();
        assert_eq!(map.len(), pairs.len(), "repeated query option");
        map
    }

    /// spec: docs/specs/jellyfin-source.spec.md#video-alternatives
    #[test]
    fn each_mode_builds_a_prefixed_playlist_without_credentials_or_burn_in() {
        let expected: [(Delivery, &[(&str, &str)]); 3] = [
            (
                Delivery::Remux,
                &[("VideoCodec", "copy"), ("AudioCodec", "copy")],
            ),
            (
                Delivery::ConvertAudio,
                &[
                    ("VideoCodec", "copy"),
                    ("AudioCodec", "aac"),
                    ("AllowAudioStreamCopy", "false"),
                    ("MaxAudioChannels", "2"),
                    ("AudioBitRate", "192000"),
                ],
            ),
            (
                Delivery::ConvertVideo,
                &[
                    ("VideoCodec", "h264"),
                    ("AllowVideoStreamCopy", "false"),
                    ("MaxWidth", "1920"),
                    ("MaxHeight", "1080"),
                    ("VideoBitRate", "8000000"),
                    ("AudioCodec", "aac"),
                    ("AllowAudioStreamCopy", "false"),
                    ("MaxAudioChannels", "2"),
                    ("AudioBitRate", "192000"),
                ],
            ),
        ];
        for (mode, options) in expected {
            let (client, mut timeline) = start(StatusCode::NO_CONTENT);
            let address = client
                .alternative(&mut timeline, ONE, mode, Some(TrackIndex(3)))
                .unwrap();
            assert!(address.starts_with("https://media.invalid/jellyfin/Videos/film/main.m3u8?"));
            let url = reqwest::Url::parse(&address).unwrap();
            assert_eq!(url.path(), "/jellyfin/Videos/film/main.m3u8");
            assert!(url.username().is_empty() && url.password().is_none());
            let pairs = query(&address);
            let mut want: BTreeMap<String, String> = [
                ("DeviceId", "tv-1"),
                ("PlaySessionId", ONE),
                ("MediaSourceId", "source"),
                (
                    "SegmentContainer",
                    if mode == Delivery::ConvertVideo {
                        "mp4"
                    } else {
                        "ts"
                    },
                ),
                ("SubtitleMethod", "External"),
                ("SubtitleStreamIndex", "-1"),
                ("AlwaysBurnInSubtitleWhenTranscoding", "false"),
                ("AudioStreamIndex", "3"),
            ]
            .into_iter()
            .chain(options.iter().copied())
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .collect();
            assert_eq!(pairs, want, "{mode:?}");
            assert!(!address.contains("private-token") && !address.contains("api_key"));
            assert_eq!(seen(), []);

            let (client, mut timeline) = start(StatusCode::NO_CONTENT);
            let address = client.alternative(&mut timeline, ONE, mode, None).unwrap();
            let _ = want.remove("AudioStreamIndex");
            assert_eq!(query(&address), want, "{mode:?} without audio");
        }
    }

    /// spec: docs/specs/jellyfin-source.spec.md#video-alternatives
    #[test]
    fn rejected_sessions_and_started_timelines_change_nothing() {
        let (client, mut timeline) = start(StatusCode::NO_CONTENT);
        for bad in [
            "",
            "direct",
            "0f8fad5bd9cb469fa16570867728950e",
            "0f8fad5b-d9cb-469f-a165-70867728950",
            "0f8fad5b-d9cb-469f-a165-70867728950g",
            "0f8fad5b_d9cb-469f-a165-70867728950e",
            "0f8fad5b-d9cb-469f-a165-70867728950e\n",
        ] {
            let before = timeline.clone();
            assert_eq!(
                client.alternative(&mut timeline, bad, Delivery::Remux, None),
                Err(Error::InvalidInput),
                "{bad:?}"
            );
            assert_eq!(timeline, before);
            assert_eq!(client.stop_encoding(bad), Err(Error::InvalidInput));
        }

        client
            .report(
                &mut timeline,
                PlaybackState::Playing,
                Duration::ZERO,
                Duration::ZERO,
                "direct",
            )
            .unwrap();
        let started = timeline.clone();
        assert_eq!(
            client.alternative(&mut timeline, ONE, Delivery::Remux, None),
            Err(Error::InvalidInput)
        );
        assert_eq!(timeline, started);
        client
            .report(
                &mut timeline,
                PlaybackState::Stopped,
                Duration::ZERO,
                Duration::ZERO,
                "direct",
            )
            .unwrap();
        let _ = client
            .alternative(&mut timeline, ONE, Delivery::Remux, None)
            .unwrap();
        let bound = timeline.clone();
        assert_eq!(
            client.alternative(
                &mut timeline,
                &ONE.to_ascii_uppercase(),
                Delivery::ConvertAudio,
                None
            ),
            Err(Error::InvalidInput)
        );
        assert_eq!(
            client.alternative(&mut timeline, ONE, Delivery::ConvertAudio, None),
            Err(Error::InvalidInput)
        );
        assert_eq!(timeline, bound);
        assert_eq!(seen().len(), 2);
    }

    /// spec: docs/specs/jellyfin-source.spec.md#video-alternatives
    #[test]
    fn alternatives_rebind_reports_with_their_method_and_default_stays_direct() {
        let (client, mut timeline) = start(StatusCode::NO_CONTENT);
        let at = Duration::from_secs(1);
        // * A direct attempt that failed before starting is abandoned.
        timeline.end();
        let mut methods = Vec::new();
        for (session, mode, method) in [
            (ONE, Delivery::Remux, "DirectStream"),
            (TWO, Delivery::ConvertAudio, "Transcode"),
            (
                "11111111-2222-3333-4444-555555555555",
                Delivery::ConvertVideo,
                "Transcode",
            ),
        ] {
            let _ = client
                .alternative(&mut timeline, session, mode, None)
                .unwrap();
            assert!(!timeline.ended());
            assert_eq!(
                client.report(&mut timeline, PlaybackState::Playing, at, at, "direct"),
                Err(Error::InvalidInput)
            );
            for state in [PlaybackState::Playing, PlaybackState::Stopped] {
                client
                    .report(&mut timeline, state, at, at, session)
                    .unwrap();
            }
            methods.push(method);
        }
        let requests = seen();
        let paths: Vec<_> = requests.iter().map(|seen| seen.path.as_str()).collect();
        assert_eq!(
            paths,
            [
                "/jellyfin/Sessions/Playing",
                "/jellyfin/Sessions/Playing/Stopped"
            ]
            .repeat(3)
        );
        for (pair, method) in requests.chunks(2).zip(methods) {
            for seen in pair {
                assert_eq!(seen.body["PlayMethod"], method);
            }
        }
        assert_eq!(requests[2].body["PlaySessionId"], TWO);

        let (client, mut direct) = start(StatusCode::NO_CONTENT);
        client
            .report(&mut direct, PlaybackState::Playing, at, at, "direct")
            .unwrap();
        assert_eq!(seen()[0].body["PlayMethod"], "DirectPlay");
    }

    /// spec: docs/specs/jellyfin-source.spec.md#video-alternatives
    #[test]
    fn stop_encoding_deletes_only_this_device_and_session_without_leaking() {
        let (client, _) = start(StatusCode::NO_CONTENT);
        client.stop_encoding(TWO).unwrap();
        assert_eq!(
            seen(),
            [Seen {
                verb: Verb::DELETE,
                path: "/jellyfin/Videos/ActiveEncodings".to_owned(),
                query: Some(format!("DeviceId=tv-1&PlaySessionId={TWO}")),
                body: Value::Null,
            }]
        );

        let (client, _) = start(StatusCode::FORBIDDEN);
        assert_eq!(client.stop_encoding(ONE), Err(Error::Unauthorized));
        let (client, _) = start(StatusCode::INTERNAL_SERVER_ERROR);
        let failed = client.stop_encoding(ONE).unwrap_err();
        assert_eq!(failed, Error::Http(500));
        let text = format!("{failed}{failed:?}{client:?}");
        assert!(!text.contains("private-token") && !text.contains("secret"));
    }
    /// spec: docs/specs/jellyfin-source.spec.md#video-alternatives
    #[test]
    fn subtitle_uses_the_original_source_without_a_token_or_network_request() {
        let (client, timeline) = start(StatusCode::NO_CONTENT);
        let mut track = crate::playback::Track {
            forced: false,
            hearing_impaired: false,
            index: TrackIndex(12),
            codec: "ASS".into(),
            title: None,
            language: None,
        };
        assert_eq!(
            client.subtitle_address(&timeline, &track).unwrap(),
            format!("{BASE}/Videos/film/source/Subtitles/12/Stream.ass")
        );
        track.codec = "srt".into();
        assert_eq!(
            client.subtitle_address(&timeline, &track).unwrap(),
            format!("{BASE}/Videos/film/source/Subtitles/12/Stream.vtt")
        );
        track.codec = "pgssub".into();
        assert!(matches!(
            client.subtitle_address(&timeline, &track),
            Err(Error::InvalidInput)
        ));
        SEEN.with(|seen| assert!(seen.borrow().is_empty()));
    }
}
