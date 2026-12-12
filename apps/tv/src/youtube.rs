//! One account per worker lifetime. Its credential never crosses the UI callback.
//! screen: docs/screens/youtube-home.screen.md
use jni::{
    EnvUnowned, JValue,
    errors::ThrowRuntimeExAndDefault,
    jni_sig, jni_str,
    objects::{JObject, JString},
};
use serde_json::{Value, json};
use yaai_youtube_source::{AccessToken, Collection, Rating, SourceError, Video, YouTubeClient};

/// Signed-in source and the exact video order shown on this surface.
struct Account {
    /// Worker-owned device client.
    client: YouTubeClient,
    /// Never returned to the presentation layer.
    token: AccessToken,
    /// Resolve activation against this batch only.
    videos: Vec<Video>,
}

impl Account {
    /// Consume the private local handoff once.
    fn restore(data: &str) -> Result<Self, SourceError> {
        let [id, secret, grant]: [String; 3] =
            serde_json::from_str(data).map_err(|_| SourceError::MissingConfiguration)?;
        let client = YouTubeClient::new(id, secret)?;
        let token = client.restore(&grant)?;
        Ok(Self {
            client,
            token,
            videos: Vec::new(),
        })
    }

    /// Load the current account or query and verify an explicit vote.
    fn request(&mut self, action: i32, index: i32) -> Result<Value, SourceError> {
        if action == 0 {
            let page = self
                .client
                .collection(&self.token, Collection::Home, None)?;
            self.videos = page.videos;
            return Ok(json!({"videos": self.videos.iter().map(|v| json!({
                "title": v.title, "image": v.thumbnail_url, "id": v.id.as_str()
            })).collect::<Vec<_>>() }));
        }
        let video = usize::try_from(index)
            .ok()
            .and_then(|i| self.videos.get(i))
            .ok_or(SourceError::InvalidVideoId)?;
        let before = self.client.rating(&self.token, &video.id)?;
        let desired = match action {
            1 => before,
            2 => Rating::Like,
            3 => Rating::Unrated,
            4 => Rating::Dislike,
            _ => return Err(SourceError::InvalidResponse),
        };
        if desired != before {
            self.client
                .set_rating(&self.token, &video.id, before, desired)?;
            if self.client.rating(&self.token, &video.id)? != desired {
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
    data: JString<'local>,
) {
    unowned.with_env(|env| -> jni::errors::Result<()> {
        let mut account = Account::restore(&data.to_string());
        loop {
            let action = env.call_method(&host, jni_str!("nextAction"), jni_sig!("()I"), &[])?.i()?;
            if action < 0 {
                return Ok(());
            }
            let index = env.call_method(&host, jni_str!("itemIndex"), jni_sig!("()I"), &[])?.i()?;
            let reply = account.as_mut().map_err(|error| *error)
                .and_then(|session| session.request(action,index))
                .unwrap_or_else(|error| json!({"error":true,"signIn":matches!(error, SourceError::Unauthorized | SourceError::Revoked | SourceError::MissingConfiguration)}));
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
    input: JString<'local>,
    requested: JString<'local>,
) -> JString<'local> {
    unowned
        .with_env(|env| {
            let raw = input.to_string();
            let id = requested.to_string();
            let plan = yaai_youtube_source::streams::resolve(&raw)
                .ok()
                .filter(|_| {
                    serde_json::from_str::<Value>(&raw).is_ok_and(|item| {
                        item.get("id").and_then(Value::as_str) == Some(id.as_str())
                    })
                });
            let result = plan.map_or_else(String::new, |p| {
                json!({"video":p.video,"audio":p.audio}).to_string()
            });
            JString::from_str(env, result)
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}
