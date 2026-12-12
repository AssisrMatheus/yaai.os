//! Direct versions against a scripted transport: distinct sources, duplicates, rejected rows, heights and tracks.

use url::Url;

use crate::server::tests::{LOCAL, connected, identity_reply, key};
use crate::transport::fake::FakeTransport;
use crate::{PlexError, TOKEN_HEADER};

/// Movie 101 with a 4K and a 1080p file, each with its own tracks, a duplicate of the 4K part and rows that
/// cannot play directly.
const MOVIE: &str = r#"{"MediaContainer":{"Metadata":[{"ratingKey":"101","title":"Arrival","type":"movie","viewOffset":5000,"Media":[
{"height":2160,"videoCodec":"hevc","container":"mkv","Part":[{"key":"/library/parts/1/a.mkv","size":9,"Stream":[{"id":1,"streamType":1,"colorTrc":"smpte2084"},{"id":2,"streamType":2,"codec":"truehd","languageCode":"eng","default":true},{"id":3,"streamType":3,"codec":"srt","languageCode":"eng"},{"id":4,"streamType":3,"codec":"pgs"}]}]},
{"height":720,"Part":[{"key":"/library/parts/1/a.mkv"}]},
{"height":1080,"Part":[]},
{"height":1080,"Part":[{"key":"https://evil.example/library/parts/2/b.mp4"}]},
{"height":1080,"Part":[{"key":"/library/parts/../../x"}]},
{"height":1080,"videoCodec":"h264","container":"mp4","Part":[{"key":"/library/parts/2/b.mp4","Stream":[{"id":11,"streamType":1},{"id":12,"streamType":2,"codec":"aac","languageCode":"fra"},{"id":13,"streamType":3,"codec":"ass","key":"/library/streams/13"}]}]}
]}]}}"#;

/// A movie row whose versions carry `heights` as raw JSON values, each with its own part.
fn heights(heights: &[&str]) -> String {
    let media: Vec<String> = heights
        .iter()
        .enumerate()
        .map(|(index, height)| {
            format!(r#"{{"height":{height},"Part":[{{"key":"/library/parts/{index}/f.mkv"}}]}}"#)
        })
        .collect();
    format!(
        r#"{{"MediaContainer":{{"Metadata":[{{"ratingKey":"101","title":"Arrival","type":"movie","Media":[{}]}}]}}}}"#,
        media.join(",")
    )
}

/// Audio identifiers, then subtitle identifiers with their sidecar addresses.
type Tracks = (Vec<u64>, Vec<(u64, Option<String>)>);

#[test]
fn versions_keep_distinct_sources_in_order_with_their_own_tracks() {
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .reply(200, MOVIE)
        .reply(200, MOVIE);
    let client = connected(&fake);
    let Ok((item, versions)) = client.play_versions(&key("101")) else {
        panic!("versions failed")
    };
    assert_eq!(fake.sent.borrow().len(), 2, "one request after the probe");
    assert_eq!(fake.request(1).url.path(), "/library/metadata/101");
    assert_eq!(
        fake.header(1, TOKEN_HEADER).as_deref(),
        Some("server-secret")
    );
    assert_eq!((item.key.as_str(), item.title.as_str()), ("101", "Arrival"));

    let summary: Vec<(Option<u32>, String)> = versions
        .iter()
        .map(|(height, play)| (*height, play.url.to_string()))
        .collect();
    assert_eq!(
        summary,
        [
            (Some(2160), format!("{LOCAL}/library/parts/1/a.mkv")),
            (Some(1080), format!("{LOCAL}/library/parts/2/b.mp4")),
        ]
    );
    let Ok(first) = client.direct_play(&key("101")) else {
        panic!("direct play failed")
    };
    assert_eq!(versions.first().map(|(_, play)| play), Some(&first));

    let tracks: Vec<Tracks> = versions
        .iter()
        .map(|(_, play)| {
            (
                play.audio.iter().map(|a| a.id).collect(),
                play.subtitles
                    .iter()
                    .map(|s| (s.id, s.external.as_ref().map(Url::to_string)))
                    .collect(),
            )
        })
        .collect();
    assert_eq!(
        tracks,
        [
            (vec![2], vec![(3, None)]),
            (
                vec![12],
                vec![(13, Some(format!("{LOCAL}/library/streams/13")))]
            ),
        ]
    );
    let Some((_, second)) = versions.get(1) else {
        panic!("second version missing")
    };
    assert_eq!(
        (
            second.container.as_deref(),
            second.video_codec.as_deref(),
            second.resume
        ),
        (Some("mp4"), Some("h264"), first.resume)
    );
}

#[test]
fn versions_treat_unusable_heights_as_unknown() {
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .reply(
            200,
            &heights(&[
                "720",
                "0",
                "-1",
                r#""1080""#,
                "null",
                "4294967296",
                "4294967295",
            ]),
        );
    let client = connected(&fake);
    let Ok((_, versions)) = client.play_versions(&key("101")) else {
        panic!("versions failed")
    };
    let found: Vec<Option<u32>> = versions.iter().map(|(height, _)| *height).collect();
    assert_eq!(
        found,
        [Some(720), None, None, None, None, None, Some(u32::MAX)]
    );
}

#[test]
fn versions_stop_after_thirty_two() {
    let raw: Vec<String> = (1..=40).map(|h| h.to_string()).collect();
    let raw: Vec<&str> = raw.iter().map(String::as_str).collect();
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .reply(200, &heights(&raw));
    let client = connected(&fake);
    let Ok((_, versions)) = client.play_versions(&key("101")) else {
        panic!("versions failed")
    };
    assert_eq!(versions.len(), 32);
    assert_eq!(versions.last().map(|(height, _)| *height), Some(Some(32)));
}

#[test]
fn versions_share_play_item_failures() {
    let none = r#"{"MediaContainer":{"Metadata":[{"ratingKey":"101","title":"A","Media":[{"Part":[{"key":"/elsewhere/1"}]}]}]}}"#;
    let other = r#"{"MediaContainer":{"Metadata":[{"ratingKey":"102","title":"B","Media":[{"Part":[{"key":"/library/parts/1/f.mkv"}]}]}]}}"#;
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .reply(200, none)
        .reply(200, other)
        .reply(200, r#"{"MediaContainer":{"size":0}}"#)
        .reply(401, "");
    let client = connected(&fake);
    assert!(matches!(
        client.play_versions(&key("101")),
        Err(PlexError::NoDirectPlay)
    ));
    assert!(matches!(
        client.play_versions(&key("101")),
        Err(PlexError::Malformed("metadata item"))
    ));
    assert!(matches!(
        client.play_versions(&key("101")),
        Err(PlexError::NotFound)
    ));
    assert!(matches!(
        client.play_versions(&key("101")),
        Err(PlexError::Unauthorized)
    ));
}
