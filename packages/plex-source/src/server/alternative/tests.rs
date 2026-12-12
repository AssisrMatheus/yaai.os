//! Alternative decisions, playlist addresses and session stops against a scripted transport.

use super::Delivery;
use crate::server::tests::{LOCAL, connected, identity_reply, key};
use crate::transport::fake::FakeTransport;
use crate::transport::{TransportError, TransportFailure};
use crate::{PlexError, TOKEN_HEADER};

/// A fresh session.
const SESSION: &str = "0f8fad5b-d9cb-469f-a165-70867728950e";

/// Movie 101 whose first media part is the direct part: HEVC video, two audio codecs and a text track.
const MOVIE: &str = r#"{"MediaContainer":{"Metadata":[{"ratingKey":"101","title":"Arrival","type":"movie","Media":[{"videoCodec":"hevc","Part":[{"key":"/library/parts/1/2/file.mkv","Stream":[{"id":1,"streamType":1,"codec":"hevc"},{"id":2,"streamType":2,"codec":"TrueHD"},{"id":3,"streamType":2,"codec":"ac3"},{"id":4,"streamType":2,"codec":"truehd"},{"id":5,"streamType":3,"codec":"srt"}]}]}]}]}}"#;

/// A decision for movie 101 with `part` as the part decision and `streams` as its stream array.
fn decision(part: &str, streams: &str) -> String {
    format!(
        r#"{{"MediaContainer":{{"generalDecisionCode":1001,"Metadata":[{{"ratingKey":"101","Media":[{{"Part":[{{"decision":"{part}","Stream":[{streams}]}}]}}]}}]}}}}"#
    )
}

/// Copied video and audio.
const COPY_BOTH: &str = r#"{"streamType":1,"decision":"copy","codec":"hevc"},{"streamType":2,"decision":"copy","codec":"truehd"}"#;
/// Copied video, audio converted to AAC.
const COPY_VIDEO: &str = r#"{"streamType":1,"decision":"copy","codec":"hevc"},{"streamType":2,"decision":"transcode","codec":"aac"}"#;
/// Video converted to H.264, audio converted to AAC.
const CONVERT_BOTH: &str = r#"{"streamType":1,"decision":"transcode","codec":"h264"},{"streamType":2,"decision":"transcode","codec":"aac"}"#;

/// The decoded query pairs of `raw`.
fn pairs(raw: &str) -> Vec<(String, String)> {
    url::form_urlencoded::parse(raw.as_bytes())
        .map(|(name, value)| (name.into_owned(), value.into_owned()))
        .collect()
}

/// The decoded value of `name` in `raw`.
fn value(raw: &str, name: &str) -> Option<String> {
    pairs(raw)
        .into_iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value)
}

#[test]
fn inv_playback_001_remux_returns_a_token_free_playlist_after_a_matching_decision() {
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .reply(200, MOVIE)
        .reply(200, &decision("transcode", COPY_BOTH));
    let client = connected(&fake);
    let Ok(address) = client.alternative(&key("101"), SESSION, Delivery::Remux) else {
        panic!("remux refused")
    };
    assert_eq!(fake.sent.borrow().len(), 3, "no stop after acceptance");
    assert_eq!(fake.request(1).url.path(), "/library/metadata/101");

    let decided = fake.request(2);
    assert_eq!(decided.url.path(), "/video/:/transcode/universal/decision");
    assert_eq!(
        fake.header(2, TOKEN_HEADER).as_deref(),
        Some("server-secret")
    );
    assert_eq!(
        fake.header(2, "X-Plex-Session-Identifier").as_deref(),
        Some(SESSION)
    );
    assert_eq!(
        fake.header(2, "X-Plex-Platform").as_deref(),
        Some("Generic")
    );

    let Ok(playlist) = url::Url::parse(&address) else {
        panic!("bad address")
    };
    assert_eq!(
        playlist.origin(),
        url::Url::parse(LOCAL)
            .map(|u| u.origin())
            .ok()
            .unwrap_or_else(|| panic!("bad origin"))
    );
    assert_eq!(playlist.path(), "/video/:/transcode/universal/start.m3u8");
    let query = playlist.query().unwrap_or_default();
    assert_eq!(
        decided.url.query(),
        Some(query),
        "decision and playlist share one query"
    );
    assert!(
        !address.contains("server-secret"),
        "no token in the address"
    );
    assert!(
        !query.contains('+'),
        "spaces and pluses are percent-encoded"
    );
    assert!(query.contains("Living%20room"));

    let expected = [
        ("path", "/library/metadata/101"),
        ("mediaIndex", "0"),
        ("partIndex", "0"),
        ("protocol", "hls"),
        ("fastSeek", "1"),
        ("directPlay", "0"),
        ("directStream", "1"),
        ("directStreamAudio", "1"),
        ("subtitles", "none"),
        ("session", SESSION),
        ("X-Plex-Session-Identifier", SESSION),
        ("X-Plex-Product", "yaai.os"),
        ("X-Plex-Version", "0.1.0"),
        ("X-Plex-Client-Identifier", "device-1"),
        ("X-Plex-Device-Name", "Living room"),
        ("X-Plex-Platform", "Generic"),
        (
            "X-Plex-Client-Profile-Extra",
            "add-transcode-target(type=videoProfile&context=streaming&protocol=hls&container=mpegts\
             &videoCodec=hevc&audioCodec=truehd,ac3)",
        ),
    ];
    let expected: Vec<(String, String)> = expected
        .iter()
        .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
        .collect();
    assert_eq!(pairs(query), expected);
}

#[test]
fn inv_playback_001_only_explicitly_ignored_subtitle_rows_are_harmless() {
    for action in ["ignore", "burn", "copy", "unknown", ""] {
        let streams = format!(r#"{COPY_VIDEO},{{"streamType":3,"decision":"{action}"}}"#);
        let mut fake = FakeTransport::default()
            .reply(200, &identity_reply("abc123"))
            .reply(200, MOVIE)
            .reply(200, &decision("transcode", &streams));
        if action != "ignore" {
            fake = fake.reply(200, "");
        }
        let client = connected(&fake);
        assert_eq!(
            client
                .alternative(&key("101"), SESSION, Delivery::ConvertAudio)
                .is_ok(),
            action == "ignore"
        );
    }
}

#[test]
fn conversions_request_their_codecs_and_accept_only_matching_decisions() {
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .reply(200, MOVIE)
        .reply(200, &decision("transcode", COPY_VIDEO))
        .reply(200, MOVIE)
        .reply(200, &decision("transcode", CONVERT_BOTH));
    let client = connected(&fake);
    let Ok(audio) = client.alternative(&key("101"), SESSION, Delivery::ConvertAudio) else {
        panic!("audio conversion refused")
    };
    let Ok(video) = client.alternative(&key("101"), SESSION, Delivery::ConvertVideo) else {
        panic!("video conversion refused")
    };
    let audio = audio
        .split_once('?')
        .map(|(_, q)| q.to_owned())
        .unwrap_or_default();
    let video = video
        .split_once('?')
        .map(|(_, q)| q.to_owned())
        .unwrap_or_default();
    let flags = |q: &str| {
        (
            value(q, "directStream"),
            value(q, "directStreamAudio"),
            value(q, "X-Plex-Client-Profile-Extra"),
        )
    };
    assert_eq!(
        flags(&audio),
        (
            Some("1".to_owned()),
            Some("0".to_owned()),
            Some("add-transcode-target(type=videoProfile&context=streaming&protocol=hls&container=mpegts&videoCodec=hevc&audioCodec=aac)".to_owned())
        )
    );
    assert_eq!(
        flags(&video),
        (
            Some("0".to_owned()),
            Some("0".to_owned()),
            Some("add-transcode-target(type=videoProfile&context=streaming&protocol=hls&container=mpegts&videoCodec=h264&audioCodec=aac)".to_owned())
        )
    );
    assert_eq!(value(&video, "subtitles").as_deref(), Some("none"));
}

#[test]
fn inv_playback_001_unexpected_or_burning_decisions_fail_closed_and_stop_the_session() {
    let burn = r#"{"streamType":1,"decision":"transcode","codec":"h264"},{"streamType":2,"decision":"transcode","codec":"aac"},{"streamType":3,"decision":"burn","codec":"pgs"}"#;
    let other_codec = r#"{"streamType":1,"decision":"transcode","codec":"hevc"}"#;
    let no_video = r#"{"streamType":2,"decision":"copy","codec":"truehd"}"#;
    let unknown = r#"{"streamType":1,"decision":"copy"},{"streamType":2}"#;
    let foreign =
        decision("transcode", COPY_BOTH).replace(r#""ratingKey":"101""#, r#""ratingKey":"102""#);
    let cases = [
        (Delivery::Remux, decision("transcode", COPY_VIDEO)),
        (Delivery::Remux, decision("transcode", CONVERT_BOTH)),
        (Delivery::ConvertAudio, decision("transcode", COPY_BOTH)),
        (
            Delivery::ConvertAudio,
            decision(
                "transcode",
                r#"{"streamType":1,"decision":"copy","codec":"hevc"}"#,
            ),
        ),
        (Delivery::ConvertVideo, decision("transcode", burn)),
        (Delivery::ConvertVideo, decision("transcode", other_codec)),
        (Delivery::Remux, decision("transcode", no_video)),
        (Delivery::Remux, decision("transcode", unknown)),
        (Delivery::Remux, decision("directplay", COPY_BOTH)),
        (
            Delivery::Remux,
            decision(
                "transcode",
                r#"{"streamType":1,"decision":"copy","codec":"hevc"}"#,
            ),
        ),
        (Delivery::Remux, foreign),
        (
            Delivery::Remux,
            decision("transcode", COPY_BOTH).replace("1001", "2000"),
        ),
        (
            Delivery::Remux,
            r#"{"MediaContainer":{"generalDecisionCode":2000}}"#.to_owned(),
        ),
    ];
    for (delivery, reply) in cases {
        let fake = FakeTransport::default()
            .reply(200, &identity_reply("abc123"))
            .reply(200, MOVIE)
            .reply(200, &reply)
            .reply(200, "");
        let client = connected(&fake);
        assert!(
            matches!(
                client.alternative(&key("101"), SESSION, delivery),
                Err(PlexError::NoAlternative)
            ),
            "{delivery:?} accepted {reply}"
        );
        let stop = fake.request(3);
        assert_eq!(stop.url.path(), "/video/:/transcode/universal/stop");
        assert_eq!(
            stop.url.query(),
            Some(format!("session={SESSION}").as_str())
        );
    }
}

#[test]
fn failed_decisions_keep_their_error_after_a_best_effort_stop() {
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .reply(200, MOVIE)
        .reply(200, "not json")
        .fail(TransportError::new(TransportFailure::Connect))
        .reply(200, MOVIE)
        .reply(400, "")
        .reply(404, "")
        .reply(200, MOVIE)
        .fail(TransportError::new(TransportFailure::Timeout))
        .reply(200, "");
    let client = connected(&fake);
    assert!(matches!(
        client.alternative(&key("101"), SESSION, Delivery::Remux),
        Err(PlexError::Malformed("json"))
    ));
    assert!(matches!(
        client.alternative(&key("101"), SESSION, Delivery::Remux),
        Err(PlexError::Http { status: 400 })
    ));
    assert!(matches!(
        client.alternative(&key("101"), SESSION, Delivery::Remux),
        Err(PlexError::Transport(_))
    ));
    let stops = fake
        .sent
        .borrow()
        .iter()
        .filter(|r| r.url.path() == "/video/:/transcode/universal/stop")
        .count();
    assert_eq!(stops, 3);
}

#[test]
fn only_the_first_media_part_has_alternatives() {
    let malformed = r#"{"MediaContainer":{"Metadata":[{"ratingKey":"101","title":"A","Media":[{"Part":[{"key":"/library/parts/1/file.mkv","Stream":[{"id":1,"streamType":1,"codec":"hevc"},{"streamType":2,"codec":"aac"}]}]}]}]}}"#;
    let later = r#"{"MediaContainer":{"Metadata":[{"ratingKey":"101","title":"A","Media":[{"videoCodec":"hevc","Part":[]},{"videoCodec":"hevc","Part":[{"key":"/library/parts/2/file.mkv","Stream":[{"id":1,"streamType":1,"codec":"hevc"}]}]}]}]}}"#;
    let unsafe_part = r#"{"MediaContainer":{"Metadata":[{"ratingKey":"101","title":"A","Media":[{"Part":[{"key":"/library/parts/../x","Stream":[{"id":1,"streamType":1,"codec":"hevc"}]}]}]}]}}"#;
    let audio_only = r#"{"MediaContainer":{"Metadata":[{"ratingKey":"101","title":"A","Media":[{"Part":[{"key":"/library/parts/2/file.flac","Stream":[{"id":1,"streamType":2,"codec":"flac"}]}]}]}]}}"#;
    let unnamed = r#"{"MediaContainer":{"Metadata":[{"ratingKey":"101","title":"A","Media":[{"Part":[{"key":"/library/parts/2/file.mkv","Stream":[{"id":1,"streamType":1,"codec":"hevc&x=1"}]}]}]}]}}"#;
    let foreign = MOVIE.replace(r#""ratingKey":"101""#, r#""ratingKey":"7""#);
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .reply(200, malformed)
        .reply(200, later)
        .reply(200, unsafe_part)
        .reply(200, audio_only)
        .reply(200, unnamed)
        .reply(200, &foreign)
        .reply(200, r#"{"MediaContainer":{"size":0}}"#);
    let client = connected(&fake);
    for _ in 0..5 {
        assert!(matches!(
            client.alternative(&key("101"), SESSION, Delivery::Remux),
            Err(PlexError::NoAlternative)
        ));
    }
    assert!(matches!(
        client.alternative(&key("101"), SESSION, Delivery::Remux),
        Err(PlexError::Malformed("metadata item"))
    ));
    assert!(matches!(
        client.alternative(&key("101"), SESSION, Delivery::Remux),
        Err(PlexError::NotFound)
    ));
    assert!(
        fake.sent
            .borrow()
            .iter()
            .all(|r| r.url.path().starts_with("/library/") || r.url.path() == "/identity"),
        "no decision or stop without an eligible part"
    );
}

#[test]
fn sessions_must_be_uuids_before_any_request() {
    let fake = FakeTransport::default().reply(200, &identity_reply("abc123"));
    let client = connected(&fake);
    for bad in [
        "",
        "session",
        "0f8fad5b-d9cb-469f-a165-70867728950",
        "0f8fad5bd9cb-469f-a165-70867728950e0",
        "0f8fad5b-d9cb-469f-a165-70867728950g",
        "0f8fad5b-d9cb-469f-a165-70867728950e&x=1",
    ] {
        assert!(matches!(
            client.alternative(&key("101"), bad, Delivery::Remux),
            Err(PlexError::InvalidInput("session"))
        ));
        assert!(matches!(
            client.stop_encoding(bad),
            Err(PlexError::InvalidInput("session"))
        ));
    }
    assert_eq!(fake.sent.borrow().len(), 1, "only the probe was sent");
}

#[test]
fn stop_encoding_names_the_exact_session_with_the_token_header() {
    let upper = "7C9E6679-7425-40DE-944B-E07FC1F90AE7";
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .reply(200, "ignored body")
        .reply(401, "");
    let client = connected(&fake);
    assert!(client.stop_encoding(upper).is_ok());
    let stop = fake.request(1);
    assert_eq!(stop.url.path(), "/video/:/transcode/universal/stop");
    assert_eq!(stop.url.query(), Some(format!("session={upper}").as_str()));
    assert_eq!(
        fake.header(1, TOKEN_HEADER).as_deref(),
        Some("server-secret")
    );
    assert!(matches!(
        client.stop_encoding(upper),
        Err(PlexError::Unauthorized)
    ));
}

#[test]
fn direct_playback_stays_free_of_decisions() {
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .reply(200, MOVIE);
    let client = connected(&fake);
    let Ok(play) = client.direct_play(&key("101")) else {
        panic!("direct play failed")
    };
    assert_eq!(
        play.url.as_str(),
        format!("{LOCAL}/library/parts/1/2/file.mkv")
    );
    assert_eq!(fake.sent.borrow().len(), 2);
}

/// The original movie's file with its Plex part identifier.
fn identified_movie() -> String {
    MOVIE.replace(r#"{"key":"#, r#"{"id":1,"key":"#)
}

/// A conversion of the identified movie, with the supplied decision part fields.
fn audio_decision(fields: &str) -> String {
    decision("transcode", COPY_VIDEO).replacen(
        r#"{"decision":"#,
        &format!(r#"{{{fields}"decision":"#),
        1,
    )
}

/// A file moves past another version and a row omitted by direct playback.
// spec: docs/specs/plex-source.spec.md#server-alternatives-for-a-selected-file
#[test]
fn reordered_file_uses_the_fresh_unfiltered_media_index_for_decision_and_playlist() {
    let reordered = identified_movie().replace(
        r#""Media":["#,
        r#""Media":[{"Part":[{"id":2,"key":"/library/parts/2/file.mp4","Stream":[{"id":6,"streamType":1,"codec":"h264"}]}]},{"Part":[]},"#,
    );
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .reply(200, &identified_movie())
        .reply(200, &reordered)
        .reply(200, &audio_decision(r#""id":1,"#));
    let client = connected(&fake);
    let item = key("101");
    let Ok(play) = client.direct_play(&item) else {
        panic!("original file missing")
    };
    let Ok(address) =
        client.alternative_for_file(&item, SESSION, Delivery::ConvertAudio, play.url.as_str())
    else {
        panic!("reordered file refused")
    };
    let Ok(playlist) = url::Url::parse(&address) else {
        panic!("invalid playlist URL")
    };
    assert_eq!(fake.sent.borrow().len(), 4, "accepted decision stays open");
    assert_eq!(fake.request(2).url.path(), "/library/metadata/101");
    assert_eq!(
        fake.request(3).url.path(),
        "/video/:/transcode/universal/decision"
    );
    assert_eq!(playlist.path(), "/video/:/transcode/universal/start.m3u8");
    assert_eq!(fake.request(3).url.query(), playlist.query());
    let query = playlist.query().unwrap_or_default();
    assert_eq!(value(query, "mediaIndex").as_deref(), Some("2"));
    assert_eq!(value(query, "partIndex").as_deref(), Some("0"));
    assert!(
        value(query, "X-Plex-Client-Profile-Extra")
            .is_some_and(|profile| profile.contains("videoCodec=hevc&audioCodec=aac"))
    );
}

/// Plex serializes a numeric metadata ID as a decimal string in its HLS response.
// spec: docs/specs/plex-source.spec.md#server-alternatives-for-a-selected-file
#[test]
fn plex_decision_can_stringify_the_same_part_number() {
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .reply(200, &identified_movie())
        .reply(200, &audio_decision(r#""id":"1","#));
    let client = connected(&fake);
    let file = format!("{LOCAL}/library/parts/1/2/file.mkv");
    assert!(
        client
            .alternative_for_file(&key("101"), SESSION, Delivery::ConvertAudio, &file)
            .is_ok()
    );
    assert_eq!(fake.sent.borrow().len(), 3);
}

/// File resolution uses the entire safe first-part URL and requires a valid ID.
// spec: docs/specs/plex-source.spec.md#server-alternatives-for-a-selected-file
#[test]
fn stale_foreign_or_unidentified_files_never_start_a_session() {
    let file = format!("{LOCAL}/library/parts/1/2/file.mkv");
    for (metadata, locator) in [
        (
            identified_movie(),
            format!("{LOCAL}/library/parts/1/3/file.mkv"),
        ),
        (
            identified_movie(),
            "https://other.example/library/parts/1/2/file.mkv".to_owned(),
        ),
        (
            identified_movie().replace(r#""Part":["#, r#""Part":[{},"#),
            file.clone(),
        ),
        (
            identified_movie().replacen(r#""id":1"#, r#""id":0"#, 1),
            file.clone(),
        ),
        (MOVIE.to_owned(), file),
    ] {
        let fake = FakeTransport::default()
            .reply(200, &identity_reply("abc123"))
            .reply(200, &metadata);
        let client = connected(&fake);
        assert!(matches!(
            client.alternative_for_file(&key("101"), SESSION, Delivery::ConvertAudio, &locator),
            Err(PlexError::NoAlternative)
        ));
        assert_eq!(fake.sent.borrow().len(), 2, "probe and metadata only");
    }
}

/// A matching stream profile alone cannot authorize a different file.
// spec: docs/specs/plex-source.spec.md#server-alternatives-for-a-selected-file
#[test]
fn a_decision_for_another_or_unknown_part_stops_the_session_once() {
    let file = format!("{LOCAL}/library/parts/1/2/file.mkv");
    for fields in [
        r#""id":2,"#,
        r#""id":"2","#,
        r#""id":"01","#,
        r#""id":"+1","#,
        r#""id":" 1","#,
        r#""id":"1.0","#,
        r#""id":"18446744073709551616","#,
        r#""id":0,"#,
        "",
    ] {
        let fake = FakeTransport::default()
            .reply(200, &identity_reply("abc123"))
            .reply(200, &identified_movie())
            .reply(200, &audio_decision(fields))
            .reply(500, "");
        let client = connected(&fake);
        assert!(matches!(
            client.alternative_for_file(&key("101"), SESSION, Delivery::ConvertAudio, &file),
            Err(PlexError::NoAlternative)
        ));
        assert_eq!(fake.sent.borrow().len(), 4);
        let stop = fake.request(3);
        assert_eq!(stop.url.path(), "/video/:/transcode/universal/stop");
        assert_eq!(
            stop.url.query(),
            Some(format!("session={SESSION}").as_str())
        );
    }
}
