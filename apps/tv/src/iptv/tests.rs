//! Offline provider contract fixtures.
//! spec: docs/specs/live-tv.spec.md#sources

use super::{Channel, Collection, Source, lineup::playlist, live, schedule, web, xmltv};

/// A duplicated station followed by regional, delayed, numbered and on-demand titles.
const PLAYLIST: &str = r#"#EXTM3U x-tvg-url="guide.xml.gz"
#EXTINF:-1 tvg-id="n.ca" group-title="CA",News HD
one.ts
#EXTINF:-1 tvg-id="news.ca" group-title="CA",NEWS [4K]
two.ts
#EXTINF:-1 group-title="US",News HD
three.ts
#EXTINF:-1 group-title="CA",News +1
four.ts
#EXTINF:-1 group-title="CA",News 2
five.ts
#EXTINF:-1 group-title="VOD, Family",Film, Part 2
/movie/film.mp4
#EXTINF:-1,Unsafe
file:///private
"#;

#[test]
fn station_identity_preserves_regions_numbers_and_time_shifts() {
    let base = web("https://tv.example/list.m3u");
    let channels = base
        .as_ref()
        .and_then(|url| playlist(PLAYLIST.as_bytes(), url, Collection::Live).ok())
        .unwrap_or_default();
    assert_eq!(channels.len(), 4);
    let station = channels.first();
    assert_eq!(station.map(|s| s.variants.len()), Some(2));
    assert_eq!(
        station.and_then(|s| s.guide_url.as_deref()),
        Some("https://tv.example/guide.xml.gz")
    );
    assert_eq!(
        station
            .and_then(|s| s.variants.first())
            .map(|v| v.url.as_str()),
        Some("https://tv.example/two.ts")
    );
    assert!(station.is_some_and(|s| s.guide_ids == ["n.ca", "news.ca"]));
    let movies = base
        .and_then(|url| playlist(PLAYLIST.as_bytes(), &url, Collection::Movies).ok())
        .unwrap_or_default();
    assert_eq!(movies.len(), 1);
    assert_eq!(
        movies.first().map(|m| m.name.as_str()),
        Some("Film, Part 2")
    );
}

#[test]
fn untrusted_urls_and_errors_do_not_expose_secrets() {
    let source = Source {
        url: "file:///example?password=private".into(),
        ..Source::default()
    };
    assert_eq!(live(&source).err().as_deref(), Some("failed"));
    assert!(!format!("{source:?}").contains("private"));
}

#[test]
fn no_configured_schedule_is_a_valid_empty_guide() {
    assert!(schedule(&Source::default(), &[], 0).is_ok_and(|grid| grid.is_empty()));
}

#[test]
fn xmltv_matches_aliases_offsets_and_disjoint_intervals() {
    let xml = r#"<tv>
        <programme channel="N.CA" start="19700101020000 +0100" stop="19700101030000 +0100"><title>Next</title></programme>
        <programme channel="other" start="19700101000000" stop="19700101010000"><title>Elsewhere</title></programme>
        <programme channel="n.ca" start="19700101000000" stop="19700101010000"><title>Now &amp; then</title><desc><![CDATA[First]]></desc></programme>
        <programme channel="n.ca" start="19700101003000" stop="19700101013000"><title>Overlap</title></programme>
        <programme channel="n.ca" start="19691231230000" stop="19700101000000"><title>Ended</title></programme>
    </tv>"#;
    let channels = [Channel {
        id: "news".into(),
        guide_ids: vec!["n.ca".into()],
        ..Channel::default()
    }];
    let grid = xmltv::parse(xml.as_bytes(), &channels, 0).unwrap_or_default();
    let entries = grid.get("news").map_or(&[][..], Vec::as_slice);
    assert_eq!(entries.len(), 2);
    assert_eq!(
        entries
            .first()
            .map(|p| (p.title.as_str(), p.description.as_str(), p.start, p.end)),
        Some(("Now & then", "First", 0, 3600))
    );
    assert_eq!(entries.last().map(|p| p.start), Some(3600));
    assert!(xmltv::parse("<tv>".as_bytes(), &channels, 0).is_err());
}

#[test]
fn region_attributes_and_group_resolution_are_considered_for_large_lists() {
    use std::fmt::Write;
    let mut data = String::from("#EXTM3U\n");
    for station in 0..1_000 {
        for (region, quality) in [("CA", "SD"), ("US", "HD"), ("CA", "UHD")] {
            let _ = writeln!(
                data,
                "#EXTINF:-1 tvg-country=\"{region}\" group-title=\"News {quality}\",Station {station}\n/{station}/{quality}.ts"
            );
        }
    }
    let channels = web("https://tv.example/list")
        .and_then(|base| playlist(data.as_bytes(), &base, Collection::Live).ok())
        .unwrap_or_default();
    assert_eq!(channels.len(), 2_000);
    assert!(channels.iter().step_by(2).all(|station| {
        station.variants.len() == 2
            && station
                .variants
                .first()
                .is_some_and(|stream| stream.url.ends_with("/UHD.ts"))
    }));
}

#[test]
fn plain_m3u_uses_ordinal_labels_without_leaking_private_urls() {
    let data = b"https://tv.example/live/secret/1.ts\nhttps://tv.example/live/secret/2.ts\n";
    let channels = web("https://tv.example/list")
        .and_then(|url| playlist(data.as_slice(), &url, Collection::Live).ok())
        .unwrap_or_default();
    assert_eq!(channels.len(), 2);
    assert_eq!(channels.last().map(|c| c.name.as_str()), Some("#2"));
    assert!(!format!("{channels:?}").contains("secret"));
}

#[test]
fn provider_headings_supply_context_without_becoming_streams() {
    let data = br#"#EXTM3U
#EXTINF:-1 group-title="VIP" tvg-id="not-a-station",##### 4K SPORTS CHANNELS #####
heading.ts
#EXTINF:-1 group-title="VIP",ESPN SPORTS NEWS 4K
game.ts
#EXTINF:-1 group-title="VIP",### MOVIES ###
heading2.ts
#EXTINF:-1 group-title="VIP",HBO Family HD
movie.ts
#EXTINF:-1 group-title="CA",#2 CBC TORONTO HD
news.ts
"#;
    let rows = web("https://tv.example/list")
        .and_then(|url| playlist(data.as_slice(), &url, Collection::Live).ok())
        .unwrap_or_default();
    let names: Vec<_> = rows
        .iter()
        .map(|row| (row.name.as_str(), row.group.as_str()))
        .collect();
    assert_eq!(
        names,
        [
            ("ESPN Sports News 4K", "VIP · 4K Sports Channels"),
            ("HBO Family HD", "VIP · Movies"),
            ("#2 CBC Toronto HD", "CA")
        ]
    );
}

#[test]
fn filters_prefer_explicit_country_and_language_without_guessing() {
    let data = br#"#EXTM3U
#EXTINF:-1 group-title="US | NEWS" tvg-country="CAN" tvg-language="FR",US: ABC
one.ts
#EXTINF:-1 group-title="VIP",### SPORTS ###
heading.ts
#EXTINF:-1 group-title="VIP",UK: SPORT ONE
two.ts
#EXTINF:-1 group-title="BR | MOVIES",Station 3
three.ts
#EXTINF:-1 group-title="35",TV No Country
four.ts
"#;
    let rows = web("https://tv.example/list")
        .and_then(|url| playlist(data.as_slice(), &url, Collection::Live).ok())
        .unwrap_or_default();
    let labels: Vec<_> = rows
        .iter()
        .map(|ch| {
            (
                ch.region.as_str(),
                ch.category.as_str(),
                ch.language.as_str(),
            )
        })
        .collect();
    assert_eq!(
        labels,
        [
            ("CA", "News", "fr"),
            ("GB", "Sports", ""),
            ("BR", "Movies", ""),
            ("", "", "")
        ]
    );
}

#[test]
fn compressed_playlist_signature_can_span_network_reads() {
    use std::io::Read;
    let body = flate2::read::GzEncoder::new(PLAYLIST.as_bytes(), flate2::Compression::fast());
    let mut compressed = Vec::new();
    assert!(body.take(4096).read_to_end(&mut compressed).is_ok());
    let tail = compressed.split_off(1);
    let bytes = std::io::Cursor::new(compressed).chain(std::io::Cursor::new(tail));
    let mut result = String::new();
    assert!(
        super::decode_body(bytes)
            .is_ok_and(|mut reader| reader.read_to_string(&mut result).is_ok())
    );
    assert_eq!(result, PLAYLIST);
}

#[test]
fn language_sections_are_explicit_and_stop_at_another_heading() {
    let data = b"#EXTM3U\n#EXTINF:-1,##### ENGLISH #####\n1.ts\n#EXTINF:-1,News\n2.ts\n#EXTINF:-1,##### FRANCE #####\n3.ts\n#EXTINF:-1,France 2\n4.ts\n";
    let rows = web("https://tv.example/list")
        .and_then(|url| playlist(data.as_slice(), &url, Collection::Live).ok())
        .unwrap_or_default();
    assert_eq!(
        rows.iter().map(|c| c.language.as_str()).collect::<Vec<_>>(),
        ["en", ""]
    );
}
