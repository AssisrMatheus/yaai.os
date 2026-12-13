//! Wire, paging, selection and error tests against a scripted transport.

use std::time::Duration;

use url::Url;

use super::{DynamicRange, Item, ItemKind, LibraryKind, PlaybackState, PlexServerClient};
use crate::account::{Connection, PlexServer};
use crate::transport::fake::FakeTransport;
use crate::transport::{TransportError, TransportFailure};
use crate::{ClientIdentity, ItemKey, LibraryKey, PlexError, ServerToken};

/// The server's local origin.
pub(super) const LOCAL: &str = "https://10-0-0-2.abc123.plex.direct:32400";

pub(super) fn identity() -> ClientIdentity {
    let Ok(identity) =
        ClientIdentity::new("yaai.os", "0.1.0", "device-1", "Living room", "Android")
    else {
        panic!("identity rejected");
    };
    identity
}

fn url(raw: &str) -> Url {
    let Ok(url) = Url::parse(raw) else {
        panic!("bad url {raw}")
    };
    url
}

fn server(uris: &[&str]) -> PlexServer {
    let Ok(token) = ServerToken::new("server-secret") else {
        panic!("token rejected")
    };
    PlexServer {
        machine_id: "abc123".to_owned(),
        name: "Basement".to_owned(),
        owned: true,
        version: None,
        token,
        connections: uris
            .iter()
            .map(|uri| Connection {
                uri: url(uri),
                local: true,
                relay: false,
            })
            .collect(),
    }
}

pub(super) fn identity_reply(machine: &str) -> String {
    format!(r#"{{"MediaContainer":{{"machineIdentifier":"{machine}"}}}}"#)
}

/// A client already connected to [`LOCAL`]; the first scripted reply answers the probe.
pub(super) fn connected(fake: &FakeTransport) -> PlexServerClient<&FakeTransport> {
    let Ok(client) = PlexServerClient::select(identity(), fake, &server(&[LOCAL])) else {
        panic!("selection failed");
    };
    client
}

pub(super) fn key(raw: &str) -> ItemKey {
    let Ok(key) = ItemKey::new(raw) else {
        panic!("bad key")
    };
    key
}

#[test]
fn selection_skips_dead_and_foreign_connections_without_sending_the_token() {
    let fake = FakeTransport::default()
        .fail(TransportError::new(TransportFailure::Connect))
        .reply(200, &identity_reply("someone-else"))
        .reply(200, &identity_reply("abc123"));
    let uris = [
        "https://dead.plex.direct:32400",
        "https://other.plex.direct:32400",
        LOCAL,
    ];
    let Ok(client) = PlexServerClient::select(identity(), &fake, &server(&uris)) else {
        panic!("selection failed");
    };
    assert_eq!(client.connection().as_str(), format!("{LOCAL}/"));
    assert_eq!(fake.request(2).url.as_str(), format!("{LOCAL}/identity"));
    assert_eq!(fake.request(0).timeout, Duration::from_secs(4));
    for index in 0..3 {
        assert_eq!(
            fake.header(index, "X-Plex-Token"),
            None,
            "probe {index} carried the token"
        );
    }
}

#[test]
fn selection_reports_no_reachable_connection() {
    let fake = FakeTransport::default()
        .reply(500, "")
        .reply(200, "not json");
    let uris = ["https://a.plex.direct:32400", "https://b.plex.direct:32400"];
    assert!(matches!(
        PlexServerClient::select(identity(), &fake, &server(&uris)),
        Err(PlexError::NoReachableConnection)
    ));
}

#[test]
fn libraries_keep_valid_sections_and_map_unknown_types_to_other() {
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .reply(200, include_str!("../../tests/fixtures/sections.json"));
    let client = connected(&fake);
    let Ok(libraries) = client.libraries() else {
        panic!("libraries failed")
    };
    let summary: Vec<(&str, &str, LibraryKind)> = libraries
        .iter()
        .map(|l| (l.key.as_str(), l.title.as_str(), l.kind))
        .collect();
    assert_eq!(
        summary,
        [
            ("1", "Films", LibraryKind::Movie),
            ("2", "TV", LibraryKind::Show),
            ("3", "Music", LibraryKind::Artist),
            ("4", "Clips", LibraryKind::Other),
        ]
    );
    let request = fake.request(1);
    assert_eq!(request.url.as_str(), format!("{LOCAL}/library/sections"));
    assert_eq!(
        fake.header(1, "X-Plex-Token").as_deref(),
        Some("server-secret")
    );
    assert!(!request.url.as_str().contains("secret"));
}

#[test]
fn library_pages_advance_by_raw_rows_and_stop_at_total() {
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .reply(
            200,
            include_str!("../../tests/fixtures/library-page-1.json"),
        )
        .reply(
            200,
            include_str!("../../tests/fixtures/library-page-2.json"),
        );
    let client = connected(&fake);
    let Ok(library) = LibraryKey::new("1") else {
        panic!("bad key")
    };

    let Ok(first) = client.library_page(&library, 0) else {
        panic!("page 1 failed")
    };
    assert_eq!(first.next_offset, Some(3), "the dropped row still counts");
    assert_eq!(first.total, Some(5));
    let titles: Vec<&str> = first.items.iter().map(|i| i.title.as_str()).collect();
    assert_eq!(titles, ["Arrival", "Heat"]);
    assert_eq!(fake.request(1).url.path(), "/library/sections/1/all");
    assert_eq!(fake.request(1).url.query(), Some("includeGuids=1"));
    assert_eq!(
        fake.header(1, "X-Plex-Container-Start").as_deref(),
        Some("0")
    );
    assert_eq!(
        fake.header(1, "X-Plex-Container-Size").as_deref(),
        Some("50")
    );

    let Some(arrival) = first.items.first() else {
        panic!("no item")
    };
    assert_eq!(arrival.key.as_str(), "101");
    assert_eq!(arrival.kind, ItemKind::Movie);
    assert_eq!(arrival.year, Some(2016));
    assert_eq!(arrival.summary.as_deref(), Some("A linguist."));
    assert_eq!(arrival.duration, Some(Duration::from_mins(116)));
    assert_eq!(arrival.resume, Some(Duration::from_mins(20)));
    assert!(!arrival.watched);
    assert_eq!(
        arrival.thumb.as_ref().map(Url::as_str),
        Some(format!("{LOCAL}/library/metadata/101/thumb/1700000000").as_str())
    );
    assert_eq!(
        arrival.art, None,
        "artwork off the chosen server is dropped"
    );

    let Some(heat) = first.items.get(1) else {
        panic!("no item")
    };
    assert_eq!(
        (heat.year, heat.duration, heat.resume),
        (None, None, None),
        "zero is absence"
    );
    assert!(heat.watched);
    assert_eq!(heat.thumb, None, "traversal is dropped");

    let Ok(second) = client.library_page(&library, 3) else {
        panic!("page 2 failed")
    };
    assert_eq!(second.next_offset, None);
    assert_eq!(second.items.len(), 2);
    assert_eq!(second.items.get(1).map(|i| i.kind), Some(ItemKind::Other));
    assert_eq!(
        fake.header(2, "X-Plex-Container-Start").as_deref(),
        Some("3")
    );
}

#[test]
fn library_page_stops_on_empty_page_and_rejects_offset_mismatch() {
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .reply(200, r#"{"MediaContainer":{"size":0,"offset":50}}"#)
        .reply(200, r#"{"MediaContainer":{"size":1,"offset":0,"Metadata":[{"ratingKey":"1","title":"A"}]}}"#);
    let client = connected(&fake);
    let Ok(library) = LibraryKey::new("1") else {
        panic!("bad key")
    };
    let Ok(empty) = client.library_page(&library, 50) else {
        panic!("empty page failed")
    };
    assert_eq!((empty.items.len(), empty.next_offset), (0, None));
    assert!(matches!(
        client.library_page(&library, 50),
        Err(PlexError::Malformed("page offset"))
    ));
}

/// spec: docs/specs/plex-source.spec.md#library-pages
#[test]
fn collections_use_the_collection_rating_key_and_keep_member_resolution() {
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .reply(
            200,
            r#"{"MediaContainer":{"totalSize":2,"Metadata":[
            {"ratingKey":"9","type":"collection","title":"Saga"},
            {"ratingKey":"10","type":"movie","title":"Unrelated"}
        ]}}"#,
        )
        .reply(
            200,
            r#"{"MediaContainer":{"totalSize":1,"Metadata":[
            {"ratingKey":"11","type":"movie","title":"Film","Media":[{"height":1080}]}
        ]}}"#,
        );
    let client = connected(&fake);
    let groups = client.collections(0).expect("collection listing");
    assert_eq!(groups.items.len(), 1);
    let members = client
        .collection_members(&groups.items[0].key, 0)
        .expect("members");
    assert_eq!(members.items[0].height, Some(1080));
    assert_eq!(fake.request(1).url.query(), Some("type=18&includeGuids=1"));
    assert_eq!(
        fake.request(2).url.path(),
        "/library/collections/9/children"
    );
}

/// Mixed rows exercise each filter even if the server ignores it.
// spec: docs/specs/plex-source.spec.md#recent-watched-and-music
#[test]
fn discovery_preserves_raw_paging_and_item_identity_across_library_filters() {
    let rows = r#"{"MediaContainer":{"offset":5,"totalSize":20,"Metadata":[
        {"ratingKey":"11","title":"Pilot","type":"episode","viewCount":2,"grandparentRatingKey":"12",
         "Guid":[{"id":"tvdb://123"}],"grandparentGuid":"imdb://tt9999999"},
        {"ratingKey":"12","title":"Series","type":"show","viewCount":2},
        {"ratingKey":"../13","title":"Broken","type":"movie","viewCount":1},
        {"ratingKey":"14","title":"Song","type":"track","viewCount":1,
         "Guid":[{"id":"tvdb://123"}],"thumb":"/library/metadata/14/thumb"},
        null,
        {"ratingKey":"15","title":"Film","type":"movie","viewCount":0,"Collection":[{"id":35}]}
    ]}}"#;
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .reply(200, rows)
        .reply(200, rows)
        .reply(200, rows);
    let client = connected(&fake);
    let Ok(recent) = client.recent(5) else {
        panic!("recent listing failed")
    };
    let Ok(watched) = client.watched(5) else {
        panic!("watched listing failed")
    };
    let Ok(music) = client.music(5) else {
        panic!("music listing failed")
    };
    let [episode, movie] = recent.items.as_slice() else {
        panic!("expected only the episode and movie")
    };
    assert_eq!(episode.key, key("11"));
    assert_eq!(episode.playback_group, Some(key("12")));
    assert_eq!(movie.playback_group, Some(key("35")));
    assert_eq!(episode.tvdb.as_deref(), Some("123"));
    assert_eq!(episode.imdb, None);
    assert_eq!(movie.key, key("15"));
    assert_eq!(watched.items, std::slice::from_ref(episode));
    let [track] = music.items.as_slice() else {
        panic!("expected only the track")
    };
    assert_eq!(track.key, key("14"));
    assert_eq!(track.tvdb, None);
    assert_eq!(
        track.thumb,
        Some(url(&format!("{LOCAL}/library/metadata/14/thumb")))
    );
    for (index, page, query) in [
        (1, recent, "type=1,4&sort=addedAt:desc"),
        (2, watched, "type=1,4&sort=lastViewedAt:desc&unwatched=0"),
        (3, music, "type=10&sort=addedAt:desc"),
    ] {
        assert_eq!((page.next_offset, page.total), (Some(11), Some(20)));
        assert_eq!(
            fake.request(index).url.as_str(),
            format!("{LOCAL}/library/all?{query}&includeGuids=1")
        );
        assert_eq!(
            fake.header(index, "X-Plex-Container-Start").as_deref(),
            Some("5")
        );
        assert_eq!(
            fake.header(index, "X-Plex-Container-Size").as_deref(),
            Some("50")
        );
    }
}

/// A failed request must stay distinguishable from an empty list.
// spec: docs/specs/plex-source.spec.md#recent-watched-and-music
#[test]
fn discovery_propagates_rejection_transport_failure_and_malformed_pages() {
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .reply(403, "")
        .fail(TransportError::new(TransportFailure::Connect))
        .reply(200, r#"{"MediaContainer":{"offset":1}}"#);
    let client = connected(&fake);
    assert!(matches!(client.recent(0), Err(PlexError::Unauthorized)));
    assert!(matches!(client.watched(0), Err(PlexError::Transport(_))));
    assert!(matches!(
        client.music(0),
        Err(PlexError::Malformed("page offset"))
    ));
}

#[test]
fn children_page_a_show_hierarchy() {
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .reply(200, include_str!("../../tests/fixtures/children.json"));
    let client = connected(&fake);
    let Ok(page) = client.children(&key("300"), 0) else {
        panic!("children failed")
    };
    assert_eq!(fake.request(1).url.path(), "/library/metadata/300/children");
    assert_eq!(fake.request(1).url.query(), Some("includeGuids=1"));
    assert_eq!(
        page.next_offset, None,
        "two raw rows reach the total of two"
    );
    let Some(pilot) = page.items.first() else {
        panic!("no episode")
    };
    assert_eq!(
        page.items.len(),
        1,
        "a row with a malformed field drops alone"
    );
    assert_eq!(pilot.kind, ItemKind::Episode);
    assert_eq!(pilot.playback_parent, Some(key("300")));
    assert_eq!(pilot.tvdb.as_deref(), Some("41842"));
    assert_eq!(pilot.index_end, Some(2));
    assert_eq!((pilot.parent_index, pilot.index), (Some(1), Some(1)));
    assert_eq!(pilot.grandparent_title.as_deref(), Some("The Wire"));
    assert_eq!(pilot.parent_title.as_deref(), Some("Season 1"));
}

#[test]
fn search_flattens_hubs_and_drops_related_matches() {
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .reply(200, include_str!("../../tests/fixtures/search.json"));
    let client = connected(&fake);
    let Ok(items) = client.search("  arrival & co ", 10) else {
        panic!("search failed")
    };
    let keys: Vec<&str> = items.iter().map(|i| i.key.as_str()).collect();
    assert_eq!(keys, ["101", "301"]);
    let request = fake.request(1);
    assert_eq!(request.url.path(), "/hubs/search");
    assert_eq!(
        request.url.query(),
        Some("includeGuids=1&query=arrival+%26+co&limit=10")
    );
    let [movie, episode] = items.as_slice() else {
        panic!("unexpected search results")
    };
    assert_eq!(movie.imdb.as_deref(), Some("tt2543164"));
    assert_eq!(movie.tmdb.as_deref(), Some("329865"));
    assert_eq!(movie.edition.as_deref(), Some(" Extended "));
    assert_eq!(movie.version, None);
    assert_eq!(episode.tvdb, None, "a series ID cannot identify an episode");
}

#[test]
fn only_interrupted_search_reads_get_a_single_retry() {
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .fail(TransportError::new(TransportFailure::Other))
        .reply(200, include_str!("../../tests/fixtures/search.json"))
        .fail(TransportError::new(TransportFailure::Connect))
        .fail(TransportError::new(TransportFailure::Connect))
        .fail(TransportError::new(TransportFailure::Timeout))
        .reply(401, "")
        .reply(200, "invalid");
    let client = connected(&fake);
    assert_eq!(client.search("film", 10).unwrap().len(), 2);
    assert_eq!(fake.request(1).url, fake.request(2).url);
    assert!(
        matches!(client.search("film",10),Err(PlexError::Transport(e)) if e.kind==TransportFailure::Connect)
    );
    assert!(
        matches!(client.search("film",10),Err(PlexError::Transport(e)) if e.kind==TransportFailure::Timeout)
    );
    assert!(matches!(
        client.search("film", 10),
        Err(PlexError::Unauthorized)
    ));
    assert!(matches!(
        client.search("film", 10),
        Err(PlexError::Malformed(_))
    ));
}

#[test]
fn search_rejects_bad_input_before_any_request() {
    let fake = FakeTransport::default().reply(200, &identity_reply("abc123"));
    let client = connected(&fake);
    let long = "a".repeat(201);
    for (query, limit) in [("   ", 10), (long.as_str(), 10), ("ok", 0), ("ok", 51)] {
        assert!(matches!(
            client.search(query, limit),
            Err(PlexError::InvalidInput(_))
        ));
    }
    assert_eq!(fake.sent.borrow().len(), 1, "only the probe was sent");
}

/// A broken connection must not empty Home when an immediate reread succeeds.
// spec: docs/specs/plex-source.spec.md#library-pages
#[test]
fn interrupted_resume_retries_once_but_a_refusal_is_final() {
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .fail(TransportError::new(TransportFailure::Other))
        .reply(
            200,
            include_str!("../../tests/fixtures/continue-watching.json"),
        )
        .reply(401, "");
    let client = connected(&fake);
    assert_eq!(client.continue_watching().unwrap().len(), 2);
    assert_eq!(fake.request(1).url, fake.request(2).url);
    assert!(matches!(
        client.continue_watching(),
        Err(PlexError::Unauthorized)
    ));
    assert_eq!(fake.sent.borrow().len(), 4);
}

#[test]
fn continue_watching_returns_resume_positions_in_order() {
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .reply(
            200,
            include_str!("../../tests/fixtures/continue-watching.json"),
        );
    let client = connected(&fake);
    let Ok(items) = client.continue_watching() else {
        panic!("continue watching failed")
    };
    let resume: Vec<(&str, Option<Duration>)> =
        items.iter().map(|i| (i.key.as_str(), i.resume)).collect();
    assert_eq!(
        resume,
        [
            ("301", Some(Duration::from_mins(10))),
            ("101", Some(Duration::from_mins(20)))
        ]
    );
    assert_eq!(fake.request(1).url.path(), "/hubs/continueWatching/items");
    assert_eq!(fake.request(1).url.query(), Some("includeGuids=1"));
    assert_eq!(
        items.first().and_then(|item| item.tvdb.as_deref()),
        Some("41842")
    );
}

#[test]
fn conflicting_or_malformed_evidence_keeps_rows_but_prevents_matching() {
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .reply(200, r#"{"MediaContainer":{"Metadata":[
            {"ratingKey":"1","title":"A","type":"show","Guid":[{"id":"themoviedb://42"},{"id":"tvdb://1"},{"id":"TheTVDB://2"},{"id":"tvdb://1"}]},
            {"ratingKey":"2","title":"B","type":"movie","Guid":[{"id":"tmdb://42"},{"id":"imdb://tt1234567/foo"}]},
            {"ratingKey":"3","title":"C","type":"movie","Guid":[{"id":"tmdb://42"},{"id":123}]},
            {"ratingKey":"4","title":"D","type":"episode","parentIndex":0,"index":1,"indexEnd":-1,"Guid":[{"id":"tmdb://42"}]},
            {"ratingKey":"5","title":"E","type":"movie","editionTitle":" ","Guid":[{"id":"tmdb://42"}]},
            {"ratingKey":"6","title":"F","type":"movie","editionTitle":123,"Guid":[{"id":"tmdb://42"}]},
            {"ratingKey":"7","title":"G","type":"season","Guid":[{"id":"tmdb://42"}]},
            {"ratingKey":"8","title":"H","type":"movie","Guid":[{"id":"tmdb://42"},{"id":" imdb://tt1234567"}]}
        ]}}"#);
    let client = connected(&fake);
    let Ok(items) = client.continue_watching() else {
        panic!("listing failed")
    };
    let [
        show,
        invalid,
        malformed,
        special,
        blank,
        bad_label,
        season,
        bad_scheme,
    ] = items.as_slice()
    else {
        panic!("evidence dropped a row")
    };
    assert_eq!(show.tmdb.as_deref(), Some("42"));
    assert_eq!(show.tvdb.as_deref(), Some(""));
    assert_eq!(invalid.imdb.as_deref(), Some("tt1234567/foo"));
    assert_eq!(invalid.tmdb.as_deref(), Some("42"));
    assert_eq!(malformed.tmdb, None);
    assert_eq!(special.parent_index, Some(0));
    assert_eq!(special.tmdb, None);
    assert_eq!(blank.edition.as_deref(), Some(" "));
    assert_eq!(bad_label.tmdb, None);
    assert_eq!(season.tmdb, None);
    assert_eq!(bad_scheme.tmdb, None);
}

#[test]
fn progress_report_clamps_to_duration_and_carries_session_in_a_header() {
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .reply(200, "");
    let client = connected(&fake);
    let reported = client.report_progress(
        &key("101"),
        PlaybackState::Stopped,
        Duration::from_millis(6_960_040),
        Duration::from_mins(116),
        "session-1",
    );
    assert!(reported.is_ok());
    let request = fake.request(1);
    assert_eq!(request.url.path(), "/:/timeline");
    assert_eq!(
        request.url.query(),
        Some(
            "ratingKey=101&key=%2Flibrary%2Fmetadata%2F101&state=stopped&time=6960000&duration=6960000"
        )
    );
    assert_eq!(
        fake.header(1, "X-Plex-Session-Identifier").as_deref(),
        Some("session-1")
    );
    assert!(matches!(
        client.report_progress(
            &key("1"),
            PlaybackState::Playing,
            Duration::ZERO,
            Duration::ZERO,
            " "
        ),
        Err(PlexError::InvalidInput("session"))
    ));
}

#[test]
fn inv_playback_001_direct_play_returns_part_url_and_text_tracks_only() {
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .reply(200, include_str!("../../tests/fixtures/metadata.json"));
    let client = connected(&fake);
    let Ok(play) = client.direct_play(&key("101")) else {
        panic!("direct play failed")
    };
    assert_eq!(fake.request(1).url.path(), "/library/metadata/101");
    assert_eq!(
        play.url.as_str(),
        format!("{LOCAL}/library/parts/555/1700000000/file.mkv")
    );
    assert!(play.url.query().is_none(), "no token in the stream URL");
    assert_eq!(play.container.as_deref(), Some("mkv"));
    assert_eq!(play.size, Some(40_000_000_000));
    assert_eq!(play.duration, Some(Duration::from_secs(6959)));
    assert_eq!(play.video_codec.as_deref(), Some("hevc"));
    assert_eq!(play.dynamic_range, Some(DynamicRange::Hdr10));

    let audio: Vec<(u64, Option<&str>, Option<u8>, bool)> = play
        .audio
        .iter()
        .map(|a| (a.id, a.language.as_deref(), a.channels, a.default))
        .collect();
    assert_eq!(
        audio,
        [
            (2, Some("eng"), Some(8), true),
            (3, Some("fra"), Some(6), false)
        ]
    );
    assert_eq!(
        play.audio.get(1).and_then(|a| a.title.as_deref()),
        Some("Français")
    );

    let subtitles: Vec<(u64, &str, bool, Option<&str>)> = play
        .subtitles
        .iter()
        .map(|s| {
            (
                s.id,
                s.codec.as_str(),
                s.forced,
                s.external.as_ref().map(Url::as_str),
            )
        })
        .collect();
    let sidecar = format!("{LOCAL}/library/streams/6");
    assert_eq!(
        subtitles,
        [
            (4, "srt", false, None),
            (6, "ass", true, Some(sidecar.as_str()))
        ]
    );
}

#[test]
fn direct_play_detects_dolby_vision_and_audio_only_media() {
    let dovi = r#"{"MediaContainer":{"Metadata":[{"ratingKey":"1","title":"A","viewOffset":93290,"Media":[{"Part":[{"key":"/library/parts/1/2/file.mp4","Stream":[{"id":1,"streamType":1,"colorTrc":"smpte2084","DOVIPresent":true}]}]}]}]}}"#;
    let track = r#"{"MediaContainer":{"Metadata":[{"ratingKey":"2","title":"B","type":"track","Media":[{"container":"flac","Part":[{"key":"/library/parts/2/3/file.flac","Stream":[{"id":1,"streamType":2,"codec":"flac"}]}]}]}]}}"#;
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .reply(200, dovi)
        .reply(200, track);
    let client = connected(&fake);
    let Ok(video) = client.direct_play(&key("1")) else {
        panic!("video failed")
    };
    assert_eq!(video.resume, Some(Duration::from_millis(93_290)));
    assert_eq!(video.dynamic_range, Some(DynamicRange::DolbyVision));
    let Ok(audio) = client.direct_play(&key("2")) else {
        panic!("audio failed")
    };
    assert_eq!(audio.resume, None);
    assert_eq!(
        (audio.dynamic_range, audio.container.as_deref()),
        (None, Some("flac"))
    );
}

#[test]
fn direct_play_rejects_items_without_a_safe_part() {
    let unsafe_part = r#"{"MediaContainer":{"Metadata":[{"ratingKey":"1","title":"A","Media":[{"Part":[{"key":"https://evil.example/file.mkv"}]},{"Part":[{"key":"/library/parts/../../x"}]},{"Part":[{"key":"/library/parts/.\t./x"}]}]}]}}"#;
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .reply(200, unsafe_part)
        .reply(200, r#"{"MediaContainer":{"size":0}}"#)
        .reply(404, "")
        .reply(401, "");
    let client = connected(&fake);
    assert!(matches!(
        client.direct_play(&key("1")),
        Err(PlexError::NoDirectPlay)
    ));
    assert!(matches!(
        client.direct_play(&key("1")),
        Err(PlexError::NotFound)
    ));
    assert!(matches!(
        client.direct_play(&key("1")),
        Err(PlexError::NotFound)
    ));
    assert!(matches!(
        client.direct_play(&key("1")),
        Err(PlexError::Unauthorized)
    ));
}

/// Opening by key alone returns the fresh row only when the server answers for that exact key.
#[test]
fn play_item_returns_the_fresh_row_for_the_requested_key_only() {
    let track = r#"{"MediaContainer":{"Metadata":[{"ratingKey":"2","title":"Song","type":"track","parentTitle":"Album","grandparentTitle":"Artist","thumb":"/library/metadata/2/thumb/9","viewOffset":4100,"Media":[{"Part":[{"key":"/library/parts/2/3/file.flac"}]}]}]}}"#;
    let other = r#"{"MediaContainer":{"Metadata":[{"ratingKey":"3","title":"Other","type":"track","Media":[{"Part":[{"key":"/library/parts/3/file.flac"}]}]}]}}"#;
    let untitled = r#"{"MediaContainer":{"Metadata":[{"ratingKey":"2","title":" ","type":"track","Media":[{"Part":[{"key":"/library/parts/2/file.flac"}]}]}]}}"#;
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .reply(200, track)
        .reply(200, other)
        .reply(200, untitled)
        .reply(404, "");
    let client = connected(&fake);
    let Ok((item, play)) = client.play_item(&key("2")) else {
        panic!("play item failed")
    };
    assert_eq!(fake.request(1).url.path(), "/library/metadata/2");
    assert_eq!(
        (item.key.as_str(), item.title.as_str(), item.kind),
        ("2", "Song", ItemKind::Track)
    );
    assert_eq!(
        (
            item.grandparent_title.as_deref(),
            item.parent_title.as_deref()
        ),
        (Some("Artist"), Some("Album"))
    );
    assert_eq!(
        item.thumb.as_ref().map(Url::as_str),
        Some(format!("{LOCAL}/library/metadata/2/thumb/9").as_str())
    );
    assert_eq!(play.resume, Some(Duration::from_millis(4100)));
    assert_eq!(
        play.url.as_str(),
        format!("{LOCAL}/library/parts/2/3/file.flac")
    );
    for _ in 0..2 {
        assert!(matches!(
            client.play_item(&key("2")),
            Err(PlexError::Malformed("metadata item"))
        ));
    }
    assert!(matches!(
        client.play_item(&key("2")),
        Err(PlexError::NotFound)
    ));
}

/// Even an unknown duration cannot produce a timeline beyond the supplied end.
#[test]
fn zero_duration_clamps_progress() {
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .reply(200, "");
    let client = connected(&fake);
    assert!(
        client
            .report_progress(
                &key("101"),
                PlaybackState::Stopped,
                Duration::from_secs(3),
                Duration::ZERO,
                "session-1"
            )
            .is_ok()
    );
    assert!(
        fake.request(1)
            .url
            .query_pairs()
            .any(|(k, v)| k == "time" && v == "0")
    );
}

/// Script by address so request scheduling cannot change the result.
/// spec: docs/specs/plex-source.spec.md#server-choice
#[test]
fn concurrent_identity_checks_keep_priority_and_do_not_cross_tiers() {
    use crate::{Request, Response, TOKEN_HEADER, Transport};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Condvar, Mutex};
    #[derive(Clone, Default)]
    struct Probes(Arc<AtomicUsize>, Arc<(Mutex<bool>, Condvar)>);
    impl Transport for Probes {
        fn shared(&self) -> Option<Arc<dyn Transport + Send + Sync>> {
            Some(Arc::new(self.clone()))
        }
        fn send(&self, request: &Request) -> Result<Response, TransportError> {
            if request
                .headers
                .iter()
                .any(|(name, _)| *name == TOKEN_HEADER)
                || request.url.path() != "/identity"
                || request.timeout != Duration::from_secs(4)
                || request.url.host_str() == Some("remote.invalid")
            {
                return Err(TransportError::new(TransportFailure::Other));
            }
            let _ = self.0.fetch_add(1, Ordering::Relaxed);
            if request.url.host_str() == Some("second.invalid") {
                let (lock, wake) = self.1.as_ref();
                let (_guard, timeout) = wake
                    .wait_timeout_while(
                        lock.lock()
                            .unwrap_or_else(std::sync::PoisonError::into_inner),
                        Duration::from_secs(3),
                        |done| !*done,
                    )
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
                if timeout.timed_out() {
                    let _ = self.0.fetch_add(100, Ordering::Relaxed);
                }
            }
            let machine = if request.url.host_str() == Some("wrong.invalid") {
                "foreign"
            } else {
                "abc123"
            };
            Ok(Response {
                status: 200,
                body: identity_reply(machine).into_bytes(),
            })
        }
    }
    let probes = Probes::default();
    let mut machine = server(&[
        "https://wrong.invalid",
        LOCAL,
        "https://second.invalid",
        "https://remote.invalid",
    ]);
    machine.connections.last_mut().expect("remote").local = false;
    let client = PlexServerClient::select(identity(), &probes, &machine).expect("reachable local");
    assert_eq!(client.connection(), &url(LOCAL));
    *probes.1.0.lock().unwrap() = true;
    probes.1.1.notify_all();
    drop(client);
    assert_eq!(probes.0.load(Ordering::Relaxed), 3);
}

/// Only competing local addresses get a fast pass, with ordinary probes on failure.
/// spec: docs/specs/plex-source.spec.md#server-choice
#[test]
fn local_fast_pass_preserves_identity_and_slow_lan_recovery() {
    use crate::{Request, Response, TOKEN_HEADER, Transport};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[derive(Clone, Default)]
    struct Network {
        short: bool,
        reachable: bool,
        attempts: Arc<[AtomicUsize; 2]>,
    }

    impl Transport for Network {
        fn shared(&self) -> Option<Arc<dyn Transport + Send + Sync>> {
            Some(Arc::new(self.clone()))
        }

        fn local_race(&self) -> Option<Arc<dyn Transport + Send + Sync>> {
            Some(Arc::new(Self {
                short: true,
                ..self.clone()
            }))
        }

        fn send(&self, request: &Request) -> Result<Response, TransportError> {
            if request.url.path() != "/identity"
                || request
                    .headers
                    .iter()
                    .any(|(name, _)| *name == TOKEN_HEADER)
            {
                return Err(TransportError::new(TransportFailure::Other));
            }
            let _ = self.attempts[usize::from(self.short)].fetch_add(1, Ordering::Relaxed);
            if self.short && !self.reachable {
                return Err(TransportError::new(TransportFailure::Timeout));
            }
            let id = if request.url.host_str() == Some("wrong.invalid") {
                "foreign"
            } else {
                "abc123"
            };
            Ok(Response {
                status: 200,
                body: identity_reply(id).into_bytes(),
            })
        }
    }

    for (local, count, reachable, expected) in [
        (true, 2, true, [0, 2]),
        (true, 2, false, [2, 2]),
        (false, 2, true, [2, 0]),
        (true, 1, true, [1, 0]),
    ] {
        let net = Network {
            reachable,
            ..Network::default()
        };
        let mut machine = server(&["https://wrong.invalid", LOCAL][2 - count..]);
        for connection in &mut machine.connections {
            connection.local = local;
        }
        let client = PlexServerClient::select(identity(), &net, &machine).expect("verified");
        assert_eq!(client.connection(), &url(LOCAL));
        drop(client);
        assert_eq!(
            net.attempts.each_ref().map(|n| n.load(Ordering::Relaxed)),
            expected
        );
    }
}

/// spec: docs/specs/plex-source.spec.md#library-pages
#[test]
fn search_track_covers_fall_back_only_to_an_album_on_the_same_server() {
    let body = r#"{"MediaContainer":{"Hub":[{"Metadata":[
      {"ratingKey":"1","type":"track","title":"A","parentThumb":"/library/metadata/25/thumb/11"},
      {"ratingKey":"2","type":"track","title":"B","parentThumb":"https://other.invalid","parentRatingKey":"25"},
      {"ratingKey":"3","type":"track","title":"C","parentThumb":"/library/metadata/../../private","parentRatingKey":"25/../26"},
      {"ratingKey":"4","type":"movie","title":"D","parentRatingKey":"25"},
      {"ratingKey":"5","type":"track","title":"E","thumb":"/library/metadata/5/thumb","parentRatingKey":"25"},
      {"ratingKey":"6","type":"track","title":"F","parentThumb":"/library/art/25"}
    ]}]}}"#;
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .reply(200, body);
    let items = connected(&fake).search("album", 10).unwrap();
    let covers: Vec<_> = items
        .iter()
        .map(|i| i.thumb.as_ref().map(Url::path))
        .collect();
    assert_eq!(
        covers,
        [
            Some("/library/metadata/25/thumb/11"),
            Some("/library/metadata/25/thumb"),
            None,
            None,
            Some("/library/metadata/5/thumb"),
            Some("/library/art/25"),
        ]
    );
}

/// Never forward credentials to inherited or malformed logo paths.
// spec: docs/specs/plex-source.spec.md#library-pages
#[test]
fn title_logos_belong_to_one_movie() {
    let fake = FakeTransport::default().reply(200, &identity_reply("abc123"))
        .reply(200, r#"{"MediaContainer":{"Metadata":[
          {"ratingKey":"1","title":"A","type":"movie","Image":[
            {"type":"clearLogo","url":"/library/metadata/11/clearLogo/5"},
            {"type":"clearLogo","url":"/library/metadata/1/clearLogo/5?token=1"},
            {"type":"clearLogo","url":"/library/metadata/1/clearLogo/3"}]},
          {"ratingKey":"2","title":"B","type":"episode","Image":[{"type":"clearLogo","url":"/library/metadata/2/clearLogo"}]},
          {"ratingKey":"3","title":"C","type":"movie","Image":[{"type":"clearLogo","url":"https://other.invalid/library/metadata/3/clearLogo"}]}
        ]}}"#);
    let items = connected(&fake).continue_watching().unwrap();
    let [movie, episode, other] = items.as_slice() else {
        panic!("three titles")
    };
    assert_eq!(
        movie.logo,
        Some(url(&format!("{LOCAL}/library/metadata/1/clearLogo/3")))
    );
    assert_eq!(episode.logo, None);
    assert_eq!(other.logo, None);
}

/// A row carrying only the identity `set_watched` reads.
fn watchable(raw: &str, kind: ItemKind) -> Item {
    Item {
        height: None,
        collection: false,
        playback_parent: None,
        key: key(raw),
        title: "Title".to_owned(),
        kind,
        year: None,
        imdb: None,
        tmdb: None,
        tvdb: None,
        edition: None,
        version: None,
        summary: None,
        duration: None,
        resume: None,
        watched: false,
        parent_title: None,
        grandparent_title: None,
        playback_group: None,
        index: None,
        index_end: None,
        parent_index: None,
        thumb: None,
        art: None,
        logo: None,
    }
}

#[test]
fn set_watched_scrobbles_movies_episodes_and_seasons_and_rejects_other_kinds() {
    for (kind, watched, verb) in [
        (ItemKind::Movie, true, "scrobble"),
        (ItemKind::Episode, false, "unscrobble"),
        (ItemKind::Season, true, "scrobble"),
    ] {
        let fake = FakeTransport::default()
            .reply(200, &identity_reply("abc123"))
            .reply(200, "");
        let client = connected(&fake);
        client
            .set_watched(&watchable("77", kind), watched)
            .expect("scrobble accepted");
        let request = fake.request(1);
        assert_eq!(request.url.path(), format!("/:/{verb}"));
        assert_eq!(
            request.url.query(),
            Some("key=77&identifier=com.plexapp.plugins.library")
        );
        assert_eq!(
            fake.header(1, "X-Plex-Token").as_deref(),
            Some("server-secret")
        );
    }

    let fake = FakeTransport::default().reply(200, &identity_reply("abc123"));
    let client = connected(&fake);
    assert!(matches!(
        client.set_watched(&watchable("5", ItemKind::Show), true),
        Err(PlexError::InvalidInput("watched kind"))
    ));
}

#[test]
fn playback_order_spans_seasons_in_numbered_order_and_rejects_foreign_leaves() {
    let leaves = r#"{"MediaContainer":{"totalSize":5,"Metadata":[
        {"ratingKey":"102","title":"S1E2","type":"episode","grandparentRatingKey":"300","parentIndex":1,"index":2},
        {"ratingKey":"107","title":"Unknown","type":"episode","grandparentRatingKey":"300","parentIndex":1},
        {"ratingKey":"101","title":"S1E1","type":"episode","grandparentRatingKey":"300","parentIndex":1,"index":1},
        {"ratingKey":"104","title":"S2E1","type":"episode","grandparentRatingKey":"300","parentIndex":2,"index":1},
        {"ratingKey":"109","title":"Other show","type":"episode","grandparentRatingKey":"999","parentIndex":1,"index":1}
    ]}}"#;
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .reply(200, leaves);
    let client = connected(&fake);
    let mut episode = watchable("102", ItemKind::Episode);
    episode.playback_group = Some(key("300"));
    let order = client.playback_order(&episode).expect("order");
    let keys: Vec<&str> = order.iter().map(|row| row.key.as_str()).collect();
    assert_eq!(
        keys,
        ["101", "102", "104"],
        "numbered across seasons, no foreign"
    );
    assert_eq!(
        fake.request(1).url.path(),
        "/library/metadata/300/allLeaves",
        "one bounded leaves query, no per-season fan-out"
    );
}

#[test]
fn playback_order_keeps_movie_collection_order_and_verifies_membership() {
    let members = r#"{"MediaContainer":{"totalSize":2,"Metadata":[
        {"ratingKey":"201","title":"First","type":"movie"},
        {"ratingKey":"202","title":"Second","type":"movie"}
    ]}}"#;
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .reply(200, r#"{"MediaContainer":{"totalSize":1,"Metadata":[{"ratingKey":"998","title":"Trilogy","type":"collection","index":77}]}}"#)
        .reply(200, members);
    let client = connected(&fake);
    let mut movie = watchable("201", ItemKind::Movie);
    movie.playback_group = Some(key("77"));
    let order = client.playback_order(&movie).expect("order");
    let keys: Vec<&str> = order.iter().map(|row| row.key.as_str()).collect();
    assert_eq!(keys, ["201", "202"]);
    assert_eq!(
        fake.request(2).url.path(),
        "/library/collections/998/children"
    );
}

#[test]
fn playback_order_without_a_group_or_the_current_leaf_yields_no_line() {
    let fake = FakeTransport::default().reply(200, &identity_reply("abc123"));
    let client = connected(&fake);
    // * No verified series: no request is sent and the line is empty.
    assert_eq!(
        client
            .playback_order(&watchable("102", ItemKind::Episode))
            .expect("order")
            .len(),
        0
    );

    let leaves = r#"{"MediaContainer":{"totalSize":1,"Metadata":[
        {"ratingKey":"101","title":"S1E1","type":"episode","grandparentRatingKey":"300","parentIndex":1,"index":1}
    ]}}"#;
    let fake = FakeTransport::default()
        .reply(200, &identity_reply("abc123"))
        .reply(200, leaves);
    let client = connected(&fake);
    let mut absent = watchable("9999", ItemKind::Episode);
    absent.playback_group = Some(key("300"));
    assert_eq!(
        client.playback_order(&absent).expect("order").len(),
        0,
        "a current item absent from its own show gives no succession"
    );
}
