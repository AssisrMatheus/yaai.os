//! Narrow dynamic libmpv C ABI wrapper. All pointers remain on the session worker.
//! spec: docs/specs/gpui-adapter.spec.md#youtube-native-playback-poc

use super::PlaybackError;
use libloading::Library;
use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::ptr::{self, NonNull};

/// C render parameter; pointed-to Rust storage is borrowed only during the call.
#[repr(C)]
struct Param {
    /// `mpv_render_param_type` from the pinned 0.42 headers.
    kind: c_int,
    /// Borrowed parameter storage; libmpv never owns or releases it.
    data: *mut c_void,
}

/// Borrowed `mpv_event`, valid until the next `mpv_wait_event` call.
#[repr(C)]
struct Event {
    /// `mpv_event_id`.
    id: c_int,
    /// Error code.
    error: c_int,
    /// Unused asynchronous request identifier.
    userdata: u64,
    /// Event-specific borrowed payload.
    data: *mut c_void,
}

/// End-of-file payload; libmpv owns it until the next event read.
#[repr(C)]
struct EndFile {
    /// `mpv_end_file_reason`.
    reason: c_int,
    /// Playback error, negative on failure.
    error: c_int,
}

/// Dynamic functions and their live native resources, confined to one thread.
/// Render context is freed before the player; library is unloaded last.
pub(super) struct Player {
    /// Keeps every resolved symbol valid until native resources are destroyed.
    library: Library,
    /// Owned mpv handle, released by `mpv_terminate_destroy`.
    handle: NonNull<c_void>,
    /// Owned render context, released by `mpv_render_context_free`.
    render: Option<NonNull<c_void>>,
    /// Validated release function, held while the library is loaded.
    free: unsafe extern "C" fn(*mut c_void),
    /// Validated player release function, held while the library is loaded.
    destroy: unsafe extern "C" fn(*mut c_void),
}

/// Resolve a pinned C ABI symbol while its library remains borrowed.
#[expect(
    unsafe_code,
    reason = "BP-RUST-104: dynamic libmpv symbol resolution is confined to this FFI adapter."
)]
fn symbol<'a, T>(
    library: &'a Library,
    name: &[u8],
) -> Result<libloading::Symbol<'a, T>, PlaybackError> {
    // SAFETY: only this module calls this helper, with signatures from mpv 0.42's public C headers.
    unsafe { library.get(name) }.map_err(|_| PlaybackError::Unavailable)
}

/// The picker takes the first track at a new resolution. Preserve extractor order for tied rates.
fn ordered_qualities(mut tracks: Vec<(i64, u32, f64)>) -> Vec<(i64, u32)> {
    tracks.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| b.2.total_cmp(&a.2)));
    tracks.into_iter().map(|(id, size, _)| (id, size)).collect()
}

/// Map native status without leaking signed URLs or subprocess diagnostics.
fn checked(status: c_int) -> Result<(), PlaybackError> {
    if status < 0 {
        Err(PlaybackError::Unavailable)
    } else {
        Ok(())
    }
}

#[expect(
    unsafe_code,
    reason = "BP-RUST-104: libmpv owns the native handle and borrows validated C arguments only for each call."
)]
impl Player {
    /// Load only the app-owned library and prohibit native window creation.
    pub(super) fn open(url: &str, cache: Option<&super::DiskCache>) -> Result<Self, PlaybackError> {
        let runtime = std::env::current_exe()
            .map_err(|_| PlaybackError::Unavailable)?
            .parent()
            .ok_or(PlaybackError::Unavailable)?
            .join("playback");
        Self::open_at(&runtime, url, cache)
    }

    /// Initialize a player against a known application runtime directory.
    fn open_at(
        runtime: &std::path::Path,
        url: &str,
        cache: Option<&super::DiskCache>,
    ) -> Result<Self, PlaybackError> {
        let filename = if cfg!(target_os = "macos") {
            "libmpv.2.dylib"
        } else {
            "libmpv.so.2"
        };
        // SAFETY: the build tool stages the pinned libmpv and its dependency closure at this absolute app-owned path.
        let library = unsafe { Library::new(runtime.join("lib").join(filename)) }
            .map_err(|_| PlaybackError::Unavailable)?;
        let free =
            *symbol::<unsafe extern "C" fn(*mut c_void)>(&library, b"mpv_render_context_free\0")?;
        let destroy =
            *symbol::<unsafe extern "C" fn(*mut c_void)>(&library, b"mpv_terminate_destroy\0")?;
        let create = symbol::<unsafe extern "C" fn() -> *mut c_void>(&library, b"mpv_create\0")?;
        // SAFETY: symbol has mpv_create's exact C signature and its library is alive.
        let handle = NonNull::new(unsafe { create() }).ok_or(PlaybackError::Unavailable)?;
        let mut player = Self {
            library,
            handle,
            render: None,
            free,
            destroy,
        };
        for (name, value) in [
            ("config", "no"),
            ("terminal", "no"),
            ("msg-level", "all=no"),
            ("vo", "libmpv"),
            ("hwdec", "auto-copy"),
            ("load-scripts", "no"),
            ("ytdl", "yes"),
            ("flatten-editions", "yes"),
            ("sid", "no"),
            ("sub-auto", "no"),
            ("osd-level", "0"),
            ("osc", "no"),
            ("input-default-bindings", "no"),
            ("input-vo-keyboard", "no"),
            ("idle", "yes"),
            ("keep-open", "no"),
        ] {
            player.option(name, value)?;
        }
        // INV-PLAYBACK-002: read ahead to the end and keep played data, on disk within the budget.
        if let Some(cache) = cache {
            let bytes = cache.per_direction.to_string();
            player.option("cache", "yes")?;
            player.option("cache-on-disk", "yes")?;
            player.option("demuxer-cache-dir", &cache.directory)?;
            player.option("demuxer-max-bytes", &bytes)?;
            player.option("demuxer-max-back-bytes", &bytes)?;
        }
        let extractor = runtime.join("extract");
        let bun = runtime.join("bun");
        player.option(
            "script-opts",
            &format!("ytdl_hook-ytdl_path={}", extractor.display()),
        )?;
        player.option("ytdl-raw-options", &format!("format-sort=res:720,ignore-config=,no-playlist=,no-js-runtimes=,js-runtimes=bun:{},socket-timeout=15,retries=1,extractor-retries=1", bun.display()))?;
        let initialize = symbol::<unsafe extern "C" fn(*mut c_void) -> c_int>(
            &player.library,
            b"mpv_initialize\0",
        )?;
        // SAFETY: handle is owned, uninitialized, non-null and accessed only on this worker.
        checked(unsafe { initialize(player.handle.as_ptr()) })?;
        let create_render = symbol::<
            unsafe extern "C" fn(*mut *mut c_void, *mut c_void, *mut Param) -> c_int,
        >(&player.library, b"mpv_render_context_create\0")?;
        let mut render = ptr::null_mut();
        let mut params = [
            Param {
                kind: 1,
                data: c"sw".as_ptr().cast_mut().cast(),
            },
            Param {
                kind: 0,
                data: ptr::null_mut(),
            },
        ];
        // SAFETY: params is terminated, API name is a static C string, output points to writable storage, handle is initialized.
        checked(unsafe {
            create_render(&raw mut render, player.handle.as_ptr(), params.as_mut_ptr())
        })?;
        player.render = Some(NonNull::new(render).ok_or(PlaybackError::Unavailable)?);
        player.command(&["loadfile", url])?;
        Ok(player)
    }

    /// Set a string option before initialization, with temporary C storage.
    fn option(&self, name: &str, value: &str) -> Result<(), PlaybackError> {
        let name = CString::new(name).map_err(|_| PlaybackError::Unavailable)?;
        let value = CString::new(value).map_err(|_| PlaybackError::Unavailable)?;
        let set = symbol::<unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> c_int>(
            &self.library,
            b"mpv_set_option_string\0",
        )?;
        // SAFETY: handle is live; both C strings are terminated and borrowed only until the call returns.
        checked(unsafe { set(self.handle.as_ptr(), name.as_ptr(), value.as_ptr()) })
    }

    /// Read an integer track or display property when available.
    pub(super) fn integer(&self, name: &CStr) -> Result<Option<i64>, PlaybackError> {
        let get = symbol::<
            unsafe extern "C" fn(*mut c_void, *const c_char, c_int, *mut c_void) -> c_int,
        >(&self.library, b"mpv_get_property\0")?;
        let mut value = 0_i64;
        // SAFETY: MPV_FORMAT_INT64 writes one aligned i64 while the handle and name are live.
        let status = unsafe {
            get(
                self.handle.as_ptr(),
                name.as_ptr(),
                4,
                (&raw mut value).cast(),
            )
        };
        Ok((status >= 0).then_some(value))
    }

    /// Enumerate video resolutions without transferring provider URLs to the UI.
    pub(super) fn qualities(&self, count: i64) -> Result<Vec<(i64, u32)>, PlaybackError> {
        let mut tracks = Vec::new();
        for index in 0..count.min(1024) {
            let read = |field: &str| {
                let name = CString::new(format!("track-list/{index}/{field}"))
                    .map_err(|_| PlaybackError::Unavailable)?;
                self.integer(&name)
            };
            if let (Some(w), Some(h), Some(id)) = (read("demux-w")?, read("demux-h")?, read("id")?)
                && let Ok(size) = u32::try_from(w.min(h))
                && size > 0
                && read("image")? != Some(1)
            {
                let fps_name = CString::new(format!("track-list/{index}/demux-fps"))
                    .map_err(|_| PlaybackError::Unavailable)?;
                tracks.push((id, size, self.number(&fps_name)?.unwrap_or_default()));
            }
        }
        Ok(ordered_qualities(tracks))
    }

    /// Read the pause flag in its native mpv representation.
    pub(super) fn paused(&self) -> bool {
        let Ok(get) = symbol::<
            unsafe extern "C" fn(*mut c_void, *const c_char, c_int, *mut c_void) -> c_int,
        >(&self.library, b"mpv_get_property\0") else {
            return false;
        };
        let mut value: c_int = 0;
        // SAFETY: MPV_FORMAT_FLAG writes a C int, with a live handle and static property name.
        let status = unsafe {
            get(
                self.handle.as_ptr(),
                c"pause".as_ptr(),
                3,
                (&raw mut value).cast(),
            )
        };
        status >= 0 && value != 0
    }

    /// Queue a command without waiting on extraction or playback.
    pub(super) fn command(&self, args: &[&str]) -> Result<(), PlaybackError> {
        let strings = args
            .iter()
            .map(|arg| CString::new(*arg))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|_| PlaybackError::Unavailable)?;
        let mut pointers: Vec<_> = strings.iter().map(|arg| arg.as_ptr()).collect();
        pointers.push(ptr::null());
        let command = symbol::<
            unsafe extern "C" fn(*mut c_void, u64, *const *const c_char) -> c_int,
        >(&self.library, b"mpv_command_async\0")?;
        // SAFETY: null-terminated pointer array and C strings remain alive throughout the call; mpv copies async arguments.
        checked(unsafe { command(self.handle.as_ptr(), 0, pointers.as_ptr()) })
    }

    /// Read a numeric property; `None` while the player cannot report it yet.
    pub(super) fn number(&self, name: &CStr) -> Result<Option<f64>, PlaybackError> {
        let get = symbol::<
            unsafe extern "C" fn(*mut c_void, *const c_char, c_int, *mut c_void) -> c_int,
        >(&self.library, b"mpv_get_property\0")?;
        let mut value = 0.0_f64;
        // SAFETY: live handle, terminated name, MPV_FORMAT_DOUBLE (5) writes one f64 into this exclusive local.
        let status = unsafe {
            get(
                self.handle.as_ptr(),
                name.as_ptr(),
                5,
                (&raw mut value).cast(),
            )
        };
        Ok((status >= 0 && value.is_finite()).then_some(value))
    }

    /// Drain native events without blocking; only EOF completes the session.
    pub(super) fn finished(&self) -> Result<bool, PlaybackError> {
        let wait = symbol::<unsafe extern "C" fn(*mut c_void, f64) -> *const Event>(
            &self.library,
            b"mpv_wait_event\0",
        )?;
        for _ in 0..64 {
            // SAFETY: live handle, zero timeout, single event consumer on this worker.
            let event = unsafe { wait(self.handle.as_ptr(), 0.) };
            // SAFETY: libmpv returns an aligned initialized event, borrowed until next wait; reject null first.
            let event = unsafe { event.as_ref() }.ok_or(PlaybackError::Unavailable)?;
            if event.error < 0 {
                return Err(PlaybackError::Unavailable);
            }
            match event.id {
                0 => return Ok(false),
                1 => return Err(PlaybackError::Unavailable),
                7 => {
                    // SAFETY: MPV_EVENT_END_FILE's payload starts with two C ints, owned and valid until next wait.
                    let end = unsafe { event.data.cast::<EndFile>().as_ref() }
                        .ok_or(PlaybackError::Unavailable)?;
                    return if end.error < 0 || end.reason == 4 {
                        Err(PlaybackError::Unavailable)
                    } else {
                        Ok(true)
                    };
                }
                _ => {}
            }
        }
        Ok(false)
    }

    /// Render a changed frame directly into the BGRA allocation passed to GPUI.
    pub(super) fn render(
        &mut self,
        width: u32,
        height: u32,
        resized: bool,
    ) -> Result<Option<Vec<u8>>, PlaybackError> {
        let context = self.render.ok_or(PlaybackError::Unavailable)?;
        let update = symbol::<unsafe extern "C" fn(*mut c_void) -> u64>(
            &self.library,
            b"mpv_render_context_update\0",
        )?;
        // SAFETY: this worker exclusively owns the initialized render context.
        if unsafe { update(context.as_ptr()) } & 1 == 0 && !resized {
            return Ok(None);
        }
        let width = c_int::try_from(width).map_err(|_| PlaybackError::Unavailable)?;
        let height = c_int::try_from(height).map_err(|_| PlaybackError::Unavailable)?;
        let mut stride = usize::try_from(width)
            .ok()
            .and_then(|w| w.checked_mul(4))
            .ok_or(PlaybackError::Unavailable)?;
        let required = usize::try_from(height)
            .ok()
            .and_then(|h| h.checked_mul(stride))
            .ok_or(PlaybackError::Unavailable)?;
        if width <= 0 || height <= 0 {
            return Err(PlaybackError::Unavailable);
        }
        let mut pixels = vec![0_u8; required];
        let mut dimensions = [width, height];
        let mut params = [
            Param {
                kind: 17,
                data: dimensions.as_mut_ptr().cast(),
            },
            Param {
                kind: 18,
                data: c"bgra".as_ptr().cast_mut().cast(),
            },
            Param {
                kind: 19,
                data: (&raw mut stride).cast(),
            },
            Param {
                kind: 20,
                data: pixels.as_mut_ptr().cast(),
            },
            Param {
                kind: 0,
                data: ptr::null_mut(),
            },
        ];
        let render = symbol::<unsafe extern "C" fn(*mut c_void, *mut Param) -> c_int>(
            &self.library,
            b"mpv_render_context_render\0",
        )?;
        // SAFETY: terminated parameter array, positive dimensions, checked stride and exact writable buffer length.
        // libmpv borrows these pointers only for this call; no Rust aliases access the buffer meanwhile.
        checked(unsafe { render(context.as_ptr(), params.as_mut_ptr()) })?;
        Ok(Some(pixels))
    }
}

#[expect(
    unsafe_code,
    reason = "BP-RUST-104: release native resources in the C API's required order."
)]
impl Drop for Player {
    fn drop(&mut self) {
        if let Some(context) = self.render.take() {
            // SAFETY: uniquely owned live context, freed once before its player, library is alive.
            unsafe { (self.free)(context.as_ptr()) };
        }
        // SAFETY: uniquely owned player, render context freed, no other callers remain; library is alive.
        unsafe { (self.destroy)(self.handle.as_ptr()) };
    }
}

#[cfg(test)]
mod tests {
    //! Exercise the real bundled C ABI with generated offline video.
    use super::*;
    use std::time::{Duration, Instant};

    /// A lower-rate variant listed first must not lower FPS when selecting a new resolution.
    #[test]
    fn prefers_high_frame_rates_within_each_resolution() {
        let tracks = vec![
            (1, 1080, 30.),
            (2, 720, 60.),
            (3, 1080, 59.94),
            (4, 1080, 59.94),
        ];
        assert_eq!(
            ordered_qualities(tracks),
            [(2, 720), (3, 1080), (4, 1080), (1, 1080)]
        );
    }

    /// Measure offscreen delivery of a generated 60 FPS pattern after startup.
    #[test]
    #[ignore = "requires the staged native runtime and an idle host for timing"]
    #[expect(
        clippy::disallowed_methods,
        clippy::print_stderr,
        reason = "This optional native benchmark reports elapsed wall time."
    )]
    fn measure_native_fps() {
        let runtime =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/playback");
        for (width, height) in [(1280, 720), (1920, 1080), (3840, 2160)] {
            let mut player = Player::open_at(
                &runtime,
                &format!("av://lavfi:testsrc2=s={width}x{height}:r=60:d=4"),
                None,
            )
            .unwrap();
            let mut frames = 0;
            let mut start = None;
            let deadline = Instant::now() + Duration::from_secs(15);
            while Instant::now() < deadline && !player.finished().unwrap() {
                let now = Instant::now();
                if let Some(frame) = player.render(width, height, false).unwrap() {
                    drop(std::hint::black_box(frame));
                    if player
                        .number(c"time-pos")
                        .unwrap()
                        .is_some_and(|v| v >= 0.5)
                    {
                        let _ = start.get_or_insert(now);
                        frames += 1;
                    }
                }
                std::thread::sleep(super::super::POLL_INTERVAL.saturating_sub(now.elapsed()));
            }
            let fps = f64::from(frames) / start.unwrap().elapsed().as_secs_f64();
            eprintln!("{width}x{height}: {frames} frames, {fps:.1} fps");
            assert!(Instant::now() < deadline, "the generated clip must finish");
        }
    }

    /// The native renderer produces pictures, accepts controls and completes without opening a window.
    #[test]
    #[ignore = "requires bin/playback-runtime debug on the host before running this optional native test"]
    #[expect(
        clippy::disallowed_methods,
        reason = "The native integration boundary supplies its test deadline."
    )]
    fn bundled_player_renders_and_finishes() {
        let runtime =
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/debug/playback");
        let directory = tempfile::tempdir().unwrap();
        let cache = super::super::DiskCache {
            directory: directory.path().to_str().unwrap().to_owned(),
            per_direction: 1 << 20,
        };
        let mut player = Player::open_at(
            &runtime,
            "av://lavfi:color=c=red:s=160x90:r=10:d=1",
            Some(&cache),
        )
        .unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut frames = 0;
        let mut completed = false;
        player.command(&["set", "pause", "yes"]).unwrap();
        player.command(&["set", "pause", "no"]).unwrap();
        while Instant::now() < deadline {
            if player.finished().unwrap() {
                completed = true;
                break;
            }
            if let Some(pixels) = player.render(160, 90, false).unwrap() {
                frames += 1;
                if frames == 2 {
                    let count = player.integer(c"track-list/count").unwrap().unwrap();
                    let selected = player.integer(c"vid").unwrap().unwrap();
                    assert!(player.qualities(count).unwrap().contains(&(selected, 90)));
                    let buffered = player.number(c"demuxer-cache-time").unwrap();
                    assert!(
                        buffered.is_some_and(|end| end >= 0.9),
                        "CACHE: the whole clip must be read ahead early, got {buffered:?}"
                    );
                }
                if frames > 1 {
                    let [blue, green, red, alpha] = pixels.first_chunk::<4>().copied().unwrap();
                    assert!(
                        red > 200 && green < 40 && blue < 40 && alpha == 255,
                        "FRAME: generated red source must survive native BGRA rendering"
                    );
                }
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(
            completed,
            "EOF: native playback must finish within the test deadline"
        );
        assert!(frames > 1, "FRAME: real libmpv must deliver video pictures");
    }
}
