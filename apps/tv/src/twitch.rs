//! Worker-only Twitch device grants and bounded Helix directory reads.
//! The caller owns polling, credential rotation and cancellation between actions.
//! spec: docs/specs/twitch.spec.md#transport

use std::{collections::HashSet, io::Read, sync::LazyLock, time::Duration};

use reqwest::{
    StatusCode,
    blocking::{Client, Request, RequestBuilder},
    redirect::Policy,
};
use serde::{Deserialize, Serialize, de::value::StrDeserializer};
use serde_json::{Value, json};

mod playback;
#[cfg(test)]
mod tests;

/// Upper limit for a page of Helix metadata.
const MAX_BYTES: u64 = 1 << 20;
/// Per-call deadline, including the response body.
const TIMEOUT: Duration = Duration::from_secs(8);
/// The maximum Helix page size also limits batched channel queries.
const PAGE: usize = 100;
/// Twitch only includes the first 2,000 follows.
const FOLLOW_PAGES: usize = 2_000 / PAGE;
/// Limit opaque fields before sending them in headers or forms.
const MAX_FIELD: usize = 2048;
/// Only read the signed-in user's followed broadcasts.
const SCOPE: &str = "user:read:follows";
/// Device and identity requests always use the authorization server.
const AUTH: &str = "https://id.twitch.tv/oauth2";
/// Directory requests always use the public API.
const HELIX: &str = "https://api.twitch.tv/helix";

/// Reuse the connection pool across independent worker jobs, without account state.
static CLIENT: LazyLock<Result<Client, Error>> = LazyLock::new(|| {
    Client::builder()
        .use_native_tls()
        .https_only(true)
        .redirect(Policy::none())
        .timeout(TIMEOUT)
        .build()
        .map_err(|_| Error::Unavailable)
});

/// Stable recovery codes across the Android worker boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Error {
    /// Wait for the grant's next polling interval.
    AuthorizationPending,
    /// Increase the next polling interval.
    SlowDown,
    /// Credentials expired or no longer identify this viewer.
    Unauthorized,
    /// Invalid operation, identifier or configuration.
    Invalid,
    /// Registered as a confidential client instead of a public TV device.
    ClientSecretRequired,
    /// Failed read or malformed server response.
    Unavailable,
}

/// Command names accepted from the worker.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Operation {
    /// Begin pairing.
    Device,
    /// Check pairing once.
    Poll,
    /// Rotate a single-use refresh token.
    Refresh,
    /// Verify the access token.
    Validate,
    /// Resolve a selected live channel for native playback.
    Playback,
    /// Resolve an anonymous alternate during a marked break.
    Popout,
    /// Anonymous iOS site playback when the web popout cannot play cleanly.
    IosSite,
    /// Fetch global and channel chat insignia.
    Badges,
    /// Read current broadcasts of followed channels.
    Following,
    /// Find live channels and resolve their current streams.
    Search,
    /// Check selected channels for current broadcasts.
    Recent,
    /// Read the leading broadcasts.
    Popular,
    /// Read the game directory.
    Categories,
    /// Read broadcasts under one game.
    Category,
}

/// Run one command. Only successful device and grant commands carry private fields.
/// spec: docs/specs/twitch.spec.md#transport
pub(crate) fn request(operation: &str, argument: &str, client_id: &str, token: &str) -> Value {
    execute(operation, argument, client_id, token, send)
        .unwrap_or_else(|error| json!({"error":error}))
}

/// Dispatch only validated operations. The injected transport keeps tests offline.
fn execute(
    operation: &str,
    argument: &str,
    client_id: &str,
    token: &str,
    mut transfer: impl FnMut(Request) -> Result<Value, Error>,
) -> Result<Value, Error> {
    let command = StrDeserializer::<serde::de::value::Error>::new(operation);
    let action = Operation::deserialize(command).map_err(|_| Error::Invalid)?;
    let client = CLIENT.as_ref().map_err(|error| *error)?;
    let mut fetch =
        |builder: RequestBuilder| transfer(builder.build().map_err(|_| Error::Invalid)?);
    if !matches!(
        action,
        Operation::Playback | Operation::Popout | Operation::IosSite
    ) && (!opaque(client_id)
        || !client_id.bytes().all(|c| c.is_ascii_alphanumeric())
        || (!matches!(action, Operation::Device | Operation::Poll) && !opaque(token)))
    {
        return Err(Error::Invalid);
    }
    let validate = || client.get(format!("{AUTH}/validate")).bearer_auth(token);
    let get = |path: &str| {
        client
            .get(format!("{HELIX}/{path}"))
            .header("Client-Id", client_id)
            .bearer_auth(token)
            .query(&[("first", PAGE)])
    };
    match action {
        Operation::Device => device(&fetch(
            client
                .post(format!("{AUTH}/device"))
                .form(&[("client_id", client_id), ("scopes", SCOPE)]),
        )?),
        Operation::Poll | Operation::Refresh => {
            let mut fields = if action == Operation::Poll {
                if !opaque(argument) {
                    return Err(Error::Invalid);
                }
                vec![
                    ("scopes", SCOPE),
                    ("device_code", argument),
                    ("grant_type", "urn:ietf:params:oauth:grant-type:device_code"),
                ]
            } else {
                vec![("refresh_token", token), ("grant_type", "refresh_token")]
            };
            fields.push(("client_id", client_id));
            let grant = client.post(format!("{AUTH}/token")).form(&fields);
            credentials(&fetch(grant)?)
        }
        Operation::Playback => playback::resolve(client, argument, "web", "site", fetch),
        Operation::Popout => playback::resolve(client, argument, "web", "popout", fetch),
        Operation::IosSite => playback::resolve(client, argument, "ios", "site", fetch),
        Operation::Badges => {
            if !numeric(argument) {
                return Err(Error::Invalid);
            }
            let badges = |path: &str| {
                client
                    .get(format!("{HELIX}/chat/badges{path}"))
                    .header("Client-Id", client_id)
                    .bearer_auth(token)
            };
            let global = fetch(badges("/global"));
            let channel = fetch(badges("").query(&[("broadcaster_id", argument)]));
            badge_rows(global, channel)
        }
        Operation::Validate => identity(&fetch(validate())?, client_id),
        Operation::Following => {
            let viewer = identity(&fetch(validate())?, client_id)?;
            let user = field(&viewer, "user_id").ok_or(Error::Unauthorized)?;
            following(|cursor| {
                let page = get("streams/followed").query(&[("user_id", user)]);
                fetch(if let Some(after) = cursor {
                    page.query(&[("after", after)])
                } else {
                    page
                })
            })
        }
        Operation::Categories => rows(&fetch(get("games/top"))?, game),
        Operation::Search => search(argument, get, fetch),
        Operation::Recent | Operation::Popular | Operation::Category => {
            let mut page = get("streams").query(&[("type", "live")]);
            if action == Operation::Recent {
                if argument.split(',').count() > PAGE || !argument.split(',').all(login) {
                    return Err(Error::Invalid);
                }
                page = page.query(
                    &argument
                        .split(',')
                        .map(|name| ("user_login", name))
                        .collect::<Vec<_>>(),
                );
            } else if action == Operation::Category {
                if !numeric(argument) {
                    return Err(Error::Invalid);
                }
                page = page.query(&[("game_id", argument)]);
            }
            let result = fetch(page)?;
            rows(&result, stream)
        }
    }
}

/// Search returns channel profiles. Resolve streams separately to obtain current previews and IDs.
/// spec: docs/specs/twitch.spec.md#directory
fn search(
    argument: &str,
    get: impl Fn(&str) -> RequestBuilder,
    mut fetch: impl FnMut(RequestBuilder) -> Result<Value, Error>,
) -> Result<Value, Error> {
    let query = argument.trim();
    if query.is_empty() || query.len() > MAX_FIELD || query.chars().any(char::is_control) {
        return Err(Error::Invalid);
    }
    let channels = fetch(get("search/channels").query(&[("query", query), ("live_only", "true")]))?;
    let mut seen = HashSet::new();
    let names: Vec<_> = items(&channels)?
        .iter()
        .filter(|row| row.get("is_live").and_then(Value::as_bool) == Some(true))
        .filter_map(|row| field(row, "broadcaster_login"))
        .filter(|name| login(name) && seen.insert(*name))
        .map(|name| ("user_login", name))
        .collect();
    if names.is_empty() {
        return Ok(collection(Vec::new()));
    }
    let page = fetch(get("streams").query(&[("type", "live")]).query(&names))?;
    let mut streams: std::collections::HashMap<_, _> = items(&page)?
        .iter()
        .filter_map(|row| Some((field(row, "user_login")?, stream(row)?)))
        .collect();
    Ok(collection(
        names
            .into_iter()
            .filter_map(|(_, name)| streams.remove(name))
            .collect(),
    ))
}

/// Bound both declared and streamed payloads before decoding any JSON.
/// spec: docs/specs/twitch.spec.md#transport
fn send(request: Request) -> Result<Value, Error> {
    let response = CLIENT
        .as_ref()
        .map_err(|error| *error)?
        .execute(request)
        .map_err(|_| Error::Unavailable)?;
    let status = response.status();
    let mut bytes = Vec::new();
    // The decoder checks the buffer length before parsing.
    let _ = response
        .take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::Unavailable)?;
    decode(status, &bytes)
}

/// Interpret only provider-defined recovery codes. Unknown messages never leave this adapter.
fn decode(status: StatusCode, bytes: &[u8]) -> Result<Value, Error> {
    if status == StatusCode::UNAUTHORIZED {
        return Err(Error::Unauthorized);
    }
    if u64::try_from(bytes.len()).map_err(|_| Error::Unavailable)? > MAX_BYTES {
        return Err(Error::Unavailable);
    }
    let body: Value = serde_json::from_slice(bytes).map_err(|_| Error::Unavailable)?;
    if status.is_success() {
        return Ok(body);
    }
    if status == StatusCode::BAD_REQUEST {
        return Err(
            match field(&body, "message").or_else(|| field(&body, "error")) {
                Some("authorization_pending") => Error::AuthorizationPending,
                Some("slow_down") => Error::SlowDown,
                Some("missing client secret") => Error::ClientSecretRequired,
                Some(
                    "Invalid refresh token"
                    | "invalid_grant"
                    | "access_denied"
                    | "expired_token"
                    | "invalid device code",
                ) => Error::Unauthorized,
                _ => Error::Unavailable,
            },
        );
    }
    Err(Error::Unavailable)
}

/// Bound private fields and exclude whitespace and control characters.
fn opaque(value: &str) -> bool {
    !value.is_empty() && value.len() <= MAX_FIELD && value.bytes().all(|c| c.is_ascii_graphic())
}

/// A Twitch login is also used as the chat room and playback channel path.
fn login(value: &str) -> bool {
    const MAX_LOGIN: usize = 25;
    !value.is_empty()
        && value.len() <= MAX_LOGIN
        && value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

/// Reject empty, oversized and non-decimal provider identifiers.
fn numeric(value: &str) -> bool {
    const MAX_DIGITS: usize = 20;
    !value.is_empty() && value.len() <= MAX_DIGITS && value.bytes().all(|c| c.is_ascii_digit())
}

/// Ignore absent or malformed optional text.
fn field<'a>(item: &'a Value, key: &str) -> Option<&'a str> {
    item.get(key)?
        .as_str()
        .filter(|s| !s.trim().is_empty() && s.len() <= MAX_FIELD)
}

/// Read an opaque response field without retaining any unrelated response data.
fn secret<'a>(item: &'a Value, key: &str) -> Result<&'a str, Error> {
    field(item, key)
        .filter(|s| opaque(s))
        .ok_or(Error::Unavailable)
}

/// Grant timers cross the bridge in whole seconds.
fn seconds(item: &Value, key: &str) -> Result<u32, Error> {
    item.get(key)
        .and_then(Value::as_u64)
        .and_then(|v| u32::try_from(v).ok())
        .filter(|v| *v > 0)
        .ok_or(Error::Unavailable)
}

/// Allow only the Twitch activation page to reach the pairing prompt.
/// spec: docs/specs/twitch.spec.md#device-authorization
fn device(item: &Value) -> Result<Value, Error> {
    let uri = secret(item, "verification_uri")?;
    if !matches!(
        uri.split('?').next(),
        Some("https://www.twitch.tv/activate" | "https://twitch.tv/activate")
    ) {
        return Err(Error::Unavailable);
    }
    Ok(
        json!({"device_code":secret(item,"device_code")?, "user_code":secret(item,"user_code")?,
        "verification_uri":uri, "expires_in":seconds(item,"expires_in")?, "interval":seconds(item,"interval")?}),
    )
}

/// A successful rotation must return both replacement credentials.
/// spec: docs/specs/twitch.spec.md#device-authorization
fn credentials(item: &Value) -> Result<Value, Error> {
    Ok(
        json!({"access_token":secret(item,"access_token")?, "refresh_token":secret(item,"refresh_token")?,
        "expires_in":seconds(item,"expires_in")?}),
    )
}

/// Resolve only this client's authenticated viewer, rejecting application tokens.
/// spec: docs/specs/twitch.spec.md#device-authorization
fn identity(item: &Value, client_id: &str) -> Result<Value, Error> {
    if field(item, "client_id") != Some(client_id)
        || !item
            .get("scopes")
            .and_then(Value::as_array)
            .is_some_and(|scopes| scopes.iter().any(|s| s == SCOPE))
    {
        return Err(Error::Unauthorized);
    }
    let user = field(item, "user_id")
        .filter(|v| numeric(v))
        .ok_or(Error::Unauthorized)?;
    let name = field(item, "login")
        .filter(|v| login(v))
        .ok_or(Error::Unauthorized)?;
    Ok(json!({"user_id":user,"login":name,"expires_in":seconds(item,"expires_in")?}))
}

/// Keep provider order and deduplicate moving broadcasts when page boundaries shift.
/// spec: docs/specs/twitch.spec.md#directory
fn following(mut read: impl FnMut(Option<&str>) -> Result<Value, Error>) -> Result<Value, Error> {
    let mut ids = HashSet::new();
    let mut seen = HashSet::new();
    let mut cursor = None;
    let mut result = Vec::new();
    for _ in 0..FOLLOW_PAGES {
        let page = read(cursor.as_deref())?;
        result.extend(
            items(&page)?
                .iter()
                .filter_map(stream)
                .filter(|row| field(row, "id").is_some_and(|id| ids.insert(id.to_owned()))),
        );
        let Some(after) = page.pointer("/pagination/cursor") else {
            return Ok(collection(result));
        };
        let next = after
            .as_str()
            .filter(|s| opaque(s))
            .ok_or(Error::Unavailable)?;
        if !seen.insert(next.to_owned()) {
            return Err(Error::Unavailable);
        }
        cursor = Some(next.to_owned());
    }
    Err(Error::Unavailable)
}

/// An absent or oversized directory is a failed read.
fn items(page: &Value) -> Result<&[Value], Error> {
    page.get("data")
        .and_then(Value::as_array)
        .filter(|data| data.len() <= PAGE)
        .map(Vec::as_slice)
        .ok_or(Error::Unavailable)
}

/// Project a single directory page without exposing wire fields.
fn rows(page: &Value, map: fn(&Value) -> Option<Value>) -> Result<Value, Error> {
    Ok(collection(items(page)?.iter().filter_map(map).collect()))
}

/// Move the finished directory into its envelope without cloning each row.
fn collection(rows: Vec<Value>) -> Value {
    Value::Object(
        [("rows".to_owned(), Value::Array(rows))]
            .into_iter()
            .collect(),
    )
}

/// Only emit anonymous Twitch artwork URLs with known template dimensions.
fn image(template: Option<&str>, width: &str, height: &str) -> Option<String> {
    let url = template?
        .replace("{width}", width)
        .replace("{height}", height);
    let path = url.strip_prefix("https://static-cdn.jtvnw.net/")?;
    (path.starts_with("previews-ttv/") || path.starts_with("ttv-boxart/")).then_some(url)
}

/// Map live broadcasts to the shared Live shelf fields.
/// spec: docs/specs/twitch.spec.md#directory
fn stream(item: &Value) -> Option<Value> {
    if field(item, "type")? != "live" {
        return None;
    }
    let id = field(item, "id").filter(|v| numeric(v))?;
    let channel = field(item, "user_login").filter(|v| login(v))?;
    let broadcaster = field(item, "user_id").filter(|v| numeric(v))?;
    let author = field(item, "user_name").unwrap_or(channel);
    let started = field(item, "started_at")
        .and_then(|s| s.parse::<jiff::Timestamp>().ok())
        .map(|t| t.to_string());
    let mut row = json!({
        "source":"twitch", "id":id, "channel":channel,"broadcasterId":broadcaster,
        "author":author,"title":field(item,"title").unwrap_or(author),
        "image":image(field(item,"thumbnail_url"),"640","360"),
        "viewers":item.get("viewer_count").and_then(Value::as_u64),
        "game":field(item,"game_name"),"language":field(item,"language"),"started":started
    });
    row.as_object_mut()?.retain(|_, v| !v.is_null());
    Some(row)
}

/// Preserve the provider's IGDB link when a game has one.
/// spec: docs/specs/twitch.spec.md#directory
fn game(item: &Value) -> Option<Value> {
    let id = field(item, "id").filter(|v| numeric(v))?;
    let mut row = json!({"id":id, "title":field(item,"name")?,
        "image":image(field(item,"box_art_url"),"285","380"),
        "igdb":field(item,"igdb_id").filter(|v|numeric(v) && *v != "0")});
    row.as_object_mut()?.retain(|_, v| !v.is_null());
    Some(row)
}

/// Merge independent catalogues by badge identity, preferring channel art.
/// spec: docs/specs/twitch.spec.md#chat-badges
fn badge_rows(global: Result<Value, Error>, channel: Result<Value, Error>) -> Result<Value, Error> {
    let mut seen = HashSet::new();
    let mut rows = Vec::new();
    let mut available = false;
    for page in [channel, global] {
        if matches!(page, Err(Error::Unauthorized)) {
            return Err(Error::Unauthorized);
        }
        let Some(sets) = page
            .as_ref()
            .ok()
            .and_then(|v| v.get("data"))
            .and_then(Value::as_array)
        else {
            continue;
        };
        available = true;
        for badge in sets {
            let Some(set) = field(badge, "set_id").filter(|s| opaque(s)) else {
                continue;
            };
            let Some(versions) = badge.get("versions").and_then(Value::as_array) else {
                continue;
            };
            for item in versions {
                let Some(version) = field(item, "id").filter(|s| opaque(s)) else {
                    continue;
                };
                let Some(image) = field(item, "image_url_2x").filter(|url| badge_image(url)) else {
                    continue;
                };
                if seen.insert((set.to_owned(), version.to_owned())) {
                    rows.push(json!({"set":set,"version":version,"title":field(item,"title").unwrap_or(set),"image":image}));
                }
            }
        }
    }
    available
        .then(|| collection(rows))
        .ok_or(Error::Unavailable)
}

/// Accept only the 2x public badge asset path on the Twitch CDN.
fn badge_image(url: &str) -> bool {
    url.strip_prefix("https://static-cdn.jtvnw.net/badges/v1/")
        .and_then(|path| path.strip_suffix("/2"))
        .is_some_and(|id| {
            id.len() == 36
                && id.bytes().enumerate().all(|(index, byte)| {
                    if matches!(index, 8 | 13 | 18 | 23) {
                        byte == b'-'
                    } else {
                        byte.is_ascii_hexdigit()
                    }
                })
        })
}
