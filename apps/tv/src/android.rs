//! JNI ingress for the single foreground Home surface.
//! screen: docs/screens/tv-home.screen.md

use super::{Command, Direction, Home, Input, Position};
use jni_sys::{JNIEnv, jlong, jobject};

/// Translate a key or a surface event. Negative event numbers are reserved for host callbacks.
fn dispatch(home: &mut Home, key: i32, index: i32, restored: i32) -> Option<Command> {
    let input = match key {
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
    key: i32,
    index: i32,
    restored: i32,
) -> jlong {
    {
        let mut home = Home {
            active: usize::from(active == 1),
            ..Home::default()
        };
        home.installed(usize::try_from(count).unwrap_or_default(), None);
        home.focus = usize::try_from(current)
            .ok()
            .filter(|i| *i < home.count.saturating_add(super::TABS))
            .unwrap_or_default();
        let effect = match dispatch(&mut home, key, index, restored) {
            None => 0,
            Some(Command::Discover) => 1,
            Some(Command::YouTube) => 5,
            Some(Command::Settings) => 2,
            Some(Command::Original) => 3,
            Some(Command::Launch(_)) => 4,
        };
        (i64::from(effect) << 32) | i64::try_from(home.focus().0).unwrap_or_default()
    }
}
