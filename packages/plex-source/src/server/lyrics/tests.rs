//! Timed lyric selection and validation against a scripted transport.

use crate::server::tests::{connected, identity_reply, key};
use crate::transport::fake::FakeTransport;
use crate::{PlexError, TOKEN_HEADER};

/// Track 201 lasting 200 s whose direct part lists audio, then lyric streams 31 and 32.
const TRACK: &str = r#"{"MediaContainer":{"Metadata":[{"ratingKey":"201","title":"Song","type":"track","duration":200000,"Media":[{"Part":[{"key":"/library/parts/9/1/song.flac","Stream":[{"id":30,"streamType":2,"codec":"flac"},{"id":31,"streamType":4,"codec":"lrc","key":"/library/streams/31"},{"id":32,"streamType":4,"codec":"txt","key":"/library/streams/32"}]}]}]}]}}"#;

/// Track 201 whose part lists `streams`.
fn track(streams: &str) -> String {
    format!(
        r#"{{"MediaContainer":{{"Metadata":[{{"ratingKey":"201","title":"Song","type":"track","duration":200000,"Media":[{{"Part":[{{"key":"/library/parts/9/1/song.flac","Stream":[{streams}]}}]}}]}}]}}}}"#
    )
}

/// A lyric stream reply with `timed` and `lines`.
fn lyrics(timed: bool, lines: &str) -> String {
    format!(r#"{{"MediaContainer":{{"Lyrics":[{{"timed":{timed},"Line":[{lines}]}}]}}}}"#)
}

/// Fetches track 201's lyrics through a client whose replies follow the probe.
fn fetch(replies: &[(u16, &str)]) -> (Result<Vec<(u64, String)>, PlexError>, FakeTransport) {
    let fake = replies.iter().fold(
        FakeTransport::default().reply(200, &identity_reply("abc123")),
        |fake, (status, body)| fake.reply(*status, body),
    );
    let result = connected(&fake).timed_lyrics(&key("201"));
    (result, fake)
}

#[test]
fn timed_lines_come_from_the_first_lyric_stream_in_order() {
    let body = lyrics(
        true,
        r#"{"startOffset":0,"Span":[{"text":"  First "},{"text":"line\t"}]},{"startOffset":1500,"Span":[]},{"startOffset":1500,"Span":[{"text":"Same\u0007 time"}]},{"startOffset":200000,"Span":[{}]}"#,
    );
    let (result, fake) = fetch(&[(200, TRACK), (200, &body)]);
    let Ok(lines) = result else {
        panic!("lyrics failed")
    };
    assert_eq!(
        lines,
        vec![
            (0, "First line".to_owned()),
            (1500, String::new()),
            (1500, "Same time".to_owned()),
            (200_000, String::new()),
        ]
    );
    assert_eq!(fake.request(1).url.path(), "/library/metadata/201");
    let stream = fake.request(2);
    assert_eq!(stream.url.path(), "/library/streams/31");
    assert_eq!(stream.url.query(), None, "no token or option in the URL");
    assert_eq!(
        fake.header(2, TOKEN_HEADER).as_deref(),
        Some("server-secret")
    );
    assert_eq!(
        fake.header(2, "Accept").as_deref(),
        Some("application/json")
    );
}

#[test]
fn untimed_absent_or_unserved_lyrics_return_no_lines_without_fabricated_timings() {
    let untimed = lyrics(false, r#"{"Span":[{"text":"Words"}]}"#);
    let empty = r#"{"MediaContainer":{}}"#;
    for (status, body) in [(200, untimed.as_str()), (200, empty), (404, "")] {
        let (result, fake) = fetch(&[(200, TRACK), (status, body)]);
        assert!(
            matches!(result.as_deref(), Ok([])),
            "status {status} {body}"
        );
        assert_eq!(fake.sent.borrow().len(), 3);
    }

    let without = track(r#"{"id":30,"streamType":2,"codec":"flac"}"#);
    let (result, fake) = fetch(&[(200, &without)]);
    assert!(matches!(result.as_deref(), Ok([])));
    assert_eq!(fake.sent.borrow().len(), 2, "no stream request");
}

#[test]
fn invalid_timings_and_sizes_reject_the_whole_response() {
    let long = "x".repeat(1_001);
    let many = vec![r#"{"startOffset":1}"#; 5_001].join(",");
    let cases = [
        r#"{"startOffset":2000},{"startOffset":1999}"#.to_owned(),
        r#"{"startOffset":0},{"Span":[{"text":"no start"}]}"#.to_owned(),
        r#"{"startOffset":-1}"#.to_owned(),
        r#"{"startOffset":200001}"#.to_owned(),
        format!(r#"{{"startOffset":0,"Span":[{{"text":"{long}"}}]}}"#),
        many,
    ];
    for lines in &cases {
        let body = lyrics(true, lines);
        let (result, _) = fetch(&[(200, TRACK), (200, &body)]);
        assert!(
            matches!(result, Err(PlexError::Malformed(_))),
            "accepted {lines:.60}"
        );
    }
    let (result, _) = fetch(&[(200, TRACK), (200, "not json")]);
    assert!(matches!(result, Err(PlexError::Malformed("lyrics"))));
}

#[test]
fn the_row_must_be_the_requested_track_with_a_direct_part() {
    let other = TRACK.replace(r#""ratingKey":"201""#, r#""ratingKey":"202""#);
    let movie = TRACK.replace(r#""type":"track""#, r#""type":"movie""#);
    for body in [&other, &movie] {
        let (result, fake) = fetch(&[(200, body)]);
        assert!(matches!(result, Err(PlexError::Malformed("metadata item"))));
        assert_eq!(fake.sent.borrow().len(), 2);
    }
    let unsafe_part = TRACK.replace("/library/parts/9/1/song.flac", "/library/parts/../x");
    let (result, _) = fetch(&[(200, &unsafe_part)]);
    assert!(matches!(result, Err(PlexError::NoDirectPlay)));
    let (result, _) = fetch(&[(200, r#"{"MediaContainer":{"Metadata":[]}}"#)]);
    assert!(matches!(result, Err(PlexError::Malformed("metadata item"))));
    let (result, _) = fetch(&[(404, "")]);
    assert!(matches!(result, Err(PlexError::NotFound)));
}

#[test]
fn only_the_canonical_path_of_the_lyric_stream_is_requested() {
    let keys = [
        r#""key":"/library/streams/99""#,
        r#""key":"/library/streams/31?x=1""#,
        r#""key":"/library/streams/31/../32""#,
        r#""key":"https://elsewhere.example/library/streams/31""#,
        r#""key":"/library/parts/31""#,
        "",
    ];
    for replacement in keys {
        let body = TRACK.replace(
            r#","key":"/library/streams/31""#,
            &format!(",{replacement}"),
        );
        let body = body.replace(",,", ",").replace(",}", "}");
        let (result, fake) = fetch(&[(200, &body)]);
        assert!(
            matches!(result, Err(PlexError::Malformed("lyric stream"))),
            "accepted {replacement}"
        );
        assert_eq!(fake.sent.borrow().len(), 2, "requested {replacement}");
    }
}

#[test]
fn request_failures_propagate() {
    let (result, _) = fetch(&[(200, TRACK), (401, "")]);
    assert!(matches!(result, Err(PlexError::Unauthorized)));
    let (result, _) = fetch(&[(200, TRACK), (500, "")]);
    assert!(matches!(result, Err(PlexError::Http { status: 500 })));
    let (result, _) = fetch(&[(403, "")]);
    assert!(matches!(result, Err(PlexError::Unauthorized)));
}

/// spec: docs/specs/plex-source.spec.md#timed-lyrics
#[test]
fn zero_part_duration_does_not_hide_the_known_track_end() {
    let data = TRACK.replace(r#""Stream":["#, r#""duration":0,"Stream":["#);
    let late = lyrics(true, r#"{"startOffset":200001,"Span":[]}"#);
    let (result, _) = fetch(&[(200, &data), (200, &late)]);
    assert!(matches!(result, Err(PlexError::Malformed("lyric timing"))));
}

/// spec: docs/specs/plex-source.spec.md#timed-lyrics
#[test]
fn missing_id_on_first_lyric_stream_cannot_redirect_to_a_later_one() {
    let data = TRACK.replace(r#""id":31,"#, "");
    let (result, fake) = fetch(&[(200, &data)]);
    assert!(matches!(result, Err(PlexError::Malformed("lyric stream"))));
    assert_eq!(fake.sent.borrow().len(), 2);
}
