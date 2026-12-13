//! Independent source reads for the Live destination.
//! screen: docs/screens/livestreams.screen.md

use jni::{
    EnvUnowned,
    errors::ThrowRuntimeExAndDefault,
    objects::{JObject, JString},
};

/// JVM strings are local references borrowed for this call. The VM owns the reply.
/// Matches the private `TwitchAccount.fetch` method on the source worker.
#[expect(unsafe_code, reason = "JNI entry point for TwitchAccount")]
#[unsafe(no_mangle)]
extern "system" fn Java_os_yaai_tv_TwitchAccount_fetch<'local>(
    mut unowned: EnvUnowned<'local>,
    _host: JObject<'local>,
    operation: JString<'local>,
    argument: JString<'local>,
    client: JString<'local>,
    token: JString<'local>,
) -> JString<'local> {
    unowned
        .with_env(|env| {
            let result = super::twitch::request(
                &operation.to_string(),
                &argument.to_string(),
                &client.to_string(),
                &token.to_string(),
            );
            JString::from_str(env, result.to_string())
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}

// spec: docs/specs/twitch.spec.md#device-authorization
use yaai_profile_store::{
    ProfileStore,
    grants::{ClientId, Grant, Provider, Secret},
};
use yaai_services::queue::ProfileId;

/// Load, replace or clear exactly one viewer/client pair on the account worker.
fn grant(path: &str, owner: i64, client: String, action: &str, token: String) -> Option<String> {
    let mut store = ProfileStore::open(std::path::Path::new(path)).ok()?;
    let owner = ProfileId(u64::try_from(owner).ok()?);
    let client_id = ClientId(client);
    let provider = Provider::Twitch(&client_id);
    match action {
        "load" => match store.load_grant(owner, provider).ok()? {
            Some(Grant::Twitch { refresh_token, .. }) => return Some(refresh_token.0),
            None => (),
            Some(_) => return None,
        },
        "save" => store
            .save_grant(
                owner,
                &Grant::Twitch {
                    client_id,
                    refresh_token: Secret(token),
                },
            )
            .ok()?,
        "forget" => store.remove_grant(owner, provider).ok()?,
        _ => return None,
    }
    Some(String::new())
}

/// Worker-local JVM references last only for this call. Null denotes storage failure.
/// Matches the private `TwitchAccount.credential` method.
#[expect(unsafe_code, reason = "JNI entry point for the account worker")]
#[unsafe(no_mangle)]
extern "system" fn Java_os_yaai_tv_TwitchAccount_credential<'local>(
    mut unowned: EnvUnowned<'local>,
    _host: JObject<'local>,
    directory: JString<'local>,
    viewer: i64,
    client: JString<'local>,
    operation: JString<'local>,
    token: JString<'local>,
) -> JString<'local> {
    unowned
        .with_env(|env| {
            let value = grant(
                &directory.to_string(),
                viewer,
                client.to_string(),
                &operation.to_string(),
                token.to_string(),
            );
            match value {
                Some(text) => JString::from_str(env, text),
                None => Ok(JString::default()),
            }
        })
        .resolve::<ThrowRuntimeExAndDefault>()
}
