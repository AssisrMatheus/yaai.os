//! Bounded Matroska sample handoff on the serial frame worker.
//! spec: docs/specs/android-video.spec.md#seek-previews

use jni::{
    EnvUnowned,
    errors::ThrowRuntimeExAndDefault,
    objects::{JByteArray, JObject},
};

/// The private native method provides two local byte arrays valid for this JNI call.
/// No JVM handle or playback metadata is retained after this frame.
#[expect(unsafe_code, reason = "Stable JVM entry point for IndexedPreview")]
#[unsafe(no_mangle)]
extern "system" fn Java_os_yaai_tv_IndexedPreview_clip<'local>(
    mut unowned: EnvUnowned<'local>,
    _host: JObject<'local>,
    track: JByteArray<'local>,
    number: i32,
    cluster: JByteArray<'local>,
) -> JByteArray<'local> {
    unowned
        .with_env(|env| {
            let Ok(number) = u32::try_from(number) else {
                return env.byte_array_from_slice(&[]);
            };
            if track.len(env)? > 256 * 1024 || cluster.len(env)? > 8 * 1024 * 1024 {
                return env.byte_array_from_slice(&[]);
            }
            let track = env.convert_byte_array(track)?;
            let cluster = env.convert_byte_array(cluster)?;
            let sample = yaai_player::preview::clip(&track, number, &cluster);
            env.byte_array_from_slice(sample.as_deref().unwrap_or_default())
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}
