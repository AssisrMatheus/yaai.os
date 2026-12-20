//! One account per worker lifetime. Its credential never crosses the UI callback.
//! screen: docs/screens/youtube-home.screen.md
mod ahead;
mod chat;
mod choices;
mod community;
mod discussion;
mod grants;
mod home;
pub(crate) use grants::resolved_client_id;
use grants::{Viewer, WorkerError, save_custom_client};
use jni::{
    EnvUnowned, JValue,
    errors::ThrowRuntimeExAndDefault,
    jni_sig, jni_str,
    objects::{JObject, JString},
};
use serde_json::{Value, json};
use yaai_services::queue::ProfileId;
use yaai_youtube_source::{
    AccessToken, Collection, PlaybackNonce, PlaybackSession, Rating, ShelfFeed, SourceError, Video,
    VideoId, YouTubeClient,
    read_ahead::{Prepared, ReadAhead},
    streams::{RecordingInventory, RecordingStart, ResolveError},
};

/// One validated result crossing from the account worker to the serial media resolver.
/// The random request key prevents an obsolete activity or viewer claiming another plan.
/// spec: docs/specs/tv-streams.spec.md#public-recording-request
struct PendingRecording {
    /// Unique for each lookup, even when reopening the same video.
    key: String,
    /// Exact provider identity verified during selection.
    video: String,
    /// Contains no account credentials.
    inventory: RecordingInventory,
}

/// Single bounded handoff. A superseded lookup can only cause a public fallback.
static PENDING_RECORDING: std::sync::Mutex<Option<PendingRecording>> = std::sync::Mutex::new(None);

/// Transfer the approved inventory at most once, to its original request only.
fn claim_recording(key: &str, video: &str) -> Option<RecordingInventory> {
    let mut slot = PENDING_RECORDING.lock().ok()?;
    slot.take_if(|plan| plan.key == key && plan.video == video)
        .map(|plan| plan.inventory)
}

/// Signed-in source and the exact video order shown on this surface.
struct Account {
    /// Worker-owned device client.
    client: YouTubeClient,
    /// Never returned to the presentation layer.
    token: AccessToken,
    /// Most recent channel list for this session.
    picker: Option<(i32, Vec<yaai_youtube_source::Identity>)>,
    /// Refresh before an expiring grant interrupts a long playback session.
    issued: std::time::Instant,
    /// Resolve activation against this batch only.
    videos: Vec<Video>,
    /// Read-only channel targets for this account's current search.
    channels: Vec<yaai_youtube_source::SearchChannel>,
    /// The cursor is never shared with the platform or another query.
    next: Option<String>,
    /// First displayed index of each History continuation and its account-bound cursor.
    history_pages: Vec<(usize, String)>,
    /// Independent horizontal pages and discovery membership.
    home: home::Shelves,
    /// Live continuation bound to the active video.
    chat: Option<(VideoId, String)>,
    /// Provider choices expire with this account.
    choices: choices::Choices,
    /// Active discussion for this viewer only.
    discussion: Option<discussion::Discussion>,
    /// One progress stream bound to the observed playback session.
    history: Option<([u8; 12], VideoId, PlaybackSession)>,
    /// Prefetched responses for this account only.
    /// spec: docs/specs/tv-prefetch.spec.md#youtube-worker
    ahead: ReadAhead,
    /// One prepared player read awaiting the matching Play.
    /// spec: docs/specs/tv-prefetch.spec.md#youtube-worker
    prepared: Prepared<RecordingStart>,
}

/// Sample monotonic time at the boundary of the account worker.
#[expect(
    clippy::disallowed_methods,
    reason = "BP-RUST-075: worker samples the token exchange completion time"
)]
fn worker_time() -> std::time::Instant {
    std::time::Instant::now()
}

impl Account {
    /// Enter a verified profile session after the grant is durably stored.
    fn new(client: YouTubeClient, token: AccessToken) -> Self {
        Self {
            client,
            token,
            picker: None,
            issued: worker_time(),
            videos: Vec::new(),
            channels: Vec::new(),
            next: None,
            history_pages: Vec::new(),
            home: home::Shelves::default(),
            chat: None,
            history: None,
            discussion: None,
            choices: choices::Choices::default(),
            ahead: ReadAhead::new(std::sync::Arc::new(worker_time)),
            prepared: Prepared::new(std::sync::Arc::new(worker_time)),
        }
    }

    /// Replace the feed or append to this account's active page on demand.
    fn browse(&mut self, index: i32, term: &str, append: bool) -> Result<Value, SourceError> {
        let cursor = if append {
            Some(self.next.as_deref().ok_or(SourceError::InvalidResponse)?)
        } else {
            self.videos.clear();
            self.channels.clear();
            self.history_pages.clear();
            self.home = home::Shelves::default();
            self.next = None;
            None
        };
        let mut channels = Vec::new();
        let page = match index {
            0 => return self.shelf_feed(ShelfFeed::Home, append),
            1 => self.client.subscriptions(&self.token, cursor),
            2 => self
                .client
                .collection(&self.token, Collection::WatchLater, cursor),
            3 => self
                .client
                .collection(&self.token, Collection::History, cursor),
            4 => self.client.liked_videos(&self.token, cursor),
            5 => return self.shelf_feed(ShelfFeed::Lives, append),
            6 if term.trim().chars().count() <= 256 => {
                let (page, hits) = self.client.search(&self.token, term, cursor)?;
                for hit in hits {
                    if !self.channels.iter().any(|known| known.id() == hit.id()) {
                        channels.push(json!({"id":hit.id(),"title":hit.title,"image":hit.image}));
                        self.channels.push(hit);
                    }
                }
                Ok(page)
            }
            _ => return Err(SourceError::InvalidQuery),
        }?;
        if index == 3
            && let Some(key) = cursor
        {
            self.history_pages.push((self.videos.len(), key.to_owned()));
        }
        self.next = page
            .next_page_token
            .filter(|next| Some(next.as_str()) != cursor);
        let tiles = Self::tiles(&page.videos);
        self.videos.extend(page.videos);
        Ok(json!({"videos": tiles, "channels":channels, "more": self.next.is_some()}))
    }

    /// Keep upload cards identical to video results without changing the search cursor.
    fn tiles(videos: &[Video]) -> Vec<Value> {
        videos.iter()
            .map(|v| {
                json!({
                    "title": v.title, "image": v.thumbnail_url, "id": v.id.as_str(),
                    "channel":v.channel, "published":v.published, "views":v.views, "duration":v.duration, "music":v.music,
                    "live":v.live, "watchedPercent":v.watched_percent
                })
            })
            .collect()
    }

    /// Serialize observed progress with other requests for this viewer.
    /// spec: docs/specs/youtube-source.spec.md#playback-history
    fn progress(&mut self, data: &str) -> Result<Value, SourceError> {
        use std::time::Duration;
        let (key, seed, ms, length, stopped): (String, [u8; 12], u64, u64, bool) =
            serde_json::from_str(data).map_err(|_| SourceError::InvalidResponse)?;
        let video = VideoId::try_from(key.as_str())?;
        if length == 0 {
            return Err(SourceError::InvalidResponse);
        }
        if !self
            .history
            .as_ref()
            .is_some_and(|(current, item, _)| current == &seed && item == &video)
        {
            if stopped {
                return Err(SourceError::InvalidResponse);
            }
            let (session, _) = YouTubeClient::recording_history(
                &self.token,
                &video,
                PlaybackNonce::from_seed(seed),
            )?;
            self.history = Some((seed, video, session));
        }
        let (_, _, session) = self.history.as_mut().ok_or(SourceError::InvalidResponse)?;
        let result = self.client.report_progress(
            &self.token,
            session,
            Duration::from_millis(ms),
            Duration::from_millis(length),
        );
        if stopped {
            self.history = None;
        }
        result?;
        Ok(json!({"reported":true}))
    }

    /// Read membership and verify explicit changes against the same account.
    /// spec: docs/specs/youtube-source.spec.md#watch-later-membership
    fn save_later(&mut self, action: i32, id: &VideoId) -> Result<Value, SourceError> {
        let before = self.client.watch_later_contains(&self.token, id)?;
        let desired = match action {
            7 => before,
            8 => true,
            9 => false,
            _ => return Err(SourceError::InvalidResponse),
        };
        if before != desired {
            self.client.set_watch_later(&self.token, id, desired)?;
            if self.client.watch_later_contains(&self.token, id)? != desired {
                self.choices = choices::Choices::Later(id.clone(), desired);
                return Ok(json!({"checking":true}));
            }
        }
        Ok(json!({"saved":desired}))
    }

    /// Insert a searched channel's uploads without changing the search cursor.
    /// spec: docs/specs/youtube-source.spec.md#search-and-subscriptions
    fn uploads(&mut self, term: &str) -> Result<Value, SourceError> {
        let channel = self
            .channels
            .iter()
            .find(|hit| hit.id() == term)
            .ok_or(SourceError::InvalidQuery)?;
        let uploads = self.client.search_uploads(&self.token, channel)?;
        let (start, order) = crate::uploads::keep(&mut self.videos, uploads, |video| &video.id);
        let tiles = Self::tiles(self.videos.get(start..).unwrap_or_default());
        Ok(json!({"videos": tiles, "order": order}))
    }

    /// Resolve a recording for Play, reusing a fresh preparation of the same video.
    /// spec: docs/specs/tv-streams.spec.md#public-recording-request
    fn play(&mut self, term: &str) -> Result<Value, SourceError> {
        let (video, seed, key): (String, [u8; 12], String) =
            serde_json::from_str(term).map_err(|_| SourceError::InvalidResponse)?;
        let id = VideoId::try_from(video.as_str())?;
        // spec: docs/specs/tv-prefetch.spec.md#youtube-worker
        let kept = self.prepared.take(&id);
        let start = match kept.map_or_else(
            || {
                yaai_youtube_source::streams::account_inventory(
                    &id,
                    &self.token,
                    PlaybackNonce::from_seed(seed),
                )
            },
            Ok,
        ) {
            Ok(start) => start,
            Err(error) => return Ok(json!({"temporary":error == ResolveError::Temporary})),
        };
        let mut resume = 0;
        if let Some((session, position)) = start.history {
            resume = position.as_millis();
            if !self
                .history
                .as_ref()
                .is_some_and(|(old, item, _)| old == &seed && item == &id)
            {
                self.history = Some((seed, id, session));
            }
        }
        let Ok(inventory) = start.inventory else {
            return Ok(json!({"available":false,"resume":resume}));
        };
        let mut slot = PENDING_RECORDING
            .lock()
            .map_err(|_| SourceError::InvalidResponse)?;
        *slot = Some(PendingRecording {
            key,
            video,
            inventory,
        });
        Ok(json!({"available":true,"resume":resume}))
    }

    /// Load a collection or query and verify an explicit vote.
    fn request(&mut self, action: i32, index: i32, term: &str) -> Result<Value, SourceError> {
        // spec: docs/specs/youtube-source.spec.md#channel-selection
        if action == 54 {
            use std::sync::atomic::{AtomicI32, Ordering};
            static NEXT: AtomicI32 = AtomicI32::new(1);
            self.picker = None;
            let identities = self.token.identities()?;
            let ticket = NEXT.fetch_add(1, Ordering::Relaxed);
            let rows = identities
                .iter()
                .map(|item| {
                    json!({
                        "name":item.name, "handle":item.handle, "image":item.image,
                        "selected": self.token.is_current(item)
                    })
                })
                .collect::<Vec<_>>();
            self.picker = Some((ticket, identities));
            return Ok(json!({"identities":rows,"ticket":ticket}));
        }
        // spec: docs/specs/tv-prefetch.spec.md#youtube-worker
        if !ahead::reads(action) {
            self.ahead.clear();
            self.prepared.clear();
        }
        if ahead::takes(action) {
            return self.taking(|account| account.route(action, index, term));
        }
        match action {
            ahead::FEED | ahead::ROW | ahead::PAGE | ahead::BROADCASTS => {
                return self.warm(action, index, term);
            }
            ahead::RECORDING => return self.prepare(term),
            _ => {}
        }
        self.route(action, index, term)
    }

    /// Dispatch one action to its route, after the read-ahead mode is chosen.
    fn route(&mut self, action: i32, index: i32, term: &str) -> Result<Value, SourceError> {
        // spec: docs/specs/youtube-source.spec.md#search-and-subscriptions
        if action == 47 && index == -1 {
            return self.uploads(term);
        }
        match action {
            36 => return self.more_row(index),
            37 => return self.live_chat(index, term),
            39 | 40 => return self.watch_later_row(action == 40),
            56 => return self.length_rows(),
            41..=43 => return self.broadcasts(action),
            _ => {}
        }
        // spec: docs/specs/youtube-source.spec.md#more-videos-from-this-channel
        if action == choices::CHANNEL_VIDEOS {
            return choices::channel_videos(&self.client, &self.token, index, term);
        }
        if matches!(action, 20..=27) {
            return self.discuss(action, index, term);
        }
        // spec: docs/specs/tv-streams.spec.md#public-recording-request
        if action == 28 {
            return self.play(term);
        }
        if action == 6 {
            return self.progress(term);
        }
        if matches!(action, 0 | 5) {
            return self.browse(index, term, action == 5);
        }
        let (term, selection) = if action == 33 {
            let (key, position) = term.split_once('|').ok_or(SourceError::InvalidResponse)?;
            (
                key,
                Some(
                    position
                        .parse::<usize>()
                        .map_err(|_| SourceError::InvalidResponse)?,
                ),
            )
        } else {
            (term, None)
        };
        let id = if index == -1 {
            VideoId::try_from(term)?
        } else {
            usize::try_from(index)
                .ok()
                .and_then(|i| self.videos.get(i))
                .ok_or(SourceError::InvalidVideoId)?
                .id
                .clone()
        };
        // screen: docs/screens/livestreams.screen.md#behaviours
        if action == 44 {
            let (author, views) = self.client.live_audience(&self.token, &id)?;
            return Ok(json!({"author":author,"views":views}));
        }
        // spec: docs/specs/youtube-source.spec.md#video-tile-labels
        if action == 46 && index == -1 {
            let labels = self.client.recording_labels(&self.token, &id)?;
            return Ok(
                json!({"channel":labels.channel,"published":labels.published,"views":labels.views}),
            );
        }
        // spec: docs/specs/youtube-source.spec.md#remove-from-watch-history
        if action == 45 && index == -1 {
            let cursor = self
                .videos
                .iter()
                .position(|video| video.id == id)
                .and_then(|position| {
                    self.history_pages
                        .iter()
                        .rev()
                        .find(|(start, _)| *start <= position)
                })
                .map(|(_, key)| key.as_str());
            self.client.remove_from_history(&self.token, &id, cursor)?;
            return Ok(json!({"removed":id.as_str()}));
        }
        if matches!(action, 29..=34 | 38) {
            return self
                .choices
                .request(&self.client, &self.token, &id, action, selection);
        }
        if matches!(action, 7..=9) {
            return self.save_later(action, &id);
        }
        let before = self.client.rating(&self.token, &id)?;
        let desired = match action {
            1 => before,
            2 => Rating::Like,
            3 => Rating::Unrated,
            4 => Rating::Dislike,
            _ => return Err(SourceError::InvalidResponse),
        };
        if desired != before {
            self.client.set_rating(&self.token, &id, before, desired)?;
            if self.client.rating(&self.token, &id)? != desired {
                return Err(SourceError::InvalidResponse);
            }
        }
        Ok(json!({"liked":desired==Rating::Like,"disliked":desired==Rating::Dislike}))
    }
}

/// Run only on the activity's account executor. The JVM owns all strings for the
/// current local frame. Returning or interrupting the worker drops its session.
// SAFETY: The name identifies the single matching private native instance method.
#[expect(
    unsafe_code,
    reason = "JVM entry point requires a stable exported name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_os_yaai_tv_HomeActivity_account<'local>(
    mut unowned: EnvUnowned<'local>,
    host: JObject<'local>,
    directory: JString<'local>,
    data: JString<'local>,
    registration: jni::objects::JByteArray<'local>,
) {
    unowned.with_env(|env| -> jni::errors::Result<()> {
        let directory = std::path::PathBuf::from(directory.to_string());
        let registration = env.convert_byte_array(registration)?;
        let data = data.to_string();
        let mut handoff = (!data.is_empty()).then_some(data);
        let mut active: Option<Viewer> = None;
        // spec: docs/specs/tv-prefetch.spec.md#youtube-worker
        let mut spare: Option<Viewer> = None;
        let mut prefer_custom = false;
        loop {
            let action = env.call_method(&host, jni_str!("nextAction"), jni_sig!("()I"), &[])?.i()?;
            if action == -2 {
                active = None;
                continue;
            }
            if action < 0 {
                return Ok(());
            }
            let index = env.call_method(&host, jni_str!("itemIndex"), jni_sig!("()I"), &[])?.i()?;
            let query = env.with_local_frame(2, |frame| -> jni::errors::Result<String> {
                let value = frame.call_method(&host, jni_str!("itemQuery"), jni_sig!("()Ljava/lang/String;"), &[])?.l()?;
                Ok(frame.cast_local::<JString<'_>>(value)?.to_string())
            })?;
            let raw = env.call_method(&host, jni_str!("itemOwner"), jni_sig!("()J"), &[])?.j()?;
            let owner = ProfileId(u64::try_from(raw).unwrap_or_default());
            let reply = (|| -> Result<Value, WorkerError> {
                if action == 14 {
                    active = None;
                    spare = None;
                    let saved = save_custom_client(&directory, &query)?;
                    prefer_custom = true;
                    return Ok(saved);
                }
                let current = active.as_ref().is_some_and(|session| session.matches(owner));
                let spared = spare.as_ref().is_some_and(|session| session.matches(owner));
                let viewer = if matches!(action, 48..=52) && !current {
                    if !spared {
                        spare = None;
                        spare = Some(Viewer::open(&directory, owner, &registration, false)?);
                    }
                    spare.as_mut()
                } else {
                    if !current {
                        active = None;
                        let use_custom = std::mem::take(&mut prefer_custom);
                        active = if spared && !use_custom {
                            spare.take()
                        } else {
                            Some(Viewer::open(&directory, owner, &registration, use_custom)?)
                        };
                    }
                    active.as_mut()
                }.ok_or(SourceError::InvalidResponse)?;
                if matches!(action, 0 | 5 | 36 | 41..=43 | 46 | 47 | 28 | 48..=52 | 56) {
                    let vm = env.get_java_vm().map_err(|_| SourceError::Transport)?;
                    let receiver = env.new_global_ref(&host).map_err(|_| SourceError::Transport)?;
                    return yaai_youtube_source::collection_read(move || {
                        vm.attach_current_thread(|frame| {
                            frame.call_method(&receiver, jni_str!("itemCurrent"), jni_sig!("()Z"), &[])?.z()
                        }).unwrap_or(false)
                    }, || viewer.run(action,index,&query,&mut handoff, || true));
                }
                viewer.run(action,index,&query,&mut handoff, || {
                    env.call_method(&host, jni_str!("itemCurrent"), jni_sig!("()Z"), &[])
                        .and_then(jni::objects::JValueOwned::z).unwrap_or(false)
                })
            })().unwrap_or_else(|error| match error {
                WorkerError::NeedCustomClient { denied } => {
                    json!({"error":true,"needClient":true,"clientDenied":denied})
                }
                WorkerError::Source(source) => {
                    json!({"error":true,"signIn":matches!(source, SourceError::Revoked | SourceError::NoRefreshToken | SourceError::InsufficientScope),"unpaired":source==SourceError::MissingConfiguration})
                }
            });
            env.with_local_frame(4, |frame| -> jni::errors::Result<()> {
                let payload = JString::from_str(frame, reply.to_string())?;
                let _ = frame.call_method(&host, jni_str!("deliver"), jni_sig!("(Ljava/lang/String;)V"), &[JValue::Object(&payload)])?;
                Ok(())
            })?;
        }
    }).resolve::<ThrowRuntimeExAndDefault>();
}

/// Download a public thumbnail through the source's host and size checks.
/// The VM owns input and output arrays for the current call.
// SAFETY: The JVM resolves this single private native method by the declared symbol.
#[expect(
    unsafe_code,
    reason = "JVM entry point requires a stable exported name"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_os_yaai_tv_HomeActivity_thumbnail<'local>(
    mut unowned: EnvUnowned<'local>,
    _host: JObject<'local>,
    url: JString<'local>,
) -> jni::objects::JByteArray<'local> {
    unowned
        .with_env(|env| {
            let bytes = yaai_youtube_source::thumbnail(&url.to_string()).unwrap_or_default();
            env.byte_array_from_slice(&bytes)
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

// screen: docs/screens/youtube-playback-controls.screen.md
/// Recheck the exact title before exposing signed endpoints to the video surface.
/// JVM owns every string for the local frame. No locator enters screen state.
/// This name is bound only by the matching private native method.
#[expect(unsafe_code, reason = "JVM entry point")]
#[unsafe(no_mangle)]
extern "system" fn Java_os_yaai_tv_HomeActivity_streams<'local>(
    mut unowned: EnvUnowned<'local>,
    _host: JObject<'local>,
    requested: JString<'local>,
    lookup: JString<'local>,
) -> JString<'local> {
    unowned
        .with_env(|env| {
            CAPTIONS.set(Vec::new());
            RECORDINGS.set(None);
            STORYBOARD.set(None);
            let id = requested.to_string();
            let plan = claim_recording(&lookup.to_string(), &id)
                .map_or_else(|| yaai_youtube_source::streams::recording_inventory(&id), Ok);
            if matches!(plan, Err(ResolveError::Temporary)) {
                return JString::from_str(env, r#"{"temporary":true}"#);
            }
            let plan = plan.ok();
            let result = plan.map_or_else(String::new, |inventory| {
                let RecordingInventory {
                    presentation: p, captions: tracks, choices, storyboard, audio, agent,
                } = inventory;
                let audio_names = audio.iter().map(|a| a.name.as_str()).collect::<Vec<_>>();
                STORYBOARD.set(storyboard.map(|board| (id.clone(),board)));
                let names = tracks.iter().map(|t| json!({"name":t.name(),"language":t.language(),"automatic":t.automatic()})).collect::<Vec<_>>();
                CAPTIONS.set(tracks);
                let heights = choices.iter().map(|(height, _)| *height).collect::<Vec<_>>();
                let selected = choices.iter().find(|(_, plan)| *plan == p).map(|(height,_)| *height);
                let result = json!({"video":p.video,"audio":p.audio,"live":p.live,"captions":names,"agent":agent,
                       "heights":heights,"selected":selected,"audioNames":audio_names}).to_string();
                if !p.live && selected.is_some() && (choices.len() > 1 || audio.len() > 1) {
                    RECORDINGS.set(Some(RecordingChoices { agent, id, choices, audio }));
                }
                result
            });
            JString::from_str(env, result)
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

/// One recording's approved stream pairs, private to the resolver thread.
/// spec: docs/specs/android-video.spec.md#transport
struct RecordingChoices {
    /// Keep the selected client across manual rendition changes.
    agent: &'static str,
    /// Exact public recording identity.
    id: String,
    /// One complete native plan for each height.
    choices: Vec<(u32, yaai_youtube_source::streams::Resolved)>,
    /// Approved direct audio streams for this recording only.
    audio: Vec<yaai_youtube_source::streams::RecordingAudio>,
}

/// Return one validated pair without another player request.
/// JVM-owned strings live only for the duration of this native method.
/// spec: docs/specs/android-video.spec.md#transport
#[expect(unsafe_code, reason = "JVM entry point")]
#[unsafe(no_mangle)]
extern "system" fn Java_os_yaai_tv_HomeActivity_rendition<'local>(
    mut unowned: EnvUnowned<'local>,
    _host: JObject<'local>,
    requested: JString<'local>,
    height: i32,
    track: i32,
) -> JString<'local> {
    unowned
        .with_env(|env| {
            let id = requested.to_string();
            let result = RECORDINGS.with_borrow(|inventory| {
                let recording = inventory.as_ref().filter(|r| r.id == id)?;
                let wanted = u32::try_from(height).ok()?;
                let (_, pair) = recording.choices.iter().find(|(h, _)| *h == wanted)?;
                let audio = match (recording.audio.as_slice(), track, pair.audio.as_deref()) {
                    ([], 0, original) => original,
                    (tracks, index, Some(_)) => {
                        Some(tracks.get(usize::try_from(index).ok()?)?.url.as_str())
                    }
                    _ => return None,
                };
                Some(json!({"video":pair.video,"audio":audio,"agent":recording.agent}).to_string())
            });
            JString::from_str(env, result.unwrap_or_default())
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

/// Send sheet metadata as four big-endian integers followed by JPEG bytes on cache miss.
/// Both the host and requested ID are local JVM references, never retained.
/// spec: docs/specs/android-video.spec.md#seek-previews
#[expect(unsafe_code, reason = "JVM entry point")]
#[unsafe(no_mangle)]
extern "system" fn Java_os_yaai_tv_HomeActivity_previewFrame<'local>(
    mut unowned: EnvUnowned<'local>,
    _host: JObject<'local>,
    requested: JString<'local>,
    position: i64,
    known: i32,
) -> jni::objects::JByteArray<'local> {
    unowned
        .with_env(|env| {
            let id = requested.to_string();
            let bytes = STORYBOARD.with_borrow(|inventory| {
                let (video, board) = inventory.as_ref()?;
                if video != &id {
                    return None;
                }
                let (index, cell, columns, rows) = board.frame(u64::try_from(position).ok()?)?;
                let mut data = Vec::with_capacity(16);
                for value in [index, cell, columns, rows] {
                    data.extend_from_slice(&value.to_be_bytes());
                }
                if u32::try_from(known).ok() != Some(index) {
                    data.extend(board.sheet(index).ok()?);
                }
                Some(data)
            });
            env.byte_array_from_slice(bytes.as_deref().unwrap_or_default())
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

thread_local! {
    /// One public recording on the serial resolver. No account credentials.
    static STORYBOARD: std::cell::RefCell<Option<(String, yaai_youtube_source::streams::Storyboard)>> = const { std::cell::RefCell::new(None) };
    /// Release stream alternatives with captions on close or replacement.
    static RECORDINGS: std::cell::RefCell<Option<RecordingChoices>> = const { std::cell::RefCell::new(None) };
    /// Signed addresses live only on the serial playback resolver, outside view state.
    static CAPTIONS: std::cell::RefCell<Vec<yaai_youtube_source::streams::CaptionTrack>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Fetch the selected recording track. A negative index releases the inventory.
/// spec: docs/specs/tv-streams.spec.md#recording-captions
/// JVM-owned references are local to this call and match the private declaration.
#[expect(unsafe_code, reason = "JNI entry point")]
#[unsafe(no_mangle)]
extern "system" fn Java_os_yaai_tv_HomeActivity_caption<'local>(
    mut unowned: EnvUnowned<'local>,
    _host: JObject<'local>,
    requested: JString<'local>,
    index: i32,
) -> jni::objects::JByteArray<'local> {
    unowned
        .with_env(|env| {
            let bytes = if let Ok(index) = usize::try_from(index) {
                let video = requested.to_string();
                CAPTIONS.with_borrow(|tracks| tracks.get(index)?.webvtt(&video).ok())
            } else {
                CAPTIONS.set(Vec::new());
                RECORDINGS.set(None);
                STORYBOARD.set(None);
                None
            };
            env.byte_array_from_slice(bytes.as_deref().unwrap_or_default())
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}
