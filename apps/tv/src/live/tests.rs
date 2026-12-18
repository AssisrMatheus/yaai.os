//! spec: docs/specs/live-tv.spec.md#guide
use super::*;
use crate::iptv::Variant;

fn fixture() -> Session {
    let mut tv = Session::default();
    tv.guide.live = Arc::new(vec![Channel {
        id: "9".into(),
        name: "Nine".into(),
        variants: vec![Variant {
            name: "HD".into(),
            url: "https://invalid.test/9".into(),
        }],
        ..Channel::default()
    }]);
    tv.guide.prefs.reminders.push(Reminder {
        id: "9".into(),
        channel: "Nine".into(),
        title: "News".into(),
        start: 100,
        end: 150,
    });
    tv
}

#[test]
fn due_once_across_restart_and_silent_on_same_station() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("profile");
    let mut tv = fixture();
    tv.file = file.clone();
    assert!(tv.save());
    assert!(tv.due(99).is_none());
    assert_eq!(tv.handle("tick", 100)["reminder"]["title"], "News");
    assert!(tv.due(101).is_none());
    assert_eq!(tv.handle("accept", 102)["name"], "Nine");
    let mut reopened = Session::default();
    reopened.select(&file);
    assert_eq!(reopened.guide.prefs.reminders.len(), 0);
    let mut same = fixture();
    same.file = file;
    same.guide.playing = "9".into();
    assert!(same.due(100).is_none());
    assert_eq!(same.guide.prefs.reminders.len(), 0);
}

#[test]
fn cancellation_and_stale_events_never_retune() {
    let mut tv = fixture();
    assert!(tv.due(110).is_some());
    assert!(tv.handle("dismiss", 112).is_null());
    assert!(tv.handle("accept", 113).is_null());
    assert_eq!(tv.guide.playing.len(), 0);
    assert!(tv.tune("live:1:0", 120).is_none());
    assert!(tv.tune("live:0:1", 120).is_none());
    assert!(fixture().due(150).is_none());
}

#[test]
fn cold_start_waits_for_the_lineup_before_offering_watch() {
    let mut tv = fixture();
    let rows = std::mem::take(&mut tv.guide.live);
    assert!(tv.due(100).is_none());
    tv.guide.live = rows;
    assert_eq!(tv.due(105).map(|r| r.title), Some("News".into()));
}

#[test]
fn failed_replacement_keeps_saved_choices_and_vod_has_its_own_retry() {
    let mut tv = fixture();
    tv.source.url = "https://original.invalid".into();
    tv.candidate = Some(Source::default());
    for (kind, key) in [(Kind::Live, "invalid"), (Kind::Vod, "movies")] {
        let (sender, receiver) = mpsc::sync_channel(1);
        sender.send(Err("failed".into())).unwrap();
        tv.jobs.push(Job {
            kind,
            generation: 0,
            receiver,
        });
        assert_eq!(tv.receive(10).as_deref(), Some(key));
        assert_eq!(tv.guide.prefs.reminders.len(), 1);
        assert_eq!(tv.source.url, "https://original.invalid");
    }
}

#[test]
fn preview_is_single_and_the_toolbar_returns_to_the_shared_navbar() {
    let mut tv = fixture();
    let _ = tv.guide.update("open", 99);
    assert_eq!(tv.handle("preview", 99)["effect"], "preview");
    assert_eq!(tv.handle("preview", 99)["effect"], "");
    assert_eq!(tv.handle("up", 99)["effect"], "");
    assert_eq!(tv.handle("up", 99)["effect"], "navbar");
}

#[test]
fn ready_after_retry_restores_the_station_until_stop() {
    let mut tv = fixture();
    let _ = tv.tune("live:0:0", 95);
    let _ = tv.handle("failed-playback", 96);
    assert_eq!(tv.guide.playing.len(), 0);
    let _ = tv.handle("ready", 97);
    assert_eq!(tv.guide.playing, "9");
    assert!(tv.due(100).is_none());
    let _ = tv.handle("failed-playback", 101);
    let _ = tv.handle("stop", 102);
    let _ = tv.handle("ready", 103);
    assert_eq!(tv.guide.playing.len(), 0);
}

#[test]
fn successful_replacement_signals_player_release_before_new_preview() {
    let mut tv = fixture();
    let dir = tempfile::tempdir().unwrap();
    tv.file = dir.path().join("profile");
    let _ = tv.tune("live:0:0", 95);
    tv.candidate = Some(Source {
        url: "https://new.invalid".into(),
        ..Source::default()
    });
    let (sender, receiver) = mpsc::sync_channel(1);
    sender
        .send(Ok(Loaded::Live(tv.guide.live.as_ref().clone())))
        .unwrap();
    tv.jobs.push(Job {
        kind: Kind::Live,
        generation: 0,
        receiver,
    });
    // On-demand may still be loading from the previous provider during validation.
    let (movies, receiver) = mpsc::sync_channel(1);
    tv.jobs.push(Job {
        kind: Kind::Vod,
        generation: 0,
        receiver,
    });
    assert_eq!(tv.handle("tick", 96)["effect"], "replaced");
    movies
        .send(Ok(Loaded::Vod(vec![Channel::default()])))
        .unwrap();
    let _ = tv.handle("tick", 97);
    assert_eq!(tv.guide.vod.len(), 0);
    assert_eq!(tv.guide.playing.len(), 0);
    assert_eq!(tv.handle("preview", 97)["effect"], "preview");
}

/// screen: docs/screens/tv-home.screen.md#for-you
#[test]
fn home_groups_follow_membership_and_tune_by_stable_key() {
    let mut tv = fixture();
    assert_eq!(tv.handle("home", 0)["groups"], json!([]));
    assert!(tv.jobs.is_empty());
    tv.guide.prefs = serde_json::from_value(json!({"groups":[
        {"name":"News","members":["9","missing"]},
        {"name":"Gone","members":["missing"]},
        {"name":"Shared","members":["9"]}
    ]}))
    .unwrap();
    let groups = tv.handle("home", 0);
    assert_eq!(groups["groups"].as_array().unwrap().len(), 2);
    assert_eq!(groups["groups"][0]["name"], "News");
    assert_eq!(groups["groups"][1]["name"], "Shared");
    assert_eq!(
        groups["groups"][0]["stations"],
        json!([{"id":"9","title":"Nine","image":""}])
    );
    assert_eq!(tv.handle(r#"station:["Gone","9"]"#, 0)["effect"], "failed");
    assert_eq!(tv.handle(r#"station:["Shared","9"]"#, 0)["name"], "Nine");
    tv.guide.live = Arc::default();
    assert_eq!(
        tv.handle(r#"station:["Shared","9"]"#, 0)["effect"],
        "failed"
    );
}

/// screen: docs/screens/tv-home.screen.md#for-you
#[test]
fn home_shares_the_cold_lineup_job_and_publishes_once() {
    let mut tv = fixture();
    let rows = std::mem::take(&mut tv.guide.live);
    tv.source.url = "https://invalid.test/lineup".into();
    tv.guide.prefs =
        serde_json::from_value(json!({"groups":[{"name":"News","members":["9"]}]})).unwrap();
    let (sender, receiver) = mpsc::sync_channel(1);
    tv.jobs.push(Job {
        kind: Kind::Live,
        generation: 0,
        receiver,
    });
    assert_eq!(tv.handle("home", 1)["groups"], json!([]));
    assert_eq!(tv.jobs.len(), 1);
    sender
        .send(Ok(Loaded::Live(rows.as_ref().clone())))
        .unwrap();
    assert_eq!(tv.handle("tick", 2)["groups"][0]["name"], "News");
    assert!(tv.handle("tick", 15).get("groups").is_none());
}

#[test]
fn private_edits_keep_omitted_values_only_for_the_same_account() {
    let mut tv = fixture();
    tv.source = Source {
        url: "https://original.invalid".into(),
        username: "viewer".into(),
        password: "saved".into(),
        epg: "https://schedule.invalid".into(),
    };
    assert_eq!(
        tv.handle("source-info", 0),
        json!({"source":"xtream", "guide":true})
    );
    let mut form = json!({"url":"","username":"","password":"updated","epg":""});
    let edited = tv.edited_source(&form.to_string()).unwrap();
    assert_eq!(edited.password, "updated");
    assert_eq!(edited.epg, tv.source.epg);
    assert_eq!(edited.username, tv.source.username);
    form["password"] = json!("");
    form["url"] = json!("https://different.invalid");
    assert!(tv.edited_source(&form.to_string()).is_none());
    form["username"] = json!("viewer");
    assert_eq!(
        tv.handle(&format!("edit-source:{form}"), 0)["effect"],
        "invalid"
    );
    assert!(tv.candidate.is_none());
}

#[test]
fn cancel_and_delete_ignore_late_lineups_and_leave_other_viewers_alone() {
    let dir = tempfile::tempdir().unwrap();
    let mut tv = fixture();
    tv.file = dir.path().join("tv-1.json");
    tv.source.url = "https://original.invalid".into();
    assert!(tv.save());
    let other = dir.path().join("tv-2.json");
    std::fs::write(&other, "other").unwrap();
    for event in ["source-cancel", "source-delete"] {
        tv.candidate = Some(Source::default());
        let (sender, receiver) = mpsc::sync_channel(1);
        tv.jobs.push(Job {
            kind: Kind::Live,
            generation: tv.generation,
            receiver,
        });
        let _ = tv.handle(event, 0);
        sender
            .send(Ok(Loaded::Live(vec![Channel::default()])))
            .unwrap();
        assert!(tv.receive(1).is_none());
        let mut reopened = Session::default();
        reopened.select(&tv.file);
        if event == "source-cancel" {
            assert_eq!(reopened.source.url, "https://original.invalid");
            assert_eq!(tv.guide.live[0].name, "Nine");
        } else {
            assert!(!tv.file.exists());
            assert!(tv.guide.live.is_empty());
            assert_eq!(reopened.guide.prefs.reminders.len(), 0);
            assert_eq!(reopened.handle("source-info", 0)["source"], "none");
        }
    }
    assert_eq!(std::fs::read_to_string(other).unwrap(), "other");
}

#[test]
fn failed_delete_preserves_the_guide() {
    let dir = tempfile::tempdir().unwrap();
    let mut tv = fixture();
    tv.file = dir.path().join("tv.json");
    std::fs::create_dir(&tv.file).unwrap();
    assert_eq!(tv.handle("source-delete", 0)["effect"], "storage");
    assert_eq!(tv.guide.live[0].name, "Nine");
    assert_eq!(tv.guide.prefs.reminders.len(), 1);
}

/// spec: docs/specs/live-tv.spec.md#guide
#[test]
fn search_finds_ungrouped_stations_and_revalidates_before_tune() {
    let mut tv = fixture();
    let mut other = tv.guide.live[0].clone();
    other.id = "90".into();
    other.name = "Nine Plus".into();
    Arc::make_mut(&mut tv.guide.live).insert(0, other);
    assert_eq!(tv.handle("lookup:NINE", 0)["stations"][0]["id"], "9");
    assert_eq!(tv.handle("lookup:other", 0)["stations"], json!([]));
    assert_eq!(tv.handle(r#"station:["","9"]"#, 0)["name"], "Nine");
    tv.guide.live = Arc::default();
    assert_eq!(tv.handle(r#"station:["","9"]"#, 0)["effect"], "failed");
}
