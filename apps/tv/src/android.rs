//! JNI ingress for the single foreground Home surface.
//! screen: docs/screens/tv-home.screen.md

use super::{Command, Direction, Home, Input, Position};
use jni_sys::{JNIEnv, jlong, jobject};

/// Translate a key or a surface event. Negative event numbers are reserved for host callbacks.
fn dispatch(home: &mut Home, key: i32, index: i32, restored: i32) -> Option<Command> {
    let input = match key {
        -4 => Input::Hover(Position(usize::try_from(index).ok()?)),
        -3 => {
            *home = Home::default();
            return None;
        }
        -2 => {
            home.installed(
                usize::try_from(index).ok()?,
                usize::try_from(restored).ok().map(Position),
            );
            return None;
        }
        -1 => Input::Click(Position(usize::try_from(index).ok()?)),
        4 => Input::Back,
        19 => Input::Move(Direction::Up),
        20 => Input::Move(Direction::Down),
        21 => Input::Move(Direction::Left),
        22 => Input::Move(Direction::Right),
        23 | 66 => Input::Activate,
        _ => return None,
    };
    home.update(input)
}

/// Return the focus in the low word and the requested system operation in the high word.
/// No borrowed Java objects escape the callback. The exported name matches `HomeActivity`'s
/// private instance native method. A JVM call cannot unwind through the system ABI.
// SAFETY: This is the only definition of the qualified JVM symbol in this library.
#[expect(
    unsafe_code,
    reason = "Android resolves this JNI callback by its exact symbol"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_os_yaai_tv_HomeActivity_input(
    _env: *mut JNIEnv,
    _activity: jobject,
    current: i32,
    active: i32,
    count: i32,
    columns: i32,
    key: i32,
    index: i32,
    restored: i32,
) -> jlong {
    {
        let mut home = Home {
            active: usize::try_from(active)
                .ok()
                .filter(|v| matches!(*v, 0 | 2..=7))
                .unwrap_or_default(),
            ..Home::default()
        };
        home.set_columns(usize::try_from(columns).unwrap_or_default());
        home.installed(usize::try_from(count).unwrap_or_default(), None);
        home.focus = usize::try_from(current)
            .ok()
            .filter(|i| *i < home.count.saturating_add(super::TABS))
            .unwrap_or_default();
        let effect = match dispatch(&mut home, key, index, restored) {
            None => 0,
            Some(Command::Feed) => 9,
            Some(Command::Discover) => 1,
            Some(Command::YouTube) => 5,
            Some(Command::Library) => 6,
            Some(Command::Search) => 7,
            Some(Command::Queue) => 8,
            Some(Command::Settings) => 2,
            Some(Command::LiveTv) => 10,
            Some(Command::Streams) => 11,
            Some(Command::Launch(_)) => 4,
        };
        (i64::from(effect) << 32) | i64::try_from(home.focus().0).unwrap_or_default()
    }
}

// screen: docs/screens/youtube-playback-controls.screen.md
/// Nonnegative results are absolute seek positions. Negative results identify native
/// commands. All inputs are JVM scalars and the two opaque handles stay borrowed.
/// The sole definition matches the instance method with this JVM name.
#[expect(unsafe_code, reason = "JVM entry point")]
#[unsafe(no_mangle)]
extern "system" fn Java_os_yaai_tv_HomeActivity_transport(
    _env: *mut JNIEnv,
    _activity: jobject,
    key: i32,
    position: i64,
    duration: i64,
    failed: jni_sys::jboolean,
    overlay: jni_sys::jboolean,
) -> jlong {
    use yaai_player::transport::{Action, Input};
    let key = match key {
        4 => Input::Back,
        19 | 82 => Input::Options,
        21 => Input::Rewind,
        22 => Input::Forward,
        23 | 66 => Input::Activate,
        85 => Input::PlayPause,
        _ => Input::Reveal,
    };
    match yaai_player::transport::press(key, position, duration, failed, overlay) {
        Action::Exit => -1,
        Action::Hide => -8,
        Action::Retry => -2,
        Action::Toggle => -3,
        Action::Volume(true) => -4,
        Action::Volume(false) => -5,
        Action::Reveal => -6,
        Action::Options => -7,
        Action::Seek(ms) => ms,
    }
}

/// The chooser reads one bounded rate at a time, with zero terminating the list.
#[expect(unsafe_code, reason = "JVM entry point")]
#[unsafe(no_mangle)]
extern "system" fn Java_os_yaai_tv_HomeActivity_rate(
    _env: *mut JNIEnv,
    _activity: jobject,
    live: jni_sys::jboolean,
    index: i32,
) -> i32 {
    usize::try_from(index)
        .ok()
        .and_then(|i| yaai_player::transport::rates(live).get(i))
        .copied()
        .map_or(0, i32::from)
}
