//! One active TV grid and one recording. Each has a separate cancellation flag.
//! screen: docs/screens/youtube-home.screen.md
//! spec: docs/specs/youtube-source.spec.md#community-services
use jni::{
    EnvUnowned,
    errors::ThrowRuntimeExAndDefault,
    objects::{JByteArray, JObject, JString},
};
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use yaai_youtube_source::community::{self, Skipper};

/// Only worker cancellation and public segment boundaries survive a native call.
struct Job {
    /// Unique within the process, including replacement activities.
    id: i64,
    /// Checked during each network transfer.
    cancelled: Arc<AtomicBool>,
    /// Present only after a successful recording lookup.
    skips: Option<Skipper>,
}

/// A worker clones only the cancellation flag. Never hold a lock across I/O.
type Slot = Mutex<Option<Job>>;
/// A single foreground surface owns the current grid.
static GRID: Slot = Mutex::new(None);
/// Independent of the grid so that switching recordings leaves thumbnails intact.
static VIDEO: Slot = Mutex::new(None);

/// Get the flag only if the work is still wanted.
fn flag(slot: &Slot, id: i64) -> Option<Arc<AtomicBool>> {
    let guard = slot.lock().ok()?;
    Some(Arc::clone(
        &guard.as_ref().filter(|job| job.id == id)?.cancelled,
    ))
}

/// Replace a job or cancel the matching one. A late close cannot affect another activity.
/// JVM supplies primitives matching the sole private native declaration.
#[expect(unsafe_code, reason = "JNI entry point")]
#[unsafe(no_mangle)]
extern "system" fn Java_os_yaai_tv_Community_job(
    _env: *mut jni_sys::JNIEnv,
    _host: jni_sys::jobject,
    video: jni_sys::jboolean,
    id: i64,
    start: jni_sys::jboolean,
) {
    let slot = if video { &VIDEO } else { &GRID };
    let Ok(mut guard) = slot.lock() else { return };
    if !start && guard.as_ref().is_none_or(|job| job.id != id) {
        return;
    }
    if let Some(old) = guard.take() {
        old.cancelled.store(true, Ordering::Relaxed);
    }
    if start {
        *guard = Some(Job {
            id,
            cancelled: Arc::default(),
            skips: None,
        });
    }
}

/// Read public sponsor spans on the dedicated playback metadata worker.
/// References are valid only for the duration of this JVM call.
#[expect(unsafe_code, reason = "JNI entry point")]
#[unsafe(no_mangle)]
extern "system" fn Java_os_yaai_tv_Community_sponsors<'local>(
    mut unowned: EnvUnowned<'local>,
    _host: JObject<'local>,
    id: i64,
    video: JString<'local>,
) -> JString<'local> {
    unowned
        .with_env(|env| {
            let spans = flag(&VIDEO, id).and_then(|cancelled| {
                community::tv_segments(&video.to_string(), &|| cancelled.load(Ordering::Relaxed))
                    .ok()
            });
            let Some(spans) = spans else {
                return JString::from_str(env, "[]");
            };
            // Snapshot the bounded intervals once before the skipper consumes them.
            let ranges: Vec<_> = spans
                .iter()
                .map(|(span, action)| {
                    (
                        span.start,
                        span.end,
                        span.video_duration,
                        *action == community::SegmentAction::Mute,
                    )
                })
                .collect();
            let skips = spans
                .into_iter()
                .filter_map(|(span, action)| match action {
                    community::SegmentAction::Skip => Some(span),
                    community::SegmentAction::Mute => None,
                })
                .collect();
            if let Ok(mut guard) = VIDEO.lock()
                && let Some(job) = guard.as_mut().filter(|job| job.id == id)
            {
                job.skips = Some(Skipper::new(skips));
            }
            JString::from_str(env, serde_json::json!(ranges).to_string())
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

/// Whether a grid result carries a reported paid promotion: 1 yes, 0 no, -1 unknown.
/// References are valid only for the duration of this JVM call.
#[expect(unsafe_code, reason = "JNI entry point")]
#[unsafe(no_mangle)]
extern "system" fn Java_os_yaai_tv_Community_sponsored<'local>(
    mut unowned: EnvUnowned<'local>,
    _host: JObject<'local>,
    id: i64,
    video: JString<'local>,
) -> i32 {
    unowned
        .with_env(|_env| {
            let answer = flag(&GRID, id).and_then(|cancelled| {
                community::sponsored(&video.to_string(), &|| cancelled.load(Ordering::Relaxed)).ok()
            });
            Ok::<_, jni::errors::Error>(answer.map_or(-1, i32::from))
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

/// Read only the current recording's pending skips. Return a target in seconds, or zero.
/// JVM supplies primitives matching the sole private native declaration.
#[expect(unsafe_code, reason = "JNI entry point")]
#[unsafe(no_mangle)]
extern "system" fn Java_os_yaai_tv_Community_target(
    _env: *mut jni_sys::JNIEnv,
    _host: jni_sys::jobject,
    id: i64,
    position: f64,
    duration: f64,
) -> f64 {
    VIDEO
        .try_lock()
        .ok()
        .and_then(|mut guard| {
            guard
                .as_mut()
                .filter(|job| job.id == id)?
                .skips
                .as_mut()?
                .target(position, Some(duration))
        })
        .unwrap_or_default()
}

/// Read a title and optional canonical frame address, without account state.
/// JVM owns local references for this call.
#[expect(unsafe_code, reason = "JNI entry point")]
#[unsafe(no_mangle)]
extern "system" fn Java_os_yaai_tv_Community_branding<'local>(
    mut unowned: EnvUnowned<'local>,
    _host: JObject<'local>,
    id: i64,
    video: JString<'local>,
) -> JString<'local> {
    unowned
        .with_env(|env| {
            let result = flag(&GRID, id).and_then(|cancelled| {
                let url = format!("https://www.youtube.com/watch?v={video}");
                let brand = community::tv_branding(&url, &cancelled).ok()?;
                let frame = brand.thumbnail.and_then(|t| t.address());
                Some(serde_json::json!({"title":brand.title,"frame":frame}).to_string())
            });
            JString::from_str(env, result.unwrap_or_default())
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

/// A displayable frame is optional. Refuse redirects and unverified origins in the adapter.
/// JVM owns local references for this call.
#[expect(unsafe_code, reason = "JNI entry point")]
#[unsafe(no_mangle)]
extern "system" fn Java_os_yaai_tv_Community_frame<'local>(
    mut unowned: EnvUnowned<'local>,
    _host: JObject<'local>,
    id: i64,
    address: JString<'local>,
) -> JByteArray<'local> {
    unowned
        .with_env(|env| {
            let bytes = flag(&GRID, id)
                .and_then(|cancelled| community::thumbnail(&address.to_string(), &cancelled).ok());
            env.byte_array_from_slice(bytes.as_deref().unwrap_or_default())
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}
