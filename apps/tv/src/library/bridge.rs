//! The Android library executor owns one connection and drops all providers on a profile change.
//! spec: docs/specs/tv-library.spec.md#sessions
use super::{Reply, Request, Session, jellyfin::Jellyfin, plex::Plex};
use jni::{
    EnvUnowned,
    errors::ThrowRuntimeExAndDefault,
    objects::{JObject, JString},
};
use serde_json::{Value, json};
use std::{cell::RefCell, path::Path};
use yaai_profile_store::ProfileStore;
use yaai_services::queue::ProfileId;

thread_local! {
    /// Owned by the one activity-scoped library thread. No cross-activity handles.
    static WORKER: RefCell<Option<Worker>> = const { RefCell::new(None) };
}

/// Only the selected viewer's state is reachable.
struct Worker {
    /// Private device database.
    store: ProfileStore,
    /// Stable application install ID.
    device: String,
    /// Selected viewer's live services.
    active: Option<Viewer>,
}

/// Both providers share the same immutable profile ID.
struct Viewer {
    /// Current profile, verified against each host request.
    id: ProfileId,
    /// Authenticated server or an in-flight pairing.
    plex: Plex,
    /// Independent Jellyfin session.
    jellyfin: Jellyfin,
    /// The current transport instance, distinct from the account identity.
    timeline: Option<(String, String)>,
}

/// Restrict service requests to known commands and bounded row indices.
fn command<'a>(action: &str, term: &'a str, index: Option<usize>) -> Option<Request<'a>> {
    Some(match action {
        "restore" => Request::Restore,
        "pair" => Request::Pair(term),
        "poll" => Request::Poll,
        "cancel" => Request::Cancel,
        "save" => Request::RetrySave,
        "forget" => Request::Forget,
        "server" => Request::Server(index?),
        "root" => Request::Root,
        "resume" => Request::Resume,
        "search" => Request::Search(term),
        "open" => Request::Open(index?),
        "more" => Request::More,
        "back" => Request::Back,
        _ => return None,
    })
}

/// Wire response for the host. Never print the payload or include it in errors.
fn encode(message: Reply) -> Value {
    match message {
        Reply::Connect => json!({"kind":"connect"}),
        Reply::Code(code) => json!({"kind":"code","code":code}),
        Reply::Pending => json!({"kind":"pending"}),
        Reply::Expired => json!({"kind":"expired"}),
        Reply::Servers(servers) => json!({"kind":"servers","servers":servers}),
        Reply::Page(rows, more, focus) => json!({"kind":"page","more":more,"focus":focus,
            "rows":rows.into_iter().map(|row|json!({"title":row.title,"detail":row.detail,"playable":row.playable})).collect::<Vec<_>>()}),
        Reply::Play(stream) => json!({"kind":"play","title":stream.title,"video":stream.url,
            "header":stream.header,"value":stream.value,"position":stream.position,"music":stream.music,
            "artist":stream.artist,"album":stream.album,"cover":stream.cover}),
        Reply::Exit => json!({"kind":"exit"}),
        Reply::Failed => json!({"kind":"failed"}),
        Reply::Storage => json!({"kind":"storage"}),
    }
}

impl Worker {
    /// Resolve IDs from stored rows rather than trusting the presentation.
    fn select(&mut self, owner: ProfileId) -> Option<Value> {
        let profiles = self.store.list().ok()?;
        let profile = profiles.iter().find(|profile| profile.id == owner)?;
        let device = format!("{}-{}", self.device, owner.0);
        self.active = Some(Viewer {
            id: owner,
            plex: Plex::new(owner, device.clone()),
            jellyfin: Jellyfin::new(owner, device),
            timeline: None,
        });
        Some(json!({"kind":"selected","id":owner.0,"name":profile.display_name}))
    }

    /// Serialize profile changes, grant saves and catalogue requests.
    fn handle(&mut self, input: &Value) -> Option<Value> {
        let action = input.get("action")?.as_str()?;
        let term = input.get("term")?.as_str()?;
        let owner = ProfileId(input.get("owner")?.as_u64()?);
        match action {
            "profiles" => {
                let mut list = self.store.list().ok()?;
                if list.is_empty() {
                    list.push(self.store.create(term).ok()?);
                }
                return Some(
                    json!({"kind":"profiles","rows":list.into_iter().map(|p|json!({"id":p.id.0,"name":p.display_name})).collect::<Vec<_>>()}),
                );
            }
            "select" => return self.select(owner),
            "create" => {
                let id = self.store.create(term).ok()?.id;
                return self.select(id);
            }
            _ => {}
        }
        let viewer = self.active.as_mut().filter(|v| v.id == owner)?;
        if action == "timeline" {
            return report(viewer, input);
        }
        let index = input
            .get("index")?
            .as_u64()
            .and_then(|n| usize::try_from(n).ok());
        let request = command(action, term, index)?;
        let provider = input.get("provider")?.as_str()?;
        let reply = match provider {
            "plex" => viewer.plex.request(&mut self.store, request),
            "jellyfin" => viewer.jellyfin.request(&mut self.store, request),
            _ => return None,
        };
        if matches!(reply, Reply::Play(_)) {
            viewer.timeline = input
                .get("session")
                .and_then(Value::as_str)
                .map(|id| (provider.to_owned(), id.to_owned()));
        }
        Some(encode(reply))
    }
}

/// Only the last resolved title can update its playback position.
/// spec: docs/specs/tv-library.spec.md#timeline
fn report(viewer: &mut Viewer, input: &Value) -> Option<Value> {
    use yaai_plex_source::PlaybackState;
    let session = input.get("session")?.as_str()?;
    let provider = input.get("provider")?.as_str()?;
    let (expected_provider, expected_session) = viewer.timeline.as_ref()?;
    if expected_provider != provider || expected_session != session {
        return None;
    }
    let state = match input.get("state")?.as_str()? {
        "playing" => PlaybackState::Playing,
        "paused" => PlaybackState::Paused,
        "stopped" => PlaybackState::Stopped,
        _ => return None,
    };
    let position = input.get("position")?.as_u64()?;
    let duration = input.get("duration")?.as_u64()?;
    let ok = match provider {
        "plex" => viewer.plex.report(state, position, duration, session),
        "jellyfin" => {
            use super::jellyfin::PlaybackState as JellyfinState;
            let observed = match state {
                PlaybackState::Playing => JellyfinState::Playing,
                PlaybackState::Paused => JellyfinState::Paused,
                PlaybackState::Stopped => JellyfinState::Stopped,
            };
            viewer
                .jellyfin
                .report(observed, position, duration, session)
        }
        _ => return None,
    };
    if state == PlaybackState::Stopped {
        viewer.timeline = None;
    }
    Some(json!({"kind":if ok {"saved"} else {"failed"}}))
}

/// All inputs are JVM-owned strings for this call. The result is a new local reference.
/// Bound to one private native method with the same argument types.
#[expect(unsafe_code, reason = "JNI entry point")]
#[unsafe(no_mangle)]
extern "system" fn Java_os_yaai_tv_HomeActivity_library<'local>(
    mut unowned: EnvUnowned<'local>,
    _host: JObject<'local>,
    directory: JString<'local>,
    device: JString<'local>,
    message: JString<'local>,
) -> JString<'local> {
    unowned
        .with_env(|env| {
            let result = WORKER
                .with(|cell| {
                    let mut slot = cell.borrow_mut();
                    if slot.is_none() {
                        let store = ProfileStore::open(Path::new(&directory.to_string())).ok()?;
                        *slot = Some(Worker {
                            store,
                            device: device.to_string(),
                            active: None,
                        });
                    }
                    let input: Value = serde_json::from_str(&message.to_string()).ok()?;
                    slot.as_mut()?.handle(&input)
                })
                .unwrap_or_else(|| encode(Reply::Storage));
            JString::from_str(env, result.to_string())
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}
