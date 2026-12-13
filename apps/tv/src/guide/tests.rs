//! Replay the same commands and inspect the same projection as the native renderer.
//! spec: docs/specs/live-tv.spec.md#guide

use super::*;
use crate::iptv::Variant;

/// Inject time between half-hour marks.
const NOW: i64 = 2100;

/// Named stations with multiple qualities and non-displayable stream addresses.
fn station(index: usize) -> Channel {
    Channel {
        id: index.to_string(),
        name: format!("Station {index}"),
        group: if index == 1 {
            "Québec".into()
        } else {
            "Local".into()
        },
        variants: ["UHD", "HD"]
            .map(|quality| Variant {
                name: quality.into(),
                url: "private-stream".into(),
            })
            .into(),
        ..Channel::default()
    }
}

/// Stagger two schedules and leave the rest without listings.
fn guide() -> Guide {
    let mut guide = Guide {
        live: Arc::new((0..10).map(station).collect()),
        schedule: Arc::new(Schedule::from([
            (
                "0".into(),
                vec![show("Now", 1800, 3600), show("Next", 3600, 5400)],
            ),
            (
                "1".into(),
                vec![show("Other", 1800, 2700), show("Feature", 2700, 7200)],
            ),
        ])),
        ..Guide::default()
    };
    drive(&mut guide, &["open"]);
    guide
}

/// Build a half-open programme.
fn show(title: &str, start: i64, end: i64) -> Programme {
    Programme {
        title: title.into(),
        description: format!("{title} synopsis"),
        start,
        end,
    }
}

/// Every non-activating input must stay local.
fn drive(g: &mut Guide, events: &[&str]) {
    for event in events {
        assert_eq!(g.update(event, NOW), "", "{event}");
    }
}

/// Across rows, programme boundaries need not align.
#[test]
fn retains_time_and_selects_only_explicitly() {
    let mut g = guide();
    drive(&mut g, &["right", "down"]);
    assert_eq!(g.view(NOW)["detail"]["description"], "Feature synopsis");
    drive(&mut g, &["up", "ok"]);
    assert_eq!(g.view(NOW)["menu"][0]["label"], "notify");
    assert_eq!(g.update("ok", NOW), "save");
    assert_eq!(
        g.prefs.reminders,
        [Reminder {
            id: "0".into(),
            channel: "Station 0".into(),
            title: "Next".into(),
            start: 3600,
            end: 5400
        }]
    );
    assert_eq!(g.view(NOW)["rows"][0]["cells"][1]["reminder"], true);
    drive(&mut g, &["ok"]);
    assert_eq!(g.view(NOW)["menu"][0]["label"], "cancel_notify");
    assert_eq!(g.update("ok", NOW), "save");
    assert_eq!(g.prefs.reminders.len(), 0);
    drive(&mut g, &["back"]);
    assert_eq!(g.update("ok", NOW), "tune:live:0:0");
    assert_eq!(g.view(3600)["detail"]["title"], "Next");
}

/// Saved channels survive profile serialization. Pinning changes order, never stream identity.
#[test]
fn pin_favourites_search_and_versions() {
    let mut g = guide();
    drive(&mut g, &["left", "ok", "down"]);
    assert_eq!(g.update("ok", NOW), "save");
    drive(&mut g, &["down", "ok", "down"]);
    assert_eq!(g.update("ok", NOW), "save");
    drive(&mut g, &["ok", "down", "down"]);
    assert_eq!(g.update("ok", NOW), "save");
    let bytes = serde_json::to_vec(&g.prefs).unwrap();
    let mut restored = guide();
    restored.prefs = serde_json::from_slice(&bytes).unwrap();
    drive(&mut restored, &["open", "up", "ok", "down", "ok"]);
    assert_eq!(restored.view(NOW)["total"], 2);
    assert_eq!(restored.view(NOW)["rows"][0]["pinned"], true);
    drive(
        &mut restored,
        &[
            "query: QUÉBEC ",
            "left",
            "ok",
            "down",
            "down",
            "down",
            "ok",
            "down",
        ],
    );
    assert_eq!(restored.view(NOW)["menu"][1]["value"], "HD");
    assert_eq!(restored.update("ok", NOW), "tune:live:1:1");
}

/// Template reuse and pointer input cannot dispatch a covered control.
#[test]
fn hover_and_modal_do_not_tune() {
    let mut g = guide();
    let view = g.view(NOW);
    let token = view["rows"][1]["cells"][1]["token"].as_str().unwrap();
    drive(&mut g, &[&format!("hover:{token}")]);
    assert_eq!(g.view(NOW)["detail"]["title"], "Feature");
    drive(
        &mut g,
        &[
            &format!("click:{token}"),
            "click:t:5",
            "click:s:1",
            "click:m:200",
        ],
    );
    assert_eq!(g.view(NOW)["menu"][0]["focus"], true);
    drive(&mut g, &["back", "click:p:9999:1800", "hover:s:9999"]);
    assert_eq!(g.view(NOW)["rows"][1]["cells"][1]["focus"], true);
    assert!(!view.to_string().contains("private-stream"));
}

/// Both overlay layouts leave the real player alone.
#[test]
fn compact_and_simple_keep_playing_station() {
    let mut g = guide();
    g.playing = "1".into();
    drive(&mut g, &["compact", "up", "right"]);
    assert_eq!(g.view(NOW)["rows"].as_array().unwrap().len(), 3);
    assert_eq!(g.view(NOW)["rows"][1]["playing"], true);
    assert_eq!(g.update("back", NOW), "close");
    drive(&mut g, &["simple", "up", "right", "down"]);
    assert_eq!(g.view(NOW)["rows"].as_array().unwrap().len(), 8);
    assert_eq!(g.view(NOW)["programmes"][1]["focus"], true);
    assert_eq!(g.view(NOW)["detail"]["title"], "Next");
    drive(&mut g, &["ok", "back", "left", "down"]);
    assert_eq!(g.view(NOW)["rows"][1]["focus"], true);
    assert_eq!(g.update("back", NOW), "close");
}

/// No source or listing is required for navigation. VOD loads only on demand.
#[test]
fn loads_vod_lazily_and_tunes_without_listings() {
    let mut g = guide();
    drive(&mut g, &["down", "down"]);
    assert_eq!(g.update("ok", NOW), "tune:live:2:0");
    drive(&mut g, &["up", "up", "up", "ok", "down", "down"]);
    assert_eq!(g.update("ok", NOW), "vod");
    g.vod = Arc::new(vec![station(0)]);
    drive(&mut g, &["loaded", "down"]);
    assert_eq!(g.view(NOW)["rows"][0]["cells"][0]["title"], "Station 0");
    assert_eq!(g.update("ok", NOW), "tune:vod:0:0");
}

/// Bound output for both axes on a large catalogue.
#[test]
fn limits_native_projection() {
    let mut g = Guide {
        live: Arc::new((0..20_000).map(station).collect()),
        schedule: Arc::new(Schedule::from([(
            "0".into(),
            (2100..9999)
                .map(|t| show("Short", t, t.saturating_add(1)))
                .collect(),
        )])),
        ..Guide::default()
    };
    drive(&mut g, &["open"]);
    for _ in 0..50 {
        drive(&mut g, &["right"]);
    }
    let projection = g.view(NOW);
    assert_eq!(projection["total"], 20_000);
    assert_eq!(projection["rows"].as_array().unwrap().len(), 3);
    let cells = projection["rows"][0]["cells"].as_array().unwrap();
    assert!(cells.len() <= 16);
    assert!(
        cells
            .iter()
            .any(|c| c["focus"] == true && c["start"] == 2150)
    );
    drive(&mut g, &["query:Station 19999"]);
    assert_eq!(g.update("ok", NOW), "tune:live:19999:0");
}

/// A row position from an older lineup cannot activate its replacement.
#[test]
fn refresh_keeps_identity_and_rejects_stale_clicks() {
    let mut g = guide();
    drive(&mut g, &["down"]);
    let old = g.view(NOW);
    let token = old["rows"][1]["cells"][0]["token"].as_str().unwrap();
    g.live = Arc::new(vec![station(1), station(7)]);
    drive(&mut g, &["loaded", &format!("click:{token}")]);
    assert_eq!(g.view(NOW)["detail"]["name"], "Station 1");
    assert_eq!(g.update("ok", NOW), "tune:live:0:0");
    drive(&mut g, &["down", "left", "left"]);
    assert_eq!(g.view(NOW)["tabs"][0]["focus"], true);
}

/// While another list finishes loading, options must continue to own focus.
#[test]
fn asynchronous_results_preserve_active_modal() {
    let mut g = guide();
    drive(&mut g, &["right", "ok"]);
    g.vod = Arc::new(vec![station(1)]);
    drive(&mut g, &["loaded"]);
    let model = g.view(NOW);
    let background = model["rows"][0]["token"].as_str().unwrap();
    drive(&mut g, &[&format!("click:{background}")]);
    assert_eq!(g.view(NOW)["menu"][0]["label"], "notify");
    let token = model["menu"][0]["token"].as_str().unwrap();
    assert_eq!(g.update(&format!("click:{token}"), NOW), "save");
}

/// Combining dropdowns keeps exact metadata and leaves unlabelled stations in All.
#[test]
fn filters_compose_and_restore_toolbar_focus() {
    let mut g = guide();
    g.live = Arc::new(vec![
        Channel {
            region: "CA".into(),
            category: "News".into(),
            language: "French".into(),
            ..station(0)
        },
        Channel {
            region: "CA".into(),
            category: "Sports".into(),
            language: "English".into(),
            ..station(1)
        },
        Channel {
            region: "CA".into(),
            category: "News".into(),
            language: "English".into(),
            ..station(2)
        },
        station(3),
    ]);
    drive(&mut g, &["loaded", "up", "right", "ok"]);
    assert_eq!(g.view(NOW)["dropdown"], 1);
    assert_eq!(g.view(NOW)["menu"][1]["value"], "CA");
    drive(&mut g, &["down", "back"]);
    assert_eq!(g.view(NOW)["total"], 4);
    assert_eq!(g.view(NOW)["tabs"][1]["focus"], true);
    drive(&mut g, &["ok", "down", "ok", "right", "ok", "down", "ok"]);
    assert_eq!(g.view(NOW)["total"], 2);
    assert_eq!(g.view(NOW)["guided"], 1);
    drive(&mut g, &["right", "ok", "down", "ok"]);
    assert_eq!(g.view(NOW)["total"], 1);
    assert_eq!(g.view(NOW)["guided"], 0);
    assert_eq!(g.view(NOW)["tabs"][3]["value"], "English");
    drive(&mut g, &["down"]);
    assert_eq!(g.update("ok", NOW), "tune:live:2:0");
}

/// Unknown is not Working. A late guide updates counts without stealing menu focus.
#[test]
fn filters_require_positive_evidence() {
    let mut g = guide();
    g.playing = "1".into();
    drive(
        &mut g,
        &["up", "right", "right", "right", "right", "ok", "down", "ok"],
    );
    assert_eq!(g.view(NOW)["total"], 0);
    drive(&mut g, &["ready", "ready"]);
    assert_eq!(g.view(NOW)["total"], 1);
    assert_eq!(g.view(NOW)["detail"]["name"], "Station 1");
    drive(&mut g, &["ok", "down", "ok"]);
    assert_eq!(g.view(NOW)["tabs"][4]["label"], "with_guide");
    assert_eq!(g.view(NOW)["guided"], 2);
    drive(&mut g, &["ok"]);
    g.schedule = Arc::default();
    drive(&mut g, &["schedule"]);
    assert_eq!(g.view(NOW)["guided"], 0);
    assert_eq!(g.view(NOW)["dropdown"], 4);
    drive(&mut g, &["back", "right"]);
    assert_eq!(g.update("ok", NOW), "search");
    drive(&mut g, &["right", "ok", "down"]);
    assert_eq!(g.update("ok", NOW), "setup");
}

/// The selected category survives scrolling and a pointer can commit a visible choice.
#[test]
fn large_dropdown_uses_bounded_window() {
    let mut g = guide();
    g.live = Arc::new(
        (0..1000)
            .map(|i| Channel {
                category: format!("Category {i:04}"),
                ..station(i)
            })
            .collect(),
    );
    drive(&mut g, &["loaded", "up", "right", "right", "ok"]);
    for _ in 0..32 {
        drive(&mut g, &["down"]);
    }
    let menu = g.view(NOW);
    let items = menu["menu"].as_array().unwrap();
    assert_eq!(items.len(), 6);
    let first = &items[0];
    drive(
        &mut g,
        &[&format!("hover:{}", first["token"].as_str().unwrap())],
    );
    assert_eq!(g.view(NOW)["menu"][0]["value"], first["value"]);
    assert_eq!(g.view(NOW)["menu"][0]["focus"], true);
    let choice = items.iter().find(|entry| entry["focus"] == true).unwrap();
    assert_eq!(choice["value"], "Category 0031");
    drive(
        &mut g,
        &[&format!("click:{}", choice["token"].as_str().unwrap())],
    );
    assert_eq!(g.view(NOW)["detail"]["name"], "Station 31");
    assert_eq!(g.view(NOW)["tabs"][2]["value"], "Category 0031");
}

/// Scrolling the feature away expands only the full guide and preserves the time anchor.
#[test]
fn scroll_reveals_more_stations() {
    let mut g = guide();
    drive(&mut g, &["open", "right", "down", "down"]);
    assert_eq!(g.view(NOW)["rows"].as_array().unwrap().len(), 3);
    drive(&mut g, &["down"]);
    assert_eq!(g.view(NOW)["rows"].as_array().unwrap().len(), 7);
    assert_eq!(g.anchor, 3600);
    drive(&mut g, &["up"]);
    assert_eq!(g.view(NOW)["rows"].as_array().unwrap().len(), 3);
}

/// Open the membership picker from a station with two available versions.
fn memberships(g: &mut Guide) {
    drive(g, &["ok", "down", "down", "down", "down", "ok"]);
    assert_eq!(g.view(NOW)["menu"][0]["label"], "create_group");
}

/// Reply to the current edit using only the projected native callback token.
fn submit(g: &mut Guide, value: &str) -> String {
    let model = g.view(NOW);
    let token = model["groupToken"].as_str().unwrap();
    g.update(&format!("group:{token}:{value}"), NOW)
}

/// A legacy viewer keeps favourites and can put a station in several groups.
#[test]
fn memberships_persist_by_station_and_follow_playback_overlays() {
    let mut g = guide();
    g.prefs = serde_json::from_str(r#"{"favourites":["1"]}"#).unwrap();
    drive(&mut g, &["left"]);
    memberships(&mut g);
    assert_eq!(g.update("ok", NOW), "create_group");
    assert_eq!(submit(&mut g, "  TV: News  "), "save");
    assert_eq!(g.view(NOW)["menu"][1]["value"], "TV: News");
    drive(&mut g, &["up"]);
    assert_eq!(g.update("ok", NOW), "create_group");
    for name in ["  ", "tv: news", "A\nB", &"é".repeat(41)] {
        assert_eq!(submit(&mut g, name), "group_invalid");
        assert_eq!(g.view(NOW)["groupName"], name);
    }
    assert_eq!(submit(&mut g, &"é".repeat(40)), "save");
    drive(&mut g, &["back"]);
    assert_eq!(g.view(NOW)["menu"][4]["focus"], true);
    drive(&mut g, &["back", "down"]);
    memberships(&mut g);
    for _ in 0..2 {
        drive(&mut g, &["down"]);
        assert_eq!(g.update("ok", NOW), "save");
    }
    assert_eq!(g.view(NOW)["menu"][1]["active"], true);
    assert_eq!(g.view(NOW)["menu"][2]["active"], true);
    let mut restored = guide();
    restored.prefs = serde_json::from_slice(&serde_json::to_vec(&g.prefs).unwrap()).unwrap();
    restored.live = Arc::new(vec![station(8), station(1), station(0)]);
    drive(
        &mut restored,
        &[
            "loaded", "up", "up", "up", "ok", "down", "down", "down", "ok",
        ],
    );
    assert_eq!(restored.view(NOW)["tabs"][0]["value"], "TV: News");
    restored.playing = "1".into();
    for layout in ["compact", "simple", "open"] {
        drive(&mut restored, &[layout]);
        assert_eq!(restored.view(NOW)["total"], 2);
        assert_eq!(restored.view(NOW)["rows"][0]["favourite"], true);
        assert_eq!(restored.view(NOW)["detail"]["name"], "Station 1");
    }
}

/// screen: docs/screens/live-tv.screen.md#behaviours
#[test]
fn right_renames_highlighted_group_without_switching_or_losing_members() {
    let mut g = guide();
    drive(&mut g, &["left"]);
    memberships(&mut g);
    assert_eq!(g.update("ok", NOW), "create_group");
    assert_eq!(submit(&mut g, "News"), "save");
    assert_eq!(g.update("right", NOW), "rename_group");
    assert_eq!(g.view(NOW)["groupName"], "News");
    drive(
        &mut g,
        &[
            "group_cancel",
            "back",
            "back",
            "left",
            "ok",
            "down",
            "down",
            "down",
        ],
    );
    assert_eq!(g.update("right", NOW), "rename_group");
    assert_eq!(submit(&mut g, "World"), "save");
    assert_eq!(g.view(NOW)["total"], 10);
    let mut restored = guide();
    restored.prefs = serde_json::from_slice(&serde_json::to_vec(&g.prefs).unwrap()).unwrap();
    let groups = restored.home_groups();
    let group = groups.first().expect("renamed group");
    assert_eq!(group["name"], "World");
    assert_eq!(group["shelf"], "News");
    assert_eq!(group["stations"].as_array().unwrap().len(), 1);
}

/// Removing the last station returns focus to the collection selector. Editing
/// an empty group cannot rename or remove another collection.
#[test]
fn empty_group_can_be_renamed_and_deleted_only_after_confirmation() {
    let mut g = guide();
    drive(&mut g, &["left"]);
    memberships(&mut g);
    for name in ["News", "Sports"] {
        assert_eq!(g.update("ok", NOW), "create_group");
        assert_eq!(submit(&mut g, name), "save");
        drive(&mut g, &["up"]);
    }
    drive(
        &mut g,
        &[
            "back", "back", "left", "ok", "down", "down", "down", "ok", "down", "left",
        ],
    );
    memberships(&mut g);
    let model = g.view(NOW);
    let row = &model["menu"][1];
    assert_eq!(row["active"], true);
    let click = format!("click:{}", row["token"].as_str().unwrap());
    assert_eq!(g.update(&click, NOW), "save");
    assert_eq!(g.view(NOW)["total"], 0);
    assert_eq!(g.view(NOW)["tabs"][0]["focus"], true);
    drive(&mut g, &[&click, "ok", "down", "down"]);
    assert_eq!(g.update("ok", NOW), "rename_group");
    assert_eq!(submit(&mut g, "SPORTS"), "group_invalid");
    assert_eq!(submit(&mut g, "Weather"), "save");
    assert_eq!(g.view(NOW)["tabs"][0]["value"], "Weather");
    drive(&mut g, &["ok", "down", "down", "down"]);
    assert_eq!(g.update("ok", NOW), "delete_group");
    let model = g.view(NOW);
    let token = model["groupToken"].as_str().unwrap();
    drive(&mut g, &["ok", "group_cancel"]);
    assert_eq!(g.update("ok", NOW), "delete_group");
    drive(&mut g, &[&format!("group:{token}:confirm")]);
    assert_eq!(submit(&mut g, "no"), "");
    assert_eq!(submit(&mut g, "confirm"), "save");
    assert_eq!(g.view(NOW)["total"], 10);
    drive(&mut g, &["ok"]);
    assert_eq!(g.view(NOW)["menu"][3]["value"], "Sports");
    assert_eq!(g.view(NOW)["menu"][3]["count"], 1);
}

/// Scrolling either group list keeps one focused row and a bounded projection.
#[test]
fn long_group_lists_remain_windowed_and_refresh_rejects_pending_edits() {
    let mut g = guide();
    drive(&mut g, &["left"]);
    memberships(&mut g);
    for i in 0..12 {
        assert_eq!(g.update("ok", NOW), "create_group");
        assert_eq!(submit(&mut g, &format!("Group {i}")), "save");
        let model = g.view(NOW);
        let items = model["menu"].as_array().unwrap();
        assert!(items.len() <= 6);
        assert_eq!(items.last().unwrap()["focus"], true);
        for _ in 0..=i {
            drive(&mut g, &["up"]);
        }
    }
    drive(&mut g, &["back", "back", "left", "ok"]);
    for _ in 0..14 {
        drive(&mut g, &["down"]);
    }
    let model = g.view(NOW);
    assert_eq!(model["menu"].as_array().unwrap().len(), 6);
    assert_eq!(model["menu"][5]["value"], "Group 11");
    drive(&mut g, &["ok", "ok", "down", "down"]);
    assert_eq!(g.update("ok", NOW), "delete_group");
    let model = g.view(NOW);
    let token = model["groupToken"].as_str().unwrap();
    g.live = Arc::new(vec![station(2), station(0)]);
    drive(&mut g, &["loaded", &format!("group:{token}:confirm")]);
    assert_eq!(g.view(NOW)["tabs"][0]["value"], "Group 11");
    assert_eq!(g.view(NOW)["total"], 1);
}
