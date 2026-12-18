//! Offline Twitch identity, directory and grant contracts.
//! spec: docs/specs/twitch.spec.md#directory

use super::{Error, MAX_BYTES, StatusCode, Value, decode, execute, json, request};

/// API validation response identifying the account behind the access token.
fn viewer() -> Value {
    json!({"client_id":"app","user_id":"17","login":"viewer","scopes":["user:read:follows"],"expires_in":3600})
}

/// Live metadata from the Helix stream collection.
fn broadcast(id: &str) -> Value {
    json!({"id":id,"user_login":"sample","user_id":"123","user_name":"Sample","type":"live",
        "thumbnail_url":"https://static-cdn.jtvnw.net/previews-ttv/live_user_sample-{width}x{height}.jpg",
        "game_name":"Example","title":"Title","viewer_count":12,"language":"en","started_at":"2026-01-01T00:00:00Z"})
}

/// Follow cursors using the authenticated viewer and merge shifting pages.
#[test]
fn followed_streams_preserve_order_and_skip_duplicates() {
    let mut paths = Vec::new();
    let result = execute("following", "", "app", "access", |req| {
        assert_eq!(
            req.headers()
                .get("Authorization")
                .and_then(|h| h.to_str().ok()),
            Some("Bearer access")
        );
        let url = req.url().as_str();
        paths.push(url.to_owned());
        match url {
            "https://id.twitch.tv/oauth2/validate" => Ok(viewer()),
            "https://api.twitch.tv/helix/streams/followed?first=100&user_id=17" => {
                Ok(json!({"data":[broadcast("2"),broadcast("1")],"pagination":{"cursor":"next+"}}))
            }
            "https://api.twitch.tv/helix/streams/followed?first=100&user_id=17&after=next%2B" => {
                Ok(json!({"data":[broadcast("1"),broadcast("3")],"pagination":{}}))
            }
            _ => Err(Error::Invalid),
        }
    })
    .unwrap_or_default();
    assert_eq!(paths.len(), 3);
    assert_eq!(result.pointer("/rows/0/id"), Some(&json!("2")));
    assert_eq!(result.pointer("/rows/1/id"), Some(&json!("1")));
    assert_eq!(result.pointer("/rows/2/id"), Some(&json!("3")));
    assert_eq!(result.pointer("/rows/0/broadcasterId"), Some(&json!("123")));
    assert_eq!(
        result.pointer("/rows/0/image"),
        Some(&json!(
            "https://static-cdn.jtvnw.net/previews-ttv/live_user_sample-640x360.jpg"
        ))
    );
}

/// Mismatched grants and bad cursors never look like completed collections.
#[test]
fn unauthorized_and_stalled_reads_fail_closed() {
    assert_eq!(
        execute("validate", "", "other", "access", |_| Ok(viewer())),
        Err(Error::Unauthorized)
    );
    assert_eq!(
        execute("following", "", "app", "access", |req| {
            if req.url().path() == "/oauth2/validate" {
                Ok(viewer())
            } else {
                Ok(json!({"data":[],"pagination":{"cursor":"stalled"}}))
            }
        }),
        Err(Error::Unavailable)
    );
    assert_eq!(
        execute("popular", "", "app", "access", |_| Ok(json!({}))),
        Err(Error::Unavailable)
    );
    assert_eq!(
        execute("popular", "", "app", "access", |_| Ok(json!({"data":[]}))),
        Ok(json!({"rows":[]}))
    );
}

/// Invalid filters may never expand into an unfiltered lookup.
#[test]
fn recent_and_game_filters_are_explicit() {
    for (action, arg) in [
        ("recent", ""),
        ("recent", "a,"),
        ("recent", "../"),
        ("category", "1&bad"),
        ("unknown", ""),
    ] {
        assert_eq!(
            request(action, arg, "app", "access"),
            json!({"error":"invalid"})
        );
    }
    for (action, arg, query) in [
        (
            "recent",
            "one,two",
            "first=100&type=live&user_login=one&user_login=two",
        ),
        ("category", "32", "first=100&type=live&game_id=32"),
    ] {
        let result = execute(action, arg, "app", "access", |req| {
            assert_eq!(req.url().query(), Some(query));
            Ok(json!({"data":[{"type":"rerun"},{"type":"live"},broadcast("5")]}))
        })
        .unwrap_or_default();
        assert_eq!(
            result.pointer("/rows/0/started"),
            Some(&json!("2026-01-01T00:00:00Z"))
        );
        assert_eq!(result.pointer("/rows/0/viewers"), Some(&json!(12)));
    }
}

/// Untrusted artwork is optional even when the category has no IGDB entry.
#[test]
fn directory_preserves_igdb_and_restricts_images() {
    let result = execute("categories", "", "app", "access", |req| {
        assert_eq!(req.url().path(), "/helix/games/top");
        Ok(json!({"data":[
            {"id":"42","name":"Game","igdb_id":"9","box_art_url":"https://static-cdn.jtvnw.net/ttv-boxart/42-{width}x{height}.jpg"},
            {"id":"21","name":"Chat","igdb_id":"","box_art_url":"https://static-cdn.jtvnw.net.invalid/x"}
        ]}))
    });
    assert_eq!(
        result,
        Ok(json!({"rows":[
            {"id":"42","title":"Game","igdb":"9","image":"https://static-cdn.jtvnw.net/ttv-boxart/42-285x380.jpg"},
            {"id":"21","title":"Chat"}
        ]}))
    );
}

/// Device flow never exposes credentials in the request address.
#[test]
fn device_authorization_and_refresh_use_encoded_forms() {
    let grant = json!({"user_code":"ABC","device_code":"device","expires_in":300,"interval":5,
        "verification_uri":"https://www.twitch.tv/activate?device-code=ABC"});
    let pair = json!({"access_token":"new","refresh_token":"next","expires_in":3600});
    for (action, argument, fragment, expected) in [
        ("device", "", "scopes=user%3Aread%3Afollows", &grant),
        ("poll", "device", "device_code=device", &pair),
        ("refresh", "", "refresh_token=old%2B", &pair),
    ] {
        let response = execute(action, argument, "app", "old+", |req| {
            assert_eq!(req.url().host_str(), Some("id.twitch.tv"));
            assert!(req.url().query().is_none());
            let body = req
                .body()
                .and_then(reqwest::blocking::Body::as_bytes)
                .unwrap_or_default();
            let form = String::from_utf8_lossy(body);
            assert!(form.contains(fragment) && form.contains("client_id=app"));
            Ok(expected.clone())
        });
        assert_eq!(response.as_ref(), Ok(expected));
    }
    assert_eq!(
        execute("device", "", "app", "", |_| Ok(
            json!({"verification_uri":"https://evil.example/activate"})
        )),
        Err(Error::Unavailable)
    );
}

/// Distinct worker actions have stable, payload-free error codes.
#[test]
fn transport_rejects_invalid_responses_and_reports_polling_states() {
    for (body, error) in [
        (
            r#"{"message":"authorization_pending"}"#,
            Error::AuthorizationPending,
        ),
        (r#"{"error":"slow_down"}"#, Error::SlowDown),
        (
            r#"{"status":400,"message":"missing client secret"}"#,
            Error::ClientSecretRequired,
        ),
        (
            r#"{"message":"Invalid refresh token"}"#,
            Error::Unauthorized,
        ),
        (
            r#"{"message":"unknown private detail"}"#,
            Error::Unavailable,
        ),
    ] {
        assert_eq!(decode(StatusCode::BAD_REQUEST, body.as_bytes()), Err(error));
    }
    assert_eq!(
        decode(StatusCode::UNAUTHORIZED, b""),
        Err(Error::Unauthorized)
    );
    assert_eq!(decode(StatusCode::OK, b"{"), Err(Error::Unavailable));
    let mut payload = vec![b' '; usize::try_from(MAX_BYTES).unwrap_or_default()];
    payload.push(b'0');
    assert_eq!(decode(StatusCode::OK, &payload), Err(Error::Unavailable));
}

/// A broadcaster can override one version without shadowing other global badges.
#[test]
fn channel_badge_precedence() {
    let image = "https://static-cdn.jtvnw.net/badges/v1/11111111-2222-3333-4444-555555555555/2";
    let result = execute("badges", "42", "app", "access", |request| {
        let global = request.url().path().ends_with("/global");
        assert_eq!(
            request.url().query(),
            if global {
                None
            } else {
                Some("broadcaster_id=42")
            }
        );
        let title = if global { "Global" } else { "Local" };
        Ok(json!({"data":[{"set_id":"subscriber","versions":[
            {"id":"1","title":title,"image_url_2x":image},
            {"id":"2","image_url_2x":"https://other.invalid/logo"}
        ]}]}))
    });
    assert_eq!(
        result,
        Ok(json!({"rows":[{"set":"subscriber","version":"1","title":"Local","image":image}]}))
    );
}

/// spec: docs/specs/twitch.spec.md#directory
#[test]
fn search_preserves_rank_and_never_falls_back_to_popular_streams() {
    let result = execute("search", "a & b", "app", "access", |req| {
        match req.url().as_str() {
            "https://api.twitch.tv/helix/search/channels?first=100&query=a+%26+b&live_only=true" =>
                Ok(json!({"data":[{"is_live":true,"broadcaster_login":"other"},
                    {"is_live":false,"broadcaster_login":"offline"},
                    {"is_live":true,"broadcaster_login":"sample"},
                    {"is_live":true,"broadcaster_login":"other"}]})),
            "https://api.twitch.tv/helix/streams?first=100&type=live&user_login=other&user_login=sample" => {
                let mut other = broadcast("2");
                other["user_login"] = json!("other");
                Ok(json!({"data":[broadcast("1"),other]}))
            }
            _ => Err(Error::Invalid),
        }
    }).unwrap_or_default();
    assert_eq!(result["rows"][0]["id"], "2");
    assert_eq!(result["rows"][1]["id"], "1");
    assert_eq!(
        execute("search", "none", "app", "access", |req| {
            assert_eq!(req.url().path(), "/helix/search/channels");
            Ok(json!({"data":[]}))
        }),
        Ok(json!({"rows":[]}))
    );
}
