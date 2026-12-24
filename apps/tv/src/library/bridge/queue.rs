//! Queue messages on the serialized library worker.
//! spec: docs/specs/tv-library.spec.md#queue
use super::{Viewer, play};
use crate::library::{
    Reply, Request, Session,
    lineup::{Change, Lineup, Origin},
    search::Slot,
};
use serde_json::{Value, json};
use yaai_profile_store::ProfileStore;
use yaai_services::queue::{Action, Availability, Entry, EntryId, MediaKind};

/// Read a provider only when its current rows still belong to this search.
fn selected<S: Session + Send + 'static>(
    slot: &mut Slot<S>,
    query: Option<u64>,
    index: usize,
) -> Option<&mut S> {
    match query {
        Some(id) => slot.selection(id, index),
        None => slot.transport(),
    }
}

/// Resolve a discovery action without retaining any playable URLs.
fn add(
    viewer: &mut Viewer,
    store: &mut ProfileStore,
    queue: Lineup,
    input: &Value,
) -> Option<Value> {
    let index = usize::try_from(input.get("index")?.as_u64()?).ok()?;
    let query = input.get("query").and_then(Value::as_u64);
    if query.is_some() && viewer.query.as_ref().map(|q| q.0) != query {
        return None;
    }
    let (origin, item) = match input.get("provider")?.as_str()? {
        "plex" => (
            Origin::Plex,
            selected(&mut viewer.plex, query, index)?.queue_item(index),
        ),
        "jellyfin" => (
            Origin::Jellyfin,
            selected(&mut viewer.jellyfin, query, index)?.queue_item(index),
        ),
        "youtube" => {
            let id = yaai_youtube_source::VideoId::try_from(input.get("video")?.as_str()?).ok()?;
            (
                Origin::YouTube,
                Some((
                    id.as_str().to_owned(),
                    input.get("title")?.as_str()?.to_owned(),
                    false,
                )),
            )
        }
        _ => return None,
    };
    let Some((key, title, music)) = item else {
        return Some(json!({"kind":"notPlayable"}));
    };
    let _ = queue.append(store, origin, &key, &title, music)?;
    Some(json!({"kind":"added"}))
}

/// Restore only when necessary. A session loaned to a search cannot be reused.
fn ready<'a, S: Session + Send + 'static>(
    slot: &'a mut Slot<S>,
    store: &mut ProfileStore,
) -> Option<&'a mut S> {
    let session = slot.transport()?;
    if session.connected() || matches!(session.request(store, Request::Restore), Reply::Page(..)) {
        Some(session)
    } else {
        None
    }
}

/// Token-free IDs identify the original grant scope. A changed machine or
/// profile cannot supply playback for a previous server's local numeric key.
fn resolve(
    viewer: &mut Viewer,
    store: &mut ProfileStore,
    entry: &Entry,
    session: &str,
    label: &str,
) -> Option<Value> {
    let origin = Origin::verified(store, viewer.id, entry.media.source)?;
    let key = entry.media.title.as_str();
    let reply = match origin {
        Origin::Plex => ready(&mut viewer.plex, store)?.queue_play(key),
        Origin::Jellyfin => ready(&mut viewer.jellyfin, store)?.queue_play(key),
        Origin::YouTube => {
            if entry.media.kind != MediaKind::Video {
                return None;
            }
            return Some(
                json!({"kind":"queued","video":key,"title":label,"provider":"youtube","entry":entry.id.0}),
            );
        }
    };
    let Reply::Play(stream) = reply else {
        return None;
    };
    if stream.music != (entry.media.kind == MediaKind::Music) {
        return None;
    }
    viewer.timeline = Some((origin.name().to_owned(), session.to_owned()));
    viewer.lyrics = None;
    let mut response = play(viewer, store, stream);
    let fields = response.as_object_mut()?;
    let _ = fields.insert("provider".into(), json!(origin.name()));
    let _ = fields.insert("session".into(), json!(session));
    let _ = fields.insert("entry".into(), json!(entry.id.0));
    Some(response)
}

/// The image loader performs the only network read. Never restore a provider or start a stream.
/// spec: docs/specs/tv-library.spec.md#queue
fn artwork(viewer: &mut Viewer, store: &mut ProfileStore, id: EntryId) -> Option<Value> {
    let (origin, media) = Lineup::artwork(store, viewer.id, id)?;
    let key = media.title.as_str();
    let mut plan = match origin {
        Origin::Plex => viewer.plex.transport()?.queue_artwork(key, media.kind),
        Origin::Jellyfin => viewer.jellyfin.transport()?.queue_artwork(key, media.kind),
        Origin::YouTube => {
            if media.kind != MediaKind::Video {
                return None;
            }
            let video = yaai_youtube_source::VideoId::try_from(key).ok()?;
            Some(json!({"image":format!("https://i.ytimg.com/vi/{video}/hqdefault.jpg")}))
        }
    }?;
    drop(
        plan.as_object_mut()?
            .insert("music".into(), json!(media.kind == MediaKind::Music)),
    );
    Some(plan)
}

/// Compare stable identities only. A shared name or a different server cannot consume a title.
/// spec: docs/specs/tv-library.spec.md#queue
fn matching_entry(
    viewer: &mut Viewer,
    store: &mut ProfileStore,
    queue: &Lineup,
    input: &Value,
) -> Option<EntryId> {
    let owner = viewer.id;
    let (origin, key) = if let Some(video) = input.get("video").and_then(Value::as_str) {
        (Origin::YouTube, video)
    } else {
        let (provider, session) = viewer.timeline.as_ref()?;
        if input.get("session")? != session {
            return None;
        }
        match provider.as_str() {
            "plex" => (Origin::Plex, viewer.plex.transport()?.playing_key()?),
            "jellyfin" => (
                Origin::Jellyfin,
                viewer.jellyfin.transport()?.playing_key()?,
            ),
            _ => return None,
        }
    };
    queue.matching(origin.source(store, owner)?, key)
}

/// One request performs at most one network resolution. The host schedules
/// the next failure action separately so Back can cancel a sequence of failures.
pub(super) fn handle(
    viewer: &mut Viewer,
    store: &mut ProfileStore,
    input: &Value,
) -> Option<Value> {
    let verb = input.get("verb")?.as_str()?;
    let id = input.get("entry").and_then(Value::as_u64).map(EntryId);
    if verb == "artwork" {
        return Some(artwork(viewer, store, id?).unwrap_or_else(|| json!({})));
    }
    let queue = Lineup::load(store, viewer.id)?;
    let snapshot = queue.snapshot()?;
    let change = if verb == "resolve" {
        let selected = snapshot.selected.filter(|entry| Some(*entry) == id)?;
        Change::Play(
            snapshot
                .entries
                .iter()
                .find(|entry| {
                    entry.id == selected && entry.availability == Availability::Available
                })?
                .clone(),
        )
    } else {
        let action = match verb {
            "head" => {
                let matching = if input.get("counted") == Some(&Value::Bool(true)) {
                    None
                } else {
                    matching_entry(viewer, store, &queue, input)
                };
                return Some(
                    json!({"kind":"head","entry":queue.first_available(matching).map(|id|id.0),
                    "matching":matching.map(|id|id.0)}),
                );
            }
            "list" => {
                // screen: docs/screens/youtube-home.screen.md#watch-history
                let rows = snapshot.entries.iter().map(|entry| {
                    let origin = Origin::decode(entry.media.source);
                    let video = (origin == Some(Origin::YouTube)).then(|| entry.media.title.as_str());
                    json!({
                        "entry":entry.id.0,"title":queue.label(entry),"selected":Some(entry.id)==snapshot.selected,
                        "failed":entry.availability==Availability::Failed,
                        "video":video,"provider":origin.map(Origin::name)
                    })
                }).collect::<Vec<_>>();
                let (previous, next) = snapshot
                    .selected
                    .and_then(|id| queue.neighbors(id))
                    .unwrap_or_default();
                return Some(
                    json!({"kind":"queue","rows":rows,"current":snapshot.selected.map(|id|id.0),
                "previous":previous,"next":next || previous}),
                );
            }
            "add" => return add(viewer, store, queue, input),
            "remove" => Action::Remove(id?),
            "move" => Action::Move(id?, usize::try_from(input.get("index")?.as_u64()?).ok()?),
            "play" => Action::Select(id?),
            "next" if id.is_some() && id == snapshot.selected => Action::Next,
            "previous" if id.is_some() && id == snapshot.selected => Action::Previous,
            "failed" => Action::Failed(id?),
            _ => return None,
        };
        queue.edit(store, action)?
    };
    match change {
        Change::Edited => Some(json!({"kind":"edited"})),
        Change::Boundary => {
            let other = if matches!(verb, "next" | "failed") {
                Lineup::load(store, viewer.id)?.first_available(id)
            } else {
                None
            };
            Some(json!({"kind":"boundary","entry":other.map(|entry|entry.0)}))
        }
        Change::Play(entry) => {
            let busy = match Origin::decode(entry.media.source)? {
                Origin::Plex => viewer.plex.busy(),
                Origin::Jellyfin => viewer.jellyfin.busy(),
                Origin::YouTube => false,
            };
            if busy {
                return Some(json!({"kind":"waiting","entry":entry.id.0}));
            }
            let label = Lineup::load(store, viewer.id)?;
            let session = input.get("session")?.as_str()?;
            let (previous, next) = label.neighbors(entry.id)?;
            let mut result = resolve(viewer, store, &entry, session, label.label(&entry))
                .unwrap_or_else(|| json!({"kind":"unavailable","entry":entry.id.0}));
            let fields = result.as_object_mut()?;
            let _ = fields.insert("previous".into(), json!(previous));
            let _ = fields.insert("next".into(), json!(next || previous));
            Some(result)
        }
    }
}
