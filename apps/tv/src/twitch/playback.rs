//! Resolve one selected Twitch channel without leaking the viewer grant to delivery hosts.
//! spec: docs/specs/twitch.spec.md#playback

use super::{Client, Error, RequestBuilder, Value, field, json, login, opaque};

/// Public web bootstrap identifier published on Twitch channel pages. No account credentials.
const WEB_CLIENT: &str = "kimne78kx3ncx6brgo4mv6wki5h1ko";
/// The persisted operation used by `SmartTV` Client for live playback.
const QUERY: &str = "ed230aa1e33e07eebb8928504583da78a5173989fadfb1ac94be06a04f3cdbe9";

/// Return an ephemeral HLS plan. Only the provider validates the playback signature.
pub(super) fn resolve(
    client: &Client,
    channel: &str,
    platform: &str,
    player: &str,
    mut fetch: impl FnMut(RequestBuilder) -> Result<Value, Error>,
) -> Result<Value, Error> {
    if !login(channel) {
        return Err(Error::Invalid);
    }
    let body = json!({
        "operationName":"PlaybackAccessToken",
        "extensions":{"persistedQuery":{"version":1,"sha256Hash":QUERY}},
        "variables":{"isLive":true,"login":channel,"isVod":false,"vodID":"",
            "platform":platform,"playerType":player}
    });
    let reply = fetch(
        client
            .post("https://gql.twitch.tv/gql")
            .header("Client-ID", WEB_CLIENT)
            .header("Content-Type", "application/json")
            .body(body.to_string()),
    )?;
    let grant = reply
        .pointer("/data/streamPlaybackAccessToken")
        .ok_or(Error::Unavailable)?;
    let signature = field(grant, "signature")
        .filter(|v| opaque(v))
        .ok_or(Error::Unavailable)?;
    let value = field(grant, "value").ok_or(Error::Unavailable)?;
    let claims: Value = serde_json::from_str(value).map_err(|_| Error::Unavailable)?;
    if field(&claims, "channel") != Some(channel)
        || claims
            .pointer("/authorization/forbidden")
            .and_then(Value::as_bool)
            != Some(false)
    {
        return Err(Error::Unavailable);
    }
    let mut url = reqwest::Url::parse(&format!(
        "https://usher.ttvnw.net/api/channel/hls/{channel}.m3u8"
    ))
    .map_err(|_| Error::Invalid)?;
    let _ = url.query_pairs_mut().extend_pairs([
        ("sig", signature),
        ("token", value),
        ("allow_source", "true"),
        ("playlist_include_framerate", "true"),
        ("supported_codecs", "avc1"),
        ("player_backend", "mediaplayer"),
    ]);
    Ok(json!({"video":url.as_str(),"live":true}))
}

/// Only the selected channel's signed grant reaches the master URL.
#[test]
fn selected_channel_only() {
    use super::execute;
    let plan = |channel: &str, forbidden: bool| {
        execute("playback", channel, "", "", |req| {
            assert_eq!(req.url().as_str(), "https://gql.twitch.tv/gql");
            assert!(!req.headers().contains_key("Authorization"));
            assert_eq!(
                req.headers().get("Client-ID").and_then(|v| v.to_str().ok()),
                Some(WEB_CLIENT)
            );
            let claims = json!({"channel":"sample","authorization":{"forbidden":forbidden}});
            Ok(
                json!({"data":{"streamPlaybackAccessToken":{"signature":"abc&def","value":claims.to_string()}}}),
            )
        })
    };
    assert_eq!(plan("../sample", false), Err(Error::Invalid));
    assert_eq!(plan("other", false), Err(Error::Unavailable));
    assert_eq!(plan("sample", true), Err(Error::Unavailable));
    let result = plan("sample", false).unwrap_or_default();
    let url = field(&result, "video").unwrap_or_default();
    assert!(
        url.starts_with("https://usher.ttvnw.net/api/channel/hls/sample.m3u8?sig=abc%26def&token=")
    );
    assert!(!url.contains("viewer"));
}

/// Both alternatives stay anonymous and differ only in the requested player profile.
#[test]
fn alternate_profiles_never_send_viewer_credentials() {
    for (operation, platform, player) in [("popout", "web", "popout"), ("iossite", "ios", "site")] {
        let mut called = false;
        let result = super::execute(operation, "sample", "configured", "viewer", |request| {
            called = true;
            assert!(!request.headers().contains_key("Authorization"));
            let body = request
                .body()
                .and_then(reqwest::blocking::Body::as_bytes)
                .unwrap_or_default();
            let payload = serde_json::from_slice::<Value>(body).unwrap_or_default();
            assert_eq!(payload["variables"]["platform"], platform);
            assert_eq!(payload["variables"]["playerType"], player);
            assert_eq!(payload["variables"]["login"], "sample");
            Err(Error::Unavailable)
        });
        assert!(called);
        assert_eq!(result, Err(Error::Unavailable));
    }
}
