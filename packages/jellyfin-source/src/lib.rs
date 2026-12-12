//! Blocking Jellyfin source. Create and use sessions on a synchronous worker
//! outside any async runtime. Login and each read make one bounded request.
//! Keep the session on the worker and forward only catalogue data to the UI.
//! spec: docs/specs/jellyfin-source.spec.md

use std::{fmt, io::Read, time::Duration};

use reqwest::{
    StatusCode, Url,
    blocking::{Client, RequestBuilder},
    header::{AUTHORIZATION, HeaderValue},
    redirect::Policy,
};
use serde_json::{Value, json};

pub mod catalogue;
pub mod lyrics;
pub mod playback;
pub mod quick_connect;
pub mod timeline;

/// Request deadline. spec: docs/specs/jellyfin-source.spec.md#session
const TIMEOUT: Duration = Duration::from_secs(15);
/// Maximum metadata payload. spec: docs/specs/jellyfin-source.spec.md#session
const MAX_BODY: u64 = 4 * 1024 * 1024;
/// Bound submitted form fields before encoding.
const MAX_FIELD: usize = 4096;

/// Caller recovery choices. Foreign diagnostics can contain credentials or
/// payloads, so retain only safe classifications.
/// spec: docs/specs/jellyfin-source.spec.md#session
#[derive(Debug, thiserror::Error, Clone, Copy, PartialEq, Eq)]
pub enum Error {
    /// Invalid server or field.
    #[error("Check the Jellyfin address and input fields")]
    InvalidInput,
    /// Credentials rejected.
    #[error("Jellyfin denied access. Sign in again")]
    Unauthorized,
    /// Quick Connect challenge reached its deadline.
    #[error("Quick Connect expired. Request a new code")]
    Expired,
    /// Other unsuccessful HTTP response.
    #[error("Jellyfin returned HTTP {0}. Check server availability")]
    Http(u16),
    /// Request or download failed.
    #[error("Cannot reach Jellyfin. Check the connection and retry")]
    Transport,
    /// Response malformed or too large.
    #[error("Invalid Jellyfin response. Check the server version")]
    InvalidResponse,
    /// No usable static stream.
    #[error("Direct playback unavailable. Choose another source")]
    Unavailable,
}

/// Restrict header values and opaque source identifiers to safe characters.
/// spec: docs/specs/jellyfin-source.spec.md#session
fn valid_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_FIELD
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

/// Classify a response status without reading its body.
/// spec: docs/specs/jellyfin-source.spec.md#session
fn accept(status: StatusCode) -> Result<(), Error> {
    if matches!(status, StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN) {
        return Err(Error::Unauthorized);
    }
    if !status.is_success() {
        return Err(Error::Http(status.as_u16()));
    }
    Ok(())
}

/// Parse bounded metadata without exposing response data in errors.
/// spec: docs/specs/jellyfin-source.spec.md#session
fn decode<T: serde::de::DeserializeOwned>(status: StatusCode, body: impl Read) -> Result<T, Error> {
    accept(status)?;
    let mut bytes = Vec::new();
    let count = body
        .take(MAX_BODY + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::Transport)?;
    if u64::try_from(count).map_err(|_| Error::InvalidResponse)? > MAX_BODY {
        return Err(Error::InvalidResponse);
    }
    serde_json::from_slice(&bytes).map_err(|_| Error::InvalidResponse)
}

/// Inspect requests and feed fixture responses without a network.
#[cfg(test)]
type Fixture = fn(&reqwest::blocking::Request) -> (StatusCode, Vec<u8>);

/// Client bound to one configured origin and device.
/// spec: docs/specs/jellyfin-source.spec.md#session
#[derive(Clone)]
struct Server {
    /// Path prefix including a trailing slash.
    base: Url,
    /// Reused connection pool.
    client: Client,
    /// Device information used on every request.
    identity: String,
    /// Offline substitute that inspects the final request.
    #[cfg(test)]
    fixture: Option<Fixture>,
}

impl Server {
    /// Restrict the origin before attaching credentials.
    /// spec: docs/specs/jellyfin-source.spec.md#session
    fn new(base: &str, device_id: &str) -> Result<Self, Error> {
        // * URL parsers can silently reinterpret an empty authority as a host in the path.
        let authority = base
            .strip_prefix("https://")
            .or_else(|| base.strip_prefix("http://"))
            .and_then(|rest| rest.split('/').next())
            .ok_or(Error::InvalidInput)?;
        if !valid_id(device_id)
            || base.len() > MAX_FIELD
            || authority.is_empty()
            || authority.contains('@')
            || base.contains('\\')
            || base.chars().any(char::is_control)
        {
            return Err(Error::InvalidInput);
        }
        let base = Url::parse(&format!("{}/", base.trim_end_matches('/')))
            .map_err(|_| Error::InvalidInput)?;
        if !base.has_host()
            || !base.username().is_empty()
            || base.password().is_some()
            || base.query().is_some()
            || base.fragment().is_some()
        {
            return Err(Error::InvalidInput);
        }
        let client = Client::builder()
            .redirect(Policy::none())
            .timeout(TIMEOUT)
            .build()
            .map_err(|_| Error::Transport)?;
        let identity = format!(
            r#"MediaBrowser Client="yaai.os", Device="yaai.os", DeviceId="{device_id}", Version="{}""#,
            env!("CARGO_PKG_VERSION")
        );
        Ok(Self {
            base,
            client,
            identity,
            #[cfg(test)]
            fixture: None,
        })
    }

    /// Paths are internal constants or built from validated identifiers.
    /// spec: docs/specs/jellyfin-source.spec.md#session
    fn endpoint(&self, path: &str) -> Result<Url, Error> {
        self.base.join(path).map_err(|_| Error::InvalidInput)
    }

    /// Mark the header sensitive before dispatch and hand the response to `finish`.
    /// spec: docs/specs/jellyfin-source.spec.md#session
    fn dispatch<T>(
        &self,
        builder: RequestBuilder,
        auth: &str,
        finish: impl FnOnce(StatusCode, &mut dyn Read) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let mut header = HeaderValue::from_str(auth).map_err(|_| Error::InvalidInput)?;
        header.set_sensitive(true);
        let request = builder
            .header(AUTHORIZATION, header)
            .build()
            .map_err(|_| Error::InvalidInput)?;
        #[cfg(test)]
        if let Some(fixture) = self.fixture {
            let (status, data) = fixture(&request);
            return finish(status, &mut data.as_slice());
        }
        let mut response = self.client.execute(request).map_err(|_| Error::Transport)?;
        finish(response.status(), &mut response)
    }

    /// Send a metadata request and decode its bounded JSON reply.
    /// spec: docs/specs/jellyfin-source.spec.md#session
    fn send<T: serde::de::DeserializeOwned>(
        &self,
        builder: RequestBuilder,
        auth: &str,
    ) -> Result<T, Error> {
        self.dispatch(builder, auth, |status, body| decode(status, body))
    }

    /// Send a write whose reply carries no content. The body is never read.
    /// spec: docs/specs/jellyfin-source.spec.md#playback-reports
    fn submit(&self, builder: RequestBuilder, auth: &str) -> Result<(), Error> {
        self.dispatch(builder, auth, |status, _| accept(status))
    }

    /// Exchange a password once. Never retain it on the session.
    /// spec: docs/specs/jellyfin-source.spec.md#session
    fn authenticate(&self, username: &str, password: &str) -> Result<Jellyfin, Error> {
        if username.trim().is_empty() || username.len() > MAX_FIELD || password.len() > MAX_FIELD {
            return Err(Error::InvalidInput);
        }
        let request = self
            .client
            .post(self.endpoint("Users/AuthenticateByName")?)
            .json(&json!({"Username":username,"Pw":password}));
        self.exchange(request)
    }

    /// Both sign-in paths must return the same validated session.
    /// spec: docs/specs/jellyfin-source.spec.md#session
    /// spec: docs/specs/jellyfin-source.spec.md#quick-connect
    fn exchange(&self, request: RequestBuilder) -> Result<Jellyfin, Error> {
        let reply: Value = self.send(request, &self.identity)?;
        let user = reply
            .pointer("/User/Id")
            .and_then(Value::as_str)
            .ok_or(Error::InvalidResponse)?;
        let token = reply
            .get("AccessToken")
            .and_then(Value::as_str)
            .ok_or(Error::InvalidResponse)?;
        self.clone()
            .session(user, token)
            .map_err(|_| Error::InvalidResponse)
    }

    /// Bind session identifiers to this origin.
    /// spec: docs/specs/jellyfin-source.spec.md#session
    fn session(self, user_id: &str, token: &str) -> Result<Jellyfin, Error> {
        if !valid_id(user_id) || !valid_id(token) {
            return Err(Error::InvalidInput);
        }
        Ok(Jellyfin {
            authorization: format!(r#"{}, Token="{token}""#, self.identity),
            server: self,
            user: UserId(user_id.to_owned()),
            token: token.to_owned(),
        })
    }
}

/// Authenticated user identity.
struct UserId(String);

/// Worker-owned session. Never forward credentials to the UI.
/// spec: docs/specs/jellyfin-source.spec.md#session
pub struct Jellyfin {
    /// Configured device and server.
    server: Server,
    /// User that owns all metadata reads.
    user: UserId,
    /// Secret for secure storage.
    token: String,
    /// Sensitive header for requests and static streams.
    authorization: String,
}

impl fmt::Debug for Jellyfin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Jellyfin").finish_non_exhaustive()
    }
}

impl Jellyfin {
    /// Sign in with a stable device identifier.
    /// spec: docs/specs/jellyfin-source.spec.md#session
    /// # Errors
    /// Returns input, transport, authorization or response errors.
    pub fn login(
        base: &str,
        device_id: &str,
        username: &str,
        password: &str,
    ) -> Result<Self, Error> {
        Server::new(base, device_id)?.authenticate(username, password)
    }

    /// Restore a saved session for its original server without I/O.
    /// spec: docs/specs/jellyfin-source.spec.md#session
    /// # Errors
    /// Returns invalid configuration or client initialization failures.
    pub fn restore(base: &str, device_id: &str, user_id: &str, token: &str) -> Result<Self, Error> {
        Server::new(base, device_id)?.session(user_id, token)
    }

    /// User identifier for restoring this session.
    #[must_use]
    pub fn user_id(&self) -> &str {
        &self.user.0
    }

    /// Secret for secure storage only.
    #[must_use]
    pub fn token(&self) -> &str {
        &self.token
    }

    /// Sensitive Authorization value for same-server playback without redirects.
    #[must_use]
    pub fn authorization(&self) -> &str {
        &self.authorization
    }

    /// Scope every metadata read to the authenticated user.
    /// spec: docs/specs/jellyfin-source.spec.md#session
    fn read<T: serde::de::DeserializeOwned>(&self, mut url: Url) -> Result<T, Error> {
        // * Only the URL mutation is needed.
        let _ = url.query_pairs_mut().append_pair("UserId", self.user_id());
        self.server
            .send(self.server.client.get(url), self.authorization())
    }
}

#[cfg(test)]
mod tests {
    //! Exercise the authenticated API against offline Jellyfin responses.
    use super::*;
    use crate::catalogue::{ItemId, Kind};
    use reqwest::Method;

    /// A prefixed URL ensures no endpoint loses the reverse proxy path.
    const BASE: &str = "https://media.invalid/jellyfin";

    /// Build a fresh worker session with an offline request handler.
    fn session(fixture: Fixture) -> Jellyfin {
        let mut client = Jellyfin::restore(BASE, "tv", "user", "private-token").unwrap();
        client.server.fixture = Some(fixture);
        client
    }

    /// Successful JSON response.
    fn success(value: &Value) -> (StatusCode, Vec<u8>) {
        (StatusCode::OK, serde_json::to_vec(value).unwrap())
    }

    /// spec: docs/specs/jellyfin-source.spec.md#session
    #[test]
    fn login_posts_password_once_then_sends_only_a_sensitive_header() {
        let mut server = Server::new(BASE, "tv").unwrap();
        server.fixture = Some(|request| {
            assert!(request.headers()[AUTHORIZATION].is_sensitive());
            let header = request.headers()[AUTHORIZATION].to_str().unwrap();
            assert!(header.contains(r#"DeviceId="tv""#));
            assert!(!request.url().as_str().contains("secret"));
            match request.url().path() {
                "/jellyfin/Users/AuthenticateByName" => {
                    assert_eq!(request.method(), Method::POST);
                    assert!(!header.contains("Token"));
                    let credentials: Value =
                        serde_json::from_slice(request.body().unwrap().as_bytes().unwrap())
                            .unwrap();
                    assert_eq!(
                        credentials,
                        json!({"Username":"alice","Pw":"secret-password"})
                    );
                    success(&json!({"User":{"Id":"person"},"AccessToken":"secret-token"}))
                }
                "/jellyfin/UserViews" => {
                    assert_eq!(request.method(), Method::GET);
                    assert_eq!(request.url().query(), Some("UserId=person"));
                    assert!(header.ends_with(r#"Token="secret-token""#));
                    success(
                        &json!({"Items":[{"Id":"library","Name":"TV","Type":"CollectionFolder"}],"TotalRecordCount":1}),
                    )
                }
                _ => panic!("Unexpected endpoint"),
            }
        });
        let client = server.authenticate("alice", "secret-password").unwrap();
        assert_eq!(client.user_id(), "person");
        assert_eq!(client.token(), "secret-token");
        assert!(!format!("{client:?}").contains("secret"));
        assert_eq!(client.libraries().unwrap()[0].kind, Kind::Folder);
    }

    /// spec: docs/specs/jellyfin-source.spec.md#session
    #[test]
    fn rejects_credentials_in_urls_and_unsafe_identifiers() {
        for url in [
            "ftp://media.invalid",
            "https://user:pass@media.invalid",
            "https://media.invalid?token=x",
            "https:///media.invalid",
            "https://media.\ninvalid",
            "https://media.invalid\\wrong",
            "http://media.invalid/#fragment",
            "media.invalid",
        ] {
            assert_eq!(
                Jellyfin::restore(url, "tv", "user", "token").unwrap_err(),
                Error::InvalidInput
            );
        }
        for id in ["", "..", "x/../y", "x\r\n", "broken\""] {
            assert_eq!(id.parse::<ItemId>(), Err(Error::InvalidInput));
            assert_eq!(
                Jellyfin::restore(BASE, id, "user", "token").unwrap_err(),
                Error::InvalidInput
            );
            assert_eq!(
                Jellyfin::restore(BASE, "tv", "user", id).unwrap_err(),
                Error::InvalidInput
            );
        }
    }

    /// spec: docs/specs/jellyfin-source.spec.md#session
    #[test]
    fn interrupted_body_is_a_transport_error() {
        /// Simulates an interrupted response without network I/O.
        struct BrokenDownload;
        impl Read for BrokenDownload {
            fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
                Err(std::io::ErrorKind::ConnectionReset.into())
            }
        }
        assert_eq!(
            decode::<Value>(StatusCode::OK, BrokenDownload),
            Err(Error::Transport)
        );
    }

    /// spec: docs/specs/jellyfin-source.spec.md#session
    #[test]
    fn errors_distinguish_denial_redirect_server_failure_and_invalid_metadata() {
        for (code, error) in [
            (401, Error::Unauthorized),
            (403, Error::Unauthorized),
            (302, Error::Http(302)),
            (503, Error::Http(503)),
            (200, Error::InvalidResponse),
        ] {
            let actual = decode::<Value>(StatusCode::from_u16(code).unwrap(), "secret".as_bytes())
                .unwrap_err();
            assert_eq!(actual, error);
            assert!(!format!("{actual:?}{actual}").contains("secret"));
        }
        let mut server = Server::new(BASE, "tv").unwrap();
        server.fixture = Some(|_| success(&json!({"AccessToken":"secret"})));
        assert_eq!(
            server.authenticate("a", "b").unwrap_err(),
            Error::InvalidResponse
        );
        let oversized = session(|_| {
            let mut bytes = br#"{"Items":[],"TotalRecordCount":0}"#.to_vec();
            bytes.resize(usize::try_from(MAX_BODY + 1).unwrap(), b' ');
            (StatusCode::OK, bytes)
        });
        assert_eq!(oversized.libraries(), Err(Error::InvalidResponse));
    }

    /// spec: docs/specs/jellyfin-source.spec.md#library-pages
    #[test]
    fn children_advance_over_dropped_rows_and_preserve_episode_metadata() {
        let client = session(|request| {
            assert_eq!(request.url().path(), "/jellyfin/Items");
            let params = request
                .url()
                .query_pairs()
                .collect::<std::collections::BTreeMap<_, _>>();
            assert_eq!(params["ParentId"], "show");
            assert_eq!(params["Recursive"], "false");
            assert_eq!(params["Limit"], "50");
            match params["StartIndex"].as_ref() {
                "0" => success(
                    &json!({"Items":[{"Id":"bad/id","Name":"x"},{"Id":"empty","Name":" "}],"TotalRecordCount":3}),
                ),
                "2" => success(
                    &json!({"Items":[{"Id":"episode","Name":"Pilot","Type":"Episode","ParentIndexNumber":1,"IndexNumber":2,"RunTimeTicks":100_000_000,"UserData":{"PlaybackPositionTicks":25_000_000},"ImageTags":{"Primary":"a&b"}}],"TotalRecordCount":3,"StartIndex":2}),
                ),
                _ => panic!("Unrecognised cursor"),
            }
        });
        let parent = "show".parse().unwrap();
        let first = client.children(&parent, None).unwrap();
        assert_eq!(first.items, []);
        assert!(first.next.is_some());
        let second = client.children(&parent, first.next).unwrap();
        assert_eq!(second.next, None);
        let item = &second.items[0];
        assert_eq!(item.kind, Kind::Episode);
        assert_eq!((item.parent_index, item.index), (Some(1), Some(2)));
        assert_eq!(item.duration, Some(Duration::from_secs(10)));
        assert_eq!(item.position, Some(Duration::from_millis(2500)));
        assert_eq!(
            item.artwork.as_deref(),
            Some("https://media.invalid/jellyfin/Items/episode/Images/Primary?tag=a%26b")
        );
    }

    /// Skip empty directory aliases without hiding albums or unscanned folders.
    /// spec: docs/specs/jellyfin-source.spec.md#library-pages
    #[test]
    fn only_known_empty_folders_are_hidden() {
        let client = session(|request| {
            assert!(
                request
                    .url()
                    .query_pairs()
                    .any(|(name, value)| name == "Fields" && value.contains("ChildCount"))
            );
            success(&json!({"Items":[
                {"Id":"alias","Type":"Folder","Name":"Disc","ChildCount":0},
                {"Id":"album","Type":"MusicAlbum","Name":"Disc","ChildCount":0},
                {"Id":"unknown","Type":"Folder","Name":"Other"},
                {"Id":"full","Type":"Folder","Name":"More","ChildCount":1}
            ],"TotalRecordCount":5}))
        });
        let page = client.children(&"music".parse().unwrap(), None).unwrap();
        assert!(
            page.items
                .iter()
                .map(|i| i.id.as_ref())
                .eq(["album", "unknown", "full"])
        );
        assert!(page.next.is_some());
    }

    /// spec: docs/specs/jellyfin-source.spec.md#library-pages
    #[test]
    fn search_escapes_delimiters_and_stops_on_empty_pages() {
        let client = session(|request| {
            assert!(
                request
                    .url()
                    .as_str()
                    .contains("SearchTerm=a%26b+%23c&Recursive=true")
            );
            success(&json!({"Items":[],"TotalRecordCount":12}))
        });
        assert_eq!(client.search("  ", None), Err(Error::InvalidInput));
        assert_eq!(client.search("a&b #c", None).unwrap().next, None);
        let mismatched =
            session(|_| success(&json!({"Items":[],"TotalRecordCount":1,"StartIndex":1})));
        assert_eq!(mismatched.resume(None), Err(Error::InvalidResponse));
    }

    /// spec: docs/specs/jellyfin-source.spec.md#direct-playback
    /// spec: docs/specs/jellyfin-source.spec.md#library-pages
    #[test]
    fn inv_playback_001_resume_uses_static_video_and_only_embedded_text() {
        let client = session(|request| match request.url().path() {
            "/jellyfin/UserItems/Resume" => success(
                &json!({"Items":[{"Id":"film","Name":"Film","Type":"Movie"}],"TotalRecordCount":1}),
            ),
            "/jellyfin/Items/film/PlaybackInfo" => success(&json!({"MediaSources":[
                {"Id":"burn","SupportsDirectPlay":false,"TranscodingUrl":"https://other.invalid"},
                {"Id":"original","Container":"mkv","SupportsDirectPlay":true,"Path":"https://other.invalid","MediaStreams":[
                    {"Type":"Video","Codec":"hevc","VideoRangeType":"DOVI","DvProfile":7},
                    {"Type":"Audio","Index":1,"Codec":"ac3","Language":"eng"},
                    {"Type":"Subtitle","Index":2,"Codec":"pgssub"},
                    {"Type":"Subtitle","Index":3,"Codec":"ass"},
                    {"Type":"Subtitle","Index":4,"Codec":"srt","IsExternal":true},
                    {"Type":"Subtitle","Index":5,"Codec":"srt","IsTextSubtitleStream":false}
                ]}
            ]})),
            _ => panic!("Unexpected playback request"),
        });
        let item = &client.resume(None).unwrap().items[0];
        let direct = client.playback(item).unwrap();
        assert_eq!(
            direct.url,
            "https://media.invalid/jellyfin/Videos/film/stream?Static=true&MediaSourceId=original"
        );
        assert_eq!(direct.source.as_ref(), "original");
        assert_eq!(direct.video_codec.as_deref(), Some("hevc"));
        assert_eq!(direct.dolby_vision_profile, Some(7));
        assert_eq!(direct.audio[0].language.as_deref(), Some("eng"));
        assert_eq!(direct.subtitles.len(), 1);
        assert_eq!(direct.subtitles[0].codec, "ass");
    }

    /// spec: docs/specs/jellyfin-source.spec.md#direct-playback
    /// spec: docs/specs/jellyfin-source.spec.md#library-pages
    #[test]
    fn recent_music_uses_audio_stream_and_refuses_unavailable_sources() {
        let client = session(|request| match request.url().path() {
            "/jellyfin/Items" => {
                assert!(
                    request
                        .url()
                        .as_str()
                        .contains("SortBy=DateCreated&SortOrder=Descending")
                );
                success(
                    &json!({"Items":[{"Id":"song","Name":"Title","Type":"Audio","Artists":["Singer"],"UserData":{"PlaybackPositionTicks":0}}],"TotalRecordCount":1}),
                )
            }
            "/jellyfin/Items/song/PlaybackInfo" => success(
                &json!({"MediaSources":[{"Id":"source","Container":"flac","SupportsDirectPlay":true}]}),
            ),
            _ => panic!("Unexpected audio request"),
        });
        let item = &client.recent(None).unwrap().items[0];
        assert_eq!(item.position, None);
        assert_eq!(item.artists, ["Singer"]);
        assert!(
            client
                .playback(item)
                .unwrap()
                .url
                .contains("/Audio/song/stream?")
        );
        let unavailable =
            session(|_| success(&json!({"MediaSources":[],"ErrorCode":"NoCompatibleStream"})));
        assert_eq!(unavailable.playback(item), Err(Error::Unavailable));
    }
}
