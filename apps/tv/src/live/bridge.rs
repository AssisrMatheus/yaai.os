//! One worker per activity. spec: docs/specs/live-tv.spec.md#guide
use super::{Path, Session};
use jni::{
    EnvUnowned,
    errors::ThrowRuntimeExAndDefault,
    objects::{JObject, JString},
};
use std::cell::RefCell;

thread_local! {
    static TV:RefCell<Session>=RefCell::new(Session::default());
}

// SAFETY: Unique JVM symbol with the signature declared in LiveTv.
#[expect(unsafe_code, reason = "JNI entry point for the serial TV worker")]
#[unsafe(no_mangle)]
extern "system" fn Java_os_yaai_tv_LiveTv_dispatch<'local>(
    mut unowned: EnvUnowned<'local>,
    _host: JObject<'local>,
    path: JString<'local>,
    event: JString<'local>,
    now: i64,
) -> JString<'local> {
    unowned
        .with_env(|env| {
            let reply = TV.with_borrow_mut(|tv| {
                tv.select(Path::new(&path.to_string()));
                tv.handle(&event.to_string(), now)
            });
            JString::from_str(env, reply.to_string())
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}
