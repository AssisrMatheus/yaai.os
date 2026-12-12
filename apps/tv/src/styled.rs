//! Portable style runs for the Media3 extraction thread.
//! spec: docs/specs/android-video.spec.md#styled-dialogue

use jni::{
    EnvUnowned,
    errors::ThrowRuntimeExAndDefault,
    objects::{JObject, JString},
};
use serde_json::json;
use yaai_player::ass;

/// Convert a bounded sample into presentation values. No strings survive the local frame.
/// The JVM supplies two live, non-null strings matching the private native method.
#[expect(unsafe_code, reason = "Stable symbol for the Android subtitle parser")]
#[unsafe(no_mangle)]
extern "system" fn Java_os_yaai_tv_StyledDialogue_styles<'local>(
    mut unowned: EnvUnowned<'local>,
    _host: JObject<'local>,
    header: JString<'local>,
    sample: JString<'local>,
) -> JString<'local> {
    unowned
        .with_env(|env| {
            let sample = sample.to_string();
            let lines = ass::mapped(&header.to_string(), &sample);
            let mut output = Vec::new();
            let mut remaining = 512_usize;
            for event in lines {
                let field = event.field;
                let interval = event.interval;
                if remaining == 0 {
                    return JString::from_str(env, "[]");
                }
                remaining = remaining.saturating_sub(1);
                let Some(line) = event.line else {
                    output.push(json!({"field": field, "interval":interval, "text": ""}));
                    continue;
                };
                let Some(left) = remaining.checked_sub(line.runs.len()) else {
                    return JString::from_str(env, "[]");
                };
                remaining = left;
                let runs = line
                    .runs
                    .iter()
                    .map(|run| {
                        json!({
                            "start":run.start,"end":run.end,"font":run.font,"color":run.color,
                            "bold":run.bold,"italic":run.italic,"underline":run.underline,
                            "strike":run.strike,"size":run.size,"timing":run.karaoke_ms
                        })
                    })
                    .collect::<Vec<_>>();
                output.push(
                    json!({"field":field,"interval":interval,"text":line.text,"runs":runs,"base":line.base_size}),
                );
            }
            JString::from_str(env, json!(output).to_string())
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

/// Read complete subtitle records without materializing an animation-heavy file on the Java heap.
/// The private JVM method supplies the live reader on the caption worker for this call only.
/// spec: docs/specs/android-video.spec.md#transport
#[expect(
    unsafe_code,
    reason = "Stable JVM symbol for the single AssReader instance method"
)]
#[unsafe(no_mangle)]
extern "system" fn Java_os_yaai_tv_AssReader_dialogue<'local>(
    mut unowned: EnvUnowned<'local>,
    host: JObject<'local>,
) -> jni::objects::JByteArray<'local> {
    use jni::{JValue, jni_sig, jni_str};
    const BLOCK: usize = 32 * 1024;
    unowned
        .with_env(|env| {
            let mut parser = ass::sidecar::Sidecar::default();
            let block = env.new_byte_array(BLOCK)?;
            let mut signed = vec![0_i8; BLOCK];
            let mut bytes = Vec::with_capacity(BLOCK);
            loop {
                let count = env
                    .call_method(
                        &host,
                        jni_str!("read"),
                        jni_sig!("([B)I"),
                        &[JValue::Object(&block)],
                    )?
                    .i()?;
                if count == -1 {
                    return env.byte_array_from_slice(&parser.finish().unwrap_or_default());
                }
                let Some(slice) = usize::try_from(count)
                    .ok()
                    .filter(|n| *n > 0)
                    .and_then(|n| signed.get_mut(..n))
                else {
                    return env.byte_array_from_slice(&[]);
                };
                block.get_region(env, 0, slice)?;
                bytes.clear();
                bytes.extend(slice.iter().map(|b| b.cast_unsigned()));
                if !parser.push(&bytes) {
                    return env.byte_array_from_slice(&[]);
                }
            }
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}
