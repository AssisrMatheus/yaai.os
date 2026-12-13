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

pub mod alternative;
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
    /// Validated device identifier, scoping server-side encodings.
    device: String,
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
            device: device_id.to_owned(),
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

    /// Configured server root for comparing artwork origins before authorization.
    /// spec: docs/specs/jellyfin-source.spec.md#session
    #[must_use]
    pub fn server_root(&self) -> &str {
        self.server.base.as_str()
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

    /// Mark `item` played or unplayed for the authenticated user. A season covers
    /// its whole season; the server owns each episode's state.
    /// spec: docs/specs/jellyfin-source.spec.md#watched-state
    /// # Errors
    /// Returns invalid input for a kind other than movie, episode or season, or
    /// the request's authorization, HTTP or transport error.
    pub fn set_watched(&self, item: &catalogue::Item, watched: bool) -> Result<(), Error> {
        use catalogue::Kind;
        if !matches!(item.kind, Kind::Movie | Kind::Episode | Kind::Season) {
            return Err(Error::InvalidInput);
        }
        let mut url = self
            .server
            .endpoint(&format!("UserPlayedItems/{}", item.id.as_ref()))?;
        let _ = url.query_pairs_mut().append_pair("UserId", self.user_id());
        let request = if watched {
            self.server.client.post(url)
        } else {
            self.server.client.delete(url)
        };
        self.server.submit(request, self.authorization())
    }
}

#[cfg(test)]
mod tests {
    //! Exercise the authenticated API against offline Jellyfin responses.
    use super::*;
    use crate::catalogue::{ItemId, Kind};
    use reqwest::Method;
    use std::cell::RefCell;

    /// A prefixed URL ensures no endpoint loses the reverse proxy path.
    const BASE: &str = "https://media.invalid/jellyfin";

    /// spec: docs/specs/jellyfin-source.spec.md#playback-order
    #[test]
    fn playback_order_follows_series_pages_and_checks_membership() {
        let client = session(|request| {
            assert_eq!(request.url().path(), "/jellyfin/Shows/show/Episodes");
            let query = request.url().query().unwrap();
            assert!(query.contains("UserId=user"));
            if query.contains("StartIndex=0") {
                success(&json!({"TotalRecordCount":4,"Items":[
                    {"Type":"Episode","Id":"b","SeriesId":"show","Name":"B","ParentIndexNumber":2,"IndexNumber":1}
                ]}))
            } else {
                assert!(query.contains("StartIndex=1"));
                success(&json!({"StartIndex":1,"TotalRecordCount":4,"Items":[
                    {"Type":"Episode","Id":"x","SeriesId":"other","Name":"X","ParentIndexNumber":1,"IndexNumber":2},
                    {"Type":"Episode","Id":"u","SeriesId":"show","Name":"Unknown","ParentIndexNumber":1},
                    {"Type":"Episode","Id":"a","SeriesId":"show","Name":"A","ParentIndexNumber":1,"IndexNumber":1,"UserData":{"Played":true}}
                ]}))
            }
        });
        let mut episode = playable("a", Kind::Episode);
        episode.series_id = Some("show".parse().unwrap());
        let order = client.playback_order(&episode).unwrap();
        assert!(order[0].watched);
        assert!(!order[1].watched);
        assert_eq!(
            order
                .iter()
                .map(|item| item.id.as_ref())
                .collect::<Vec<_>>(),
            ["a", "b"]
        );
    }

    /// spec: docs/specs/jellyfin-source.spec.md#playback-order
    #[test]
    fn movie_order_uses_only_a_box_set_containing_the_current_title() {
        let client = session(|request| {
            if request.url().path().ends_with("/Collections") {
                success(
                    &json!({"TotalRecordCount":1,"Items":[{"Type":"BoxSet","Id":"box","Name":"Series"}]}),
                )
            } else {
                assert!(request.url().query().unwrap().contains("ParentId=box"));
                success(&json!({"TotalRecordCount":2,"Items":[
                    {"Type":"Movie","Id":"b","Name":"First"},
                    {"Type":"Movie","Id":"a","Name":"Second"}
                ]}))
            }
        });
        let order = client.playback_order(&playable("a", Kind::Movie)).unwrap();
        assert_eq!(
            order
                .iter()
                .map(|item| item.id.as_ref())
                .collect::<Vec<_>>(),
            ["b", "a"]
        );
        assert_eq!(
            client
                .playback_order(&playable("other", Kind::Movie))
                .unwrap()
                .len(),
            0
        );
    }

    /// Build a fresh worker session with an offline request handler.
    fn session(fixture: Fixture) -> Jellyfin {
        let mut client = Jellyfin::restore(BASE, "tv", "user", "private-token").unwrap();
        client.server.fixture = Some(fixture);
        client
    }

    /// spec: docs/specs/jellyfin-source.spec.md#library-pages
    #[test]
    fn queue_resolution_checks_the_server_item_against_the_requested_id() {
        let client = session(|request| {
            assert_eq!(request.url().path(), "/jellyfin/Items");
            let query = request.url().query().unwrap();
            assert!(query.contains("UserId=user"));
            assert!(query.contains("Recursive=true"));
            assert!(query.contains("Ids=track") || query.contains("Ids=other"));
            success(
                &json!({"TotalRecordCount":1,"Items":[{"Type":"Audio","Id":"track","Name":"Song"}]}),
            )
        });
        assert_eq!(
            client.queued(&"track".parse().unwrap()).unwrap().title,
            "Song"
        );
        assert!(matches!(
            client.queued(&"other".parse().unwrap()),
            Err(Error::InvalidResponse)
        ));
    }

    /// spec: docs/specs/jellyfin-source.spec.md#library-pages
    #[test]
    fn film_groups_require_one_box_set_or_a_franchise_identifier() {
        let client = session(|request| {
            let query = request.url().query().unwrap();
            assert!(query.contains("UserId=user"));
            match request.url().path() {
                "/jellyfin/Items" => success(&json!({"TotalRecordCount":1,"Items":[{
                    "Type":"Movie","Id":"film","Name":"Part II","ProviderIds":{"TmdbCollection":"782"}
                }]})),
                "/jellyfin/Items/film/Collections" => success(&json!({"TotalRecordCount":1,
                    "Items":[{"Type":"BoxSet","Id":"box"}]})),
                "/jellyfin/Items/other/Collections" => success(&json!({"TotalRecordCount":2,
                    "Items":[{"Type":"BoxSet","Id":"box"},{"Type":"BoxSet","Id":"another"}]})),
                path => panic!("unexpected path: {path}"),
            }
        });
        let id = "film".parse().unwrap();
        assert_eq!(client.queued(&id).unwrap().tmdb_collection, Some(782));
        assert_eq!(
            client.movie_collection(&id).unwrap(),
            Some("box".parse().unwrap())
        );
        assert_eq!(
            client.movie_collection(&"other".parse().unwrap()).unwrap(),
            None
        );
    }

    /// spec: docs/specs/jellyfin-source.spec.md#library-pages
    #[test]
    fn collection_listing_and_children_keep_the_user_scope_and_picture_height() {
        let client = session(|request| {
            let query = request.url().query().unwrap();
            assert!(query.contains("UserId=user"));
            if query.contains("IncludeItemTypes=BoxSet") {
                assert!(query.contains("Recursive=true"));
                success(
                    &json!({"TotalRecordCount":1,"Items":[{"Type":"BoxSet","Id":"box","Name":"Saga"}]}),
                )
            } else {
                assert!(query.contains("ParentId=box"));
                success(
                    &json!({"TotalRecordCount":1,"Items":[{"Type":"Movie","Id":"movie","Name":"Film","Height":2160}]}),
                )
            }
        });
        let groups = client.collections(None).unwrap();
        assert_eq!(groups.items[0].kind, Kind::Folder);
        let members = client.children(&groups.items[0].id, None).unwrap();
        assert_eq!(members.items[0].height, Some(2160));
    }

    /// Successful JSON response.
    fn success(value: &Value) -> (StatusCode, Vec<u8>) {
        (StatusCode::OK, serde_json::to_vec(value).unwrap())
    }

    /// spec: docs/specs/jellyfin-source.spec.md#watched-state
    #[test]
    fn set_watched_posts_or_deletes_user_played_items_and_rejects_other_kinds() {
        thread_local! {
            static SEEN: RefCell<Vec<(Method, String, Option<String>)>> =
                const { RefCell::new(Vec::new()) };
        }
        let client = session(|request| {
            SEEN.with(|seen| {
                seen.borrow_mut().push((
                    request.method().clone(),
                    request.url().path().to_owned(),
                    request.url().query().map(str::to_owned),
                ));
            });
            assert!(request.headers()[AUTHORIZATION].is_sensitive());
            assert!(request.body().is_none());
            (StatusCode::NO_CONTENT, Vec::new())
        });
        for kind in [Kind::Movie, Kind::Episode, Kind::Season] {
            client.set_watched(&playable("item1", kind), true).unwrap();
            client.set_watched(&playable("item1", kind), false).unwrap();
        }
        SEEN.with(|seen| {
            let seen = seen.borrow();
            assert_eq!(seen.len(), 6);
            for (method, path, query) in seen.iter() {
                assert_eq!(path, "/jellyfin/UserPlayedItems/item1");
                assert_eq!(query.as_deref(), Some("UserId=user"));
                assert!(matches!(*method, Method::POST | Method::DELETE));
            }
            assert_eq!(seen[0].0, Method::POST);
            assert_eq!(seen[1].0, Method::DELETE);
        });
        for kind in [Kind::Folder, Kind::Series, Kind::Audio, Kind::Other] {
            assert_eq!(
                client.set_watched(&playable("item1", kind), true),
                Err(Error::InvalidInput)
            );
        }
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
                    &json!({"Items":[{"Id":"episode","Name":"Pilot","Type":"Episode","SeasonId":"season1","ParentIndexNumber":1,"IndexNumber":2,"RunTimeTicks":100_000_000,"UserData":{"PlaybackPositionTicks":25_000_000},"ImageTags":{"Primary":"a&b"}}],"TotalRecordCount":3,"StartIndex":2}),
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
        assert_eq!(
            item.playback_parent.as_ref().map(AsRef::as_ref),
            Some("season1")
        );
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
                    {"Type":"Subtitle","Index":4,"Codec":"srt","IsExternal":true,"DeliveryUrl":"https://other.invalid"},
                    {"Type":"Subtitle","Index":6,"Codec":"pgssub","IsExternal":true},
                    {"Type":"Subtitle","Index":7,"Codec":"ass","IsExternal":true,"Language":"ja","IsForced":true,"IsHearingImpaired":true},
                    {"Type":"Subtitle","Index":8,"Codec":"srt","IsExternal":true,"IsTextSubtitleStream":false},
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
        assert_eq!(direct.external.len(), 2);
        assert_eq!(
            direct.external[0].1,
            "https://media.invalid/jellyfin/Videos/film/original/Subtitles/4/Stream.vtt"
        );
        assert!(direct.external[1].0.forced);
        assert!(direct.external[1].0.hearing_impaired);
        assert!(!direct.external[0].0.forced);
        assert_eq!(direct.external[1].0.language.as_deref(), Some("ja"));
        assert_eq!(
            direct.external[1].1,
            "https://media.invalid/jellyfin/Videos/film/original/Subtitles/7/Stream.ass"
        );
    }

    /// Minimal catalogue item for playback resolution.
    fn playable(id: &str, kind: Kind) -> catalogue::Item {
        catalogue::Item {
            collection: false,
            height: None,
            playback_parent: None,
            id: id.parse().unwrap(),
            title: "Title".into(),
            kind,
            overview: None,
            series: None,
            series_id: None,
            tmdb_collection: None,
            album: None,
            artists: Vec::new(),
            year: None,
            imdb: None,
            tmdb: None,
            tvdb: None,
            edition: None,
            version: None,
            parent_index: None,
            index: None,
            index_end: None,
            duration: None,
            position: None,
            watched: false,
            artwork: None,
            backdrop: None,
            logo: None,
        }
    }

    /// spec: docs/specs/jellyfin-source.spec.md#direct-playback
    #[test]
    fn inv_playback_001_versions_keep_distinct_sources_heights_and_own_tracks() {
        let client = session(|request| {
            assert_eq!(request.url().path(), "/jellyfin/Items/film/PlaybackInfo");
            success(&json!({"MediaSources":[
                {"Id":"convert","Container":"mkv","SupportsDirectPlay":false},
                {"Id":"uhd","Container":"mkv","SupportsDirectPlay":true,"MediaStreams":[
                    {"Type":"Video","Codec":"hevc","Height":2160,"VideoRangeType":"HDR10"},
                    {"Type":"Audio","Index":1,"Codec":"truehd","Language":"eng"},
                    {"Type":"Subtitle","Index":2,"Codec":"srt","Language":"eng"},
                    {"Type":"Subtitle","Index":3,"Codec":"srt","IsExternal":true,"Language":"fr"}
                ]},
                {"Id":"UHD","Container":"mp4","SupportsDirectPlay":true},
                {"Id":"live","Container":"ts","SupportsDirectPlay":true,"RequiresOpening":true},
                {"Id":"bad/id","Container":"mkv","SupportsDirectPlay":true},
                {"Id":"bare","SupportsDirectPlay":true},
                {"Id":"hd","Container":"mp4","SupportsDirectPlay":true,"MediaStreams":[
                    {"Type":"Video","Codec":"h264","Height":1080},
                    {"Type":"Audio","Index":4,"Codec":"aac","Language":"deu"},
                    {"Type":"Subtitle","Index":5,"Codec":"pgssub"}
                ]},
                {"Id":"odd","Container":"avi","SupportsDirectPlay":true,"MediaStreams":[
                    {"Type":"Video","Codec":"mpeg4","Height":-1}
                ]},
                {"Id":"zero","Container":"avi","SupportsDirectPlay":true,"MediaStreams":[
                    {"Type":"Video","Codec":"mpeg4","Height":0}
                ]},
                {"Id":"huge","Container":"avi","SupportsDirectPlay":true,"MediaStreams":[
                    {"Type":"Video","Codec":"mpeg4","Height":4_294_967_296_u64}
                ]}
            ]}))
        });
        let item = playable("film", Kind::Movie);
        let versions = client.play_versions(&item).unwrap();
        let ids: Vec<_> = versions.iter().map(|(_, d)| d.source.as_ref()).collect();
        assert_eq!(ids, ["uhd", "hd", "odd", "zero", "huge"]);
        let heights: Vec<_> = versions.iter().map(|(h, _)| *h).collect();
        assert_eq!(heights, [Some(2160), Some(1080), None, None, None]);
        assert_eq!(versions[0].1, client.playback(&item).unwrap());
        let (_, uhd) = &versions[0];
        assert_eq!(uhd.dynamic_range.as_deref(), Some("HDR10"));
        assert_eq!(uhd.audio[0].codec, "truehd");
        assert_eq!(uhd.subtitles[0].index, playback::TrackIndex(2));
        assert_eq!(
            uhd.external[0].1,
            "https://media.invalid/jellyfin/Videos/film/uhd/Subtitles/3/Stream.vtt"
        );
        let (_, hd) = &versions[1];
        assert_eq!(
            hd.url,
            "https://media.invalid/jellyfin/Videos/film/stream?Static=true&MediaSourceId=hd"
        );
        assert_eq!(hd.audio.len(), 1);
        assert_eq!(hd.audio[0].language.as_deref(), Some("deu"));
        assert!(hd.subtitles.is_empty() && hd.external.is_empty());
    }

    /// spec: docs/specs/jellyfin-source.spec.md#direct-playback
    #[test]
    fn first_picture_owns_its_height_even_without_a_codec() {
        let client = session(|_| {
            success(&json!({"MediaSources":[
                {"Id":"film","Container":"mkv","SupportsDirectPlay":true,"MediaStreams":[
                    {"Type":"Video","Height":2160},
                    {"Type":"Video","Codec":"h264","Height":1080}
                ]}
            ]}))
        });
        let versions = client
            .play_versions(&playable("film", Kind::Movie))
            .unwrap();
        assert_eq!(versions[0].0, Some(2160));
        assert_eq!(versions[0].1.video_codec, None);
    }

    /// spec: docs/specs/jellyfin-source.spec.md#direct-playback
    #[test]
    fn versions_are_bounded_and_refuse_items_without_a_direct_source() {
        let many = session(|_| {
            let sources: Vec<Value> = (0..40)
                .map(|n| json!({"Id":format!("v{n}"),"Container":"mkv","SupportsDirectPlay":true}))
                .collect();
            success(&json!({ "MediaSources": sources }))
        });
        let item = playable("film", Kind::Movie);
        let versions = many.play_versions(&item).unwrap();
        assert_eq!(versions.len(), 32);
        assert_eq!(versions[31].1.source.as_ref(), "v31");
        let none = session(|_| {
            success(
                &json!({"MediaSources":[{"Id":"x","Container":"mkv","SupportsDirectPlay":false}]}),
            )
        });
        assert_eq!(none.play_versions(&item), Err(Error::Unavailable));
        let song = session(|_| {
            success(
                &json!({"MediaSources":[{"Id":"s","Container":"flac","SupportsDirectPlay":true,
                "MediaStreams":[{"Type":"Video","Codec":"mjpeg","Height":600}]}]}),
            )
        });
        let audio = playable("song", Kind::Audio);
        assert_eq!(song.play_versions(&audio).unwrap()[0].0, None);
        let folder = playable("dir", Kind::Folder);
        assert_eq!(song.play_versions(&folder), Err(Error::Unavailable));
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

    /// spec: docs/specs/jellyfin-source.spec.md#library-pages
    #[test]
    fn catalogue_endpoints_request_provider_ids_with_overview_and_child_count() {
        let client = session(|request| {
            let params = request
                .url()
                .query_pairs()
                .collect::<std::collections::BTreeMap<_, _>>();
            assert_eq!(params["Fields"], "Overview,ChildCount,ProviderIds");
            assert_eq!(params["EnableUserData"], "true");
            assert_eq!(params["UserId"], "user");
            assert_eq!(params["StartIndex"], "0");
            assert_eq!(params["Limit"], "50");
            let row = match request.url().path() {
                "/jellyfin/Items" if params.contains_key("ParentId") => json!({
                    "Id": "movie1",
                    "Name": "Film",
                    "Type": "Movie",
                    "ProductionYear": 2024,
                    "ProviderIds": {"Imdb": "tt0123456", "Tmdb": "42"}
                }),
                "/jellyfin/Items" if params.contains_key("SearchTerm") => json!({
                    "Id": "show1",
                    "Name": "Show",
                    "Type": "Series",
                    "ProviderIds": {"Tvdb": "777"}
                }),
                "/jellyfin/Items"
                    if params.get("SortBy").map(AsRef::as_ref) == Some("DateCreated") =>
                {
                    json!({
                        "Id": "ep1",
                        "Name": "Pilot",
                        "Type": "Episode",
                        "ParentIndexNumber": 1,
                        "IndexNumber": 1,
                        "ProviderIds": {"Tmdb": "9001"}
                    })
                }
                "/jellyfin/UserItems/Resume" => json!({
                    "Id": "ep2",
                    "Name": "Two Parter",
                    "Type": "Episode",
                    "ParentIndexNumber": 2,
                    "IndexNumber": 3,
                    "IndexNumberEnd": 4,
                    "ProviderIds": {"Imdb": "tt7654321", "Tvdb": "555"}
                }),
                _ => panic!("Unexpected catalogue request: {}", request.url()),
            };
            success(&json!({"Items": [row], "TotalRecordCount": 1}))
        });

        let browsed = client.children(&"lib".parse().unwrap(), None).unwrap();
        assert_eq!(browsed.items[0].imdb.as_deref(), Some("tt0123456"));
        assert_eq!(browsed.items[0].tmdb.as_deref(), Some("42"));
        assert_eq!(browsed.items[0].tvdb, None);

        let searched = client.search("Show", None).unwrap();
        assert_eq!(searched.items[0].tvdb.as_deref(), Some("777"));

        let recent = client.recent(None).unwrap();
        assert_eq!(recent.items[0].tmdb.as_deref(), Some("9001"));

        let resumed = client.resume(None).unwrap();
        assert_eq!(resumed.items[0].imdb.as_deref(), Some("tt7654321"));
        assert_eq!(resumed.items[0].tvdb.as_deref(), Some("555"));
        assert_eq!(resumed.items[0].index_end, Some(4));
    }

    /// spec: docs/specs/jellyfin-source.spec.md#library-pages
    /// spec: docs/specs/identity.spec.md#evidence
    #[test]
    fn provider_ids_match_case_insensitively_without_substituting_parents_or_other_kinds() {
        let client = session(|_| {
            success(&json!({"Items": [
                {
                    "Id": "series1",
                    "Name": "Show",
                    "Type": "Series",
                    "ProviderIds": {
                        "imdb": "tt0123456",
                        "IMDb": "tt0123456",
                        "TMDB": "007",
                        "tVdB": "88",
                        "TmdbCollection": "999",
                        "TvMaze": "123"
                    }
                },
                {
                    "Id": "ep-parent-only",
                    "Name": "Episode",
                    "Type": "Episode",
                    "SeriesId": "series1",
                    "SeasonId": "season1",
                    "ParentId": "season1",
                    "ParentIndexNumber": 1,
                    "IndexNumber": 2,
                    "ProviderIds": {
                        "SeriesImdb": "tt0123456",
                        "SeriesTmdb": "007",
                        "SeriesTvdb": "88",
                        "SeasonTvdb": "99"
                    }
                },
                {
                    "Id": "season1",
                    "Name": "Season 1",
                    "Type": "Season",
                    "ProviderIds": {"Imdb": "tt0123456", "Tmdb": "10", "Tvdb": "20"}
                },
                {
                    "Id": "video1",
                    "Name": "Trailer",
                    "Type": "Video",
                    "ProviderIds": {"Imdb": "tt0123456"}
                },
                {
                    "Id": "audio1",
                    "Name": "Track",
                    "Type": "Audio",
                    "ProviderIds": {"Imdb": "tt0123456"}
                }
            ], "TotalRecordCount": 5}))
        });

        let items = client
            .children(&"lib".parse().unwrap(), None)
            .unwrap()
            .items;
        assert_eq!(items.len(), 5);

        assert_eq!(items[0].imdb.as_deref(), Some("tt0123456"));
        assert_eq!(items[0].tmdb.as_deref(), Some("007"));
        assert_eq!(items[0].tvdb.as_deref(), Some("88"));
        assert_eq!(items[0].tmdb_collection, None);
        assert_eq!(
            items[1].series_id.as_ref().map(AsRef::as_ref),
            Some("series1")
        );

        for item in &items[1..] {
            assert_eq!((&item.imdb, &item.tmdb, &item.tvdb), (&None, &None, &None));
            assert_eq!(item.index_end, None);
        }
    }

    /// spec: docs/specs/jellyfin-source.spec.md#library-pages
    /// spec: docs/specs/identity.spec.md#evidence
    #[test]
    fn ambiguous_and_malformed_evidence_never_drops_to_allow_a_merge() {
        let client = session(|_| {
            success(&json!({"Items": [
                {
                    "Id": "conflict",
                    "Name": "Conflict",
                    "Type": "Movie",
                    "ProviderIds": {"Imdb": "tt0123456", "imdb": "tt7654321", "Tmdb": "42"}
                },
                {
                    "Id": "verbatim-bad",
                    "Name": "Verbatim",
                    "Type": "Movie",
                    "ProviderIds": {"Imdb": "TT0123456", "Tmdb": " ", "Tvdb": ""}
                },
                {
                    "Id": "non-string-tmdb",
                    "Name": "Numeric",
                    "Type": "Movie",
                    "ProviderIds": {"Imdb": "tt0123456", "Tmdb": 42, "Tvdb": null}
                },
                {
                    "Id": "bad-then-good-casing",
                    "Name": "MixedOrder",
                    "Type": "Movie",
                    "ProviderIds": {"imdb": 123, "Imdb": "tt0123456"}
                },
                {
                    "Id": "non-object-providers",
                    "Name": "ArrayProviders",
                    "Type": "Movie",
                    "ProviderIds": ["tt0123456"]
                },
                {
                    "Id": "bad-year-string",
                    "Name": "BadYear",
                    "Type": "Movie",
                    "ProductionYear": "2024",
                    "ProviderIds": {"Imdb": "tt0123456"}
                },
                {
                    "Id": "bad-year-negative",
                    "Name": "NegYear",
                    "Type": "Movie",
                    "ProductionYear": -2024,
                    "ProviderIds": {"Imdb": "tt0123456"}
                },
                {
                    "Id": "zero-year",
                    "Name": "ZeroYear",
                    "Type": "Movie",
                    "ProductionYear": 0,
                    "ProviderIds": {"Imdb": "tt0123456"}
                }
            ], "TotalRecordCount": 8}))
        });

        let items = client
            .children(&"lib".parse().unwrap(), None)
            .unwrap()
            .items;
        assert_eq!(items.len(), 8);

        assert_eq!(items[0].imdb.as_deref(), Some(""));
        assert_eq!(items[0].tmdb.as_deref(), Some("42"));

        assert_eq!(items[1].imdb.as_deref(), Some("TT0123456"));
        assert_eq!(items[1].tmdb.as_deref(), Some(" "));
        assert_eq!(items[1].tvdb.as_deref(), Some(""));

        assert_eq!(items[2].imdb.as_deref(), Some("tt0123456"));
        assert_eq!(items[2].tmdb.as_deref(), Some(""));
        assert_eq!(items[2].tvdb.as_deref(), Some(""));

        assert_eq!(items[3].imdb.as_deref(), Some(""));

        assert_eq!(
            (&items[4].imdb, &items[4].tmdb, &items[4].tvdb),
            (&None, &None, &None)
        );

        for item in &items[5..7] {
            assert_eq!(item.year, None);
            assert_eq!((&item.imdb, &item.tmdb, &item.tvdb), (&None, &None, &None));
        }

        assert_eq!(items[7].year, None);
        assert_eq!(items[7].imdb.as_deref(), Some("tt0123456"));
    }

    /// spec: docs/specs/jellyfin-source.spec.md#library-pages
    /// spec: docs/specs/identity.spec.md#evidence
    #[test]
    fn episode_positions_preserve_bounds_and_withhold_ids_on_malformed_end() {
        let client = session(|_| {
            success(&json!({"Items": [
                {
                    "Id": "single",
                    "Name": "Single",
                    "Type": "Episode",
                    "ParentIndexNumber": 1,
                    "IndexNumber": 2,
                    "IndexNumberEnd": null,
                    "ProviderIds": {"Tvdb": "101"}
                },
                {
                    "Id": "special-multi",
                    "Name": "Special",
                    "Type": "Episode",
                    "ParentIndexNumber": 0,
                    "IndexNumber": 1,
                    "IndexNumberEnd": 2,
                    "ProviderIds": {"Tvdb": "102"}
                },
                {
                    "Id": "inverted",
                    "Name": "Inverted",
                    "Type": "Episode",
                    "ParentIndexNumber": 1,
                    "IndexNumber": 3,
                    "IndexNumberEnd": 2,
                    "ProviderIds": {"Tvdb": "103"}
                },
                {
                    "Id": "zero-end",
                    "Name": "ZeroEnd",
                    "Type": "Episode",
                    "ParentIndexNumber": 1,
                    "IndexNumber": 1,
                    "IndexNumberEnd": 0,
                    "ProviderIds": {"Tvdb": "104"}
                },
                {
                    "Id": "negative-end",
                    "Name": "NegEnd",
                    "Type": "Episode",
                    "ParentIndexNumber": 1,
                    "IndexNumber": 2,
                    "IndexNumberEnd": -1,
                    "ProviderIds": {"Tvdb": "105"}
                },
                {
                    "Id": "string-end",
                    "Name": "StrEnd",
                    "Type": "Episode",
                    "ParentIndexNumber": 1,
                    "IndexNumber": 2,
                    "IndexNumberEnd": "3",
                    "ProviderIds": {"Tvdb": "106"}
                },
                {
                    "Id": "overflow-end",
                    "Name": "BigEnd",
                    "Type": "Episode",
                    "ParentIndexNumber": 1,
                    "IndexNumber": 2,
                    "IndexNumberEnd": 5_000_000_000_u64,
                    "ProviderIds": {"Tvdb": "107"}
                },
                {
                    "Id": "movie-end",
                    "Name": "Movie",
                    "Type": "Movie",
                    "IndexNumberEnd": 2,
                    "ProviderIds": {"Imdb": "tt0123456"}
                }
            ], "TotalRecordCount": 8}))
        });

        let items = client
            .children(&"show".parse().unwrap(), None)
            .unwrap()
            .items;
        assert_eq!(items.len(), 8);

        assert_eq!(
            (items[0].parent_index, items[0].index, items[0].index_end),
            (Some(1), Some(2), None)
        );
        assert_eq!(items[0].tvdb.as_deref(), Some("101"));

        assert_eq!(
            (items[1].parent_index, items[1].index, items[1].index_end),
            (Some(0), Some(1), Some(2))
        );
        assert_eq!(items[1].tvdb.as_deref(), Some("102"));

        assert_eq!(items[2].index_end, Some(2));
        assert_eq!(items[2].tvdb.as_deref(), Some("103"));

        assert_eq!(items[3].index_end, Some(0));
        assert_eq!(items[3].tvdb.as_deref(), Some("104"));

        for item in &items[4..7] {
            assert_eq!(item.index_end, None);
            assert_eq!((&item.imdb, &item.tmdb, &item.tvdb), (&None, &None, &None));
        }

        assert_eq!(items[7].index_end, None);
        assert_eq!(items[7].imdb.as_deref(), Some("tt0123456"));
    }

    /// spec: docs/specs/jellyfin-source.spec.md#library-pages
    /// spec: docs/specs/identity.spec.md#evidence
    #[test]
    fn edition_and_version_stay_absent_even_with_local_media_sources() {
        let client = session(|_| {
            success(&json!({"Items": [
                {
                    "Id": "film",
                    "Name": "Film",
                    "Type": "Movie",
                    "MediaSourceCount": 2,
                    "MediaSources": [
                        {"Id": "local-src-1", "Name": "Film - 4K Remux"},
                        {"Id": "local-src-2", "Name": "Film - 1080p"}
                    ],
                    "Edition": "Director's Cut",
                    "Version": "Remastered",
                    "ProviderIds": {"Imdb": "tt0123456"}
                }
            ], "TotalRecordCount": 1}))
        });

        let item = &client
            .children(&"movies".parse().unwrap(), None)
            .unwrap()
            .items[0];
        assert_eq!(item.edition, None);
        assert_eq!(item.version, None);
        assert_eq!(item.imdb.as_deref(), Some("tt0123456"));
    }

    /// spec: docs/specs/jellyfin-source.spec.md#library-pages
    /// spec: docs/specs/identity.spec.md#evidence
    #[test]
    fn raw_bytes_duplicate_provider_id_keys_preserve_conflicts_non_strings_and_repeats() {
        /// Raw JSON page exercising exact duplicate keys inside `ProviderIds`.
        const BODY: &[u8] = br#"{"Items":[
            {"Id":"exact-conflict","Name":"Conflict","Type":"Movie","ProviderIds":{"Imdb":"tt0123456","Imdb":"tt7654321","Tmdb":"42","Tmdb":"99","Tvdb":"10","Tvdb":"20"}},
            {"Id":"exact-conflict-aba","Name":"ConflictAba","Type":"Movie","ProviderIds":{"Imdb":"tt0123456","Imdb":"tt7654321","Imdb":"tt0123456","Tmdb":"42"}},
            {"Id":"escaped-duplicate","Name":"Escaped","Type":"Movie","ProviderIds":{"Imdb":"tt0123456","Imd\u0062":"tt7654321"}},
            {"Id":"non-string-then-valid","Name":"BadFirst","Type":"Movie","ProviderIds":{"Imdb":123,"Imdb":"tt0123456","Tmdb":null,"Tmdb":"42","Tvdb":["7"],"Tvdb":"7"}},
            {"Id":"valid-then-non-string","Name":"BadSecond","Type":"Movie","ProviderIds":{"Imdb":"tt0123456","Imdb":null,"Tmdb":"42","Tmdb":{"nested":42},"Tvdb":"7","Tvdb":true}},
            {"Id":"empty-and-valid","Name":"EmptyConflict","Type":"Movie","ProviderIds":{"Imdb":"","Imdb":"tt0123456","Tmdb":"42","Tmdb":""}},
            {"Id":"identical-repeats","Name":"Repeats","Type":"Series","ProviderIds":{"Imdb":"tt0123456","Imdb":"tt0123456","imdb":"tt0123456","Tmdb":"007","Tmdb":"007","Tvdb":"88","Tvdb":"88","TvMaze":"1","TvMaze":"2"}},
            {"Id":"identical-bad-verbatim","Name":"VerbatimRepeat","Type":"Movie","ProviderIds":{"Imdb":"TT0123456","Imdb":"TT0123456"}},
            {"Id":"safe-valid","Name":"Safe Film","Type":"Movie","ProductionYear":2024,"ProviderIds":{"Imdb":"tt1111111","Tmdb":"555","Tvdb":"999"}}
        ],"TotalRecordCount":9}"#;
        let client = session(|_| (StatusCode::OK, BODY.to_vec()));

        let items = client
            .children(&"movies".parse().unwrap(), None)
            .unwrap()
            .items;
        assert_eq!(items.len(), 9);

        assert_eq!(
            (
                items[0].imdb.as_deref(),
                items[0].tmdb.as_deref(),
                items[0].tvdb.as_deref()
            ),
            (Some(""), Some(""), Some(""))
        );
        assert_eq!(
            (
                items[1].imdb.as_deref(),
                items[1].tmdb.as_deref(),
                items[1].tvdb.as_deref()
            ),
            (Some(""), Some("42"), None)
        );
        assert_eq!(items[2].imdb.as_deref(), Some(""));
        for bad in &items[3..5] {
            assert_eq!(
                (
                    bad.imdb.as_deref(),
                    bad.tmdb.as_deref(),
                    bad.tvdb.as_deref()
                ),
                (Some(""), Some(""), Some(""))
            );
        }
        assert_eq!(
            (items[5].imdb.as_deref(), items[5].tmdb.as_deref()),
            (Some(""), Some(""))
        );
        assert_eq!(
            (
                items[6].imdb.as_deref(),
                items[6].tmdb.as_deref(),
                items[6].tvdb.as_deref()
            ),
            (Some("tt0123456"), Some("007"), Some("88"))
        );
        assert_eq!(items[7].imdb.as_deref(), Some("TT0123456"));
        assert_eq!(items[8].id.as_ref(), "safe-valid");
        assert_eq!(items[8].year, Some(2024));
        assert_eq!(
            (
                items[8].imdb.as_deref(),
                items[8].tmdb.as_deref(),
                items[8].tvdb.as_deref()
            ),
            (Some("tt1111111"), Some("555"), Some("999"))
        );

        let resumed = client.resume(None).unwrap().items;
        assert_eq!(resumed[0].imdb.as_deref(), Some(""));
        assert_eq!(resumed[6].imdb.as_deref(), Some("tt0123456"));
    }

    /// spec: docs/specs/jellyfin-source.spec.md#library-pages
    /// spec: docs/specs/identity.spec.md#evidence
    #[test]
    fn raw_bytes_duplicate_item_provider_year_and_type_fields_withhold_ids() {
        /// Raw JSON page exercising duplicate `ProviderIds`, `ProductionYear` and `Type` keys.
        const BODY: &[u8] = br#"{"Items":[
            {"Id":"dup-provider-conflict","Name":"DupObjConflict","Type":"Movie","ProviderIds":{"Imdb":"tt0123456"},"ProviderIds":{"Imdb":"tt7654321"}},
            {"Id":"dup-provider-partial","Name":"DupObjPartial","Type":"Movie","ProviderIds":{"Imdb":"tt0123456"},"ProviderIds":{"Tmdb":"42"}},
            {"Id":"dup-provider-non-object","Name":"DupObjArray","Type":"Movie","ProviderIds":["tt0123456"],"ProviderIds":{"Imdb":"tt0123456"}},
            {"Id":"dup-provider-null","Name":"DupObjNull","Type":"Movie","ProviderIds":null,"ProviderIds":{"Imdb":"tt0123456"}},
            {"Id":"dup-provider-identical","Name":"DupObjSame","Type":"Movie","ProviderIds":{"Imdb":"tt0123456"},"ProviderIds":{"Imdb":"tt0123456"}},
            {"Id":"dup-year-conflict","Name":"DupYearConflict","Type":"Movie","ProductionYear":2020,"ProductionYear":2024,"ProviderIds":{"Imdb":"tt0123456"}},
            {"Id":"dup-year-bad-first","Name":"DupYearBadFirst","Type":"Movie","ProductionYear":"2020","ProductionYear":2024,"ProviderIds":{"Imdb":"tt0123456"}},
            {"Id":"dup-year-null-first","Name":"DupYearNullFirst","Type":"Movie","ProductionYear":null,"ProductionYear":2024,"ProviderIds":{"Imdb":"tt0123456"}},
            {"Id":"dup-year-zero-second","Name":"DupYearZeroSecond","Type":"Movie","ProductionYear":2024,"ProductionYear":0,"ProviderIds":{"Imdb":"tt0123456"}},
            {"Id":"dup-year-identical","Name":"DupYearSame","Type":"Movie","ProductionYear":2024,"ProductionYear":2024,"ProviderIds":{"Imdb":"tt0123456"}},
            {"Id":"dup-type-conflict","Name":"DupTypeConflict","Type":"Series","Type":"Movie","ProviderIds":{"Imdb":"tt0123456"}},
            {"Id":"dup-type-identical","Name":"DupTypeSame","Type":"Movie","Type":"Movie","ProviderIds":{"Imdb":"tt0123456"}}
        ],"TotalRecordCount":12}"#;
        let client = session(|_| (StatusCode::OK, BODY.to_vec()));

        let items = client
            .children(&"lib".parse().unwrap(), None)
            .unwrap()
            .items;
        assert_eq!(items.len(), 12);

        for withheld in &items[0..4] {
            assert_eq!(
                (&withheld.imdb, &withheld.tmdb, &withheld.tvdb),
                (&None, &None, &None)
            );
        }
        assert_eq!(items[4].imdb.as_deref(), Some("tt0123456"));

        for bad_year in &items[5..9] {
            assert_eq!(bad_year.year, None);
            assert_eq!(
                (&bad_year.imdb, &bad_year.tmdb, &bad_year.tvdb),
                (&None, &None, &None)
            );
        }
        assert_eq!(items[9].year, Some(2024));
        assert_eq!(items[9].imdb.as_deref(), Some("tt0123456"));

        assert_eq!(items[10].kind, Kind::Other);
        assert_eq!(
            (&items[10].imdb, &items[10].tmdb, &items[10].tvdb),
            (&None, &None, &None)
        );
        assert_eq!(items[11].kind, Kind::Movie);
        assert_eq!(items[11].imdb.as_deref(), Some("tt0123456"));
    }

    /// spec: docs/specs/jellyfin-source.spec.md#library-pages
    /// spec: docs/specs/identity.spec.md#evidence
    #[test]
    fn raw_bytes_duplicate_episode_fields_and_unrenderable_rows_preserve_valid_siblings() {
        /// Raw JSON page exercising duplicate episode coordinates, conflicting `Id` and non-object rows.
        const BODY: &[u8] = br#"{"Items":[
            {"Id":"dup-ep-season","Name":"DupEpSeason","Type":"Episode","ParentIndexNumber":1,"ParentIndexNumber":2,"IndexNumber":1,"ProviderIds":{"Tvdb":"101"}},
            {"Id":"dup-ep-index","Name":"DupEpIndex","Type":"Episode","ParentIndexNumber":1,"IndexNumber":1,"IndexNumber":2,"ProviderIds":{"Tvdb":"102"}},
            {"Id":"dup-ep-end-conflict","Name":"DupEpEnd","Type":"Episode","ParentIndexNumber":1,"IndexNumber":1,"IndexNumberEnd":2,"IndexNumberEnd":3,"ProviderIds":{"Tvdb":"103"}},
            {"Id":"dup-ep-end-bad-first","Name":"DupEpEndBad","Type":"Episode","ParentIndexNumber":1,"IndexNumber":1,"IndexNumberEnd":"2","IndexNumberEnd":3,"ProviderIds":{"Tvdb":"104"}},
            {"Id":"dup-ep-identical","Name":"DupEpSame","Type":"Episode","ParentIndexNumber":1,"ParentIndexNumber":1,"IndexNumber":2,"IndexNumber":2,"IndexNumberEnd":3,"IndexNumberEnd":3,"ProviderIds":{"Tvdb":"105"}},
            {"Id":"first-id","Id":"second-id","Name":"DroppedConflictingId","Type":"Movie","ProviderIds":{"Imdb":"tt0123456"}},
            null,
            42,
            ["nested"],
            {"Id":"safe-tail","Name":"Valid Tail","Type":"Movie","Overview":"Synopsis","ProductionYear":2023,"RunTimeTicks":100000000,"UserData":{"PlaybackPositionTicks":25000000},"ImageTags":{"Primary":"tag1"},"ProviderIds":{"Imdb":"tt9999999"}}
        ],"TotalRecordCount":15}"#;
        let client = session(|_| (StatusCode::OK, BODY.to_vec()));

        let page = client.children(&"show".parse().unwrap(), None).unwrap();
        // 10 raw elements total, 4 dropped (conflicting Id + 3 non-objects), 6 valid rows kept.
        assert_eq!(page.items.len(), 6);
        assert!(page.next.is_some());

        assert_eq!(
            (page.items[0].parent_index, page.items[0].tvdb.as_deref()),
            (None, None)
        );
        assert_eq!(
            (page.items[1].index, page.items[1].tvdb.as_deref()),
            (None, None)
        );
        assert_eq!(
            (page.items[2].index_end, page.items[2].tvdb.as_deref()),
            (None, None)
        );
        assert_eq!(
            (page.items[3].index_end, page.items[3].tvdb.as_deref()),
            (None, None)
        );
        assert_eq!(
            (
                page.items[4].parent_index,
                page.items[4].index,
                page.items[4].index_end,
                page.items[4].tvdb.as_deref(),
            ),
            (Some(1), Some(2), Some(3), Some("105"))
        );

        let tail = &page.items[5];
        assert_eq!(tail.id.as_ref(), "safe-tail");
        assert_eq!(tail.title, "Valid Tail");
        assert_eq!(tail.overview.as_deref(), Some("Synopsis"));
        assert_eq!(tail.year, Some(2023));
        assert_eq!(tail.duration, Some(Duration::from_secs(10)));
        assert_eq!(tail.position, Some(Duration::from_millis(2500)));
        assert_eq!(
            tail.artwork.as_deref(),
            Some("https://media.invalid/jellyfin/Items/safe-tail/Images/Primary?tag=tag1")
        );
        assert_eq!(tail.imdb.as_deref(), Some("tt9999999"));
    }

    /// Assert common `/jellyfin/Items` auth, path, paging and extra query params.
    fn assert_items_query(request: &reqwest::blocking::Request, extra: &[(&str, &str)]) {
        assert_eq!(request.method(), Method::GET);
        assert_eq!(request.url().path(), "/jellyfin/Items");
        assert!(request.headers()[AUTHORIZATION].is_sensitive());
        let header = request.headers()[AUTHORIZATION].to_str().unwrap();
        assert!(header.contains(r#"DeviceId="tv""#));
        assert!(header.ends_with(r#"Token="private-token""#));
        assert!(!request.url().as_str().contains("private-token"));
        let params = request
            .url()
            .query_pairs()
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect::<std::collections::BTreeMap<_, _>>();
        let mut expected = std::collections::BTreeMap::from([
            ("EnableUserData".to_owned(), "true".to_owned()),
            (
                "Fields".to_owned(),
                "Overview,ChildCount,ProviderIds".to_owned(),
            ),
            ("Limit".to_owned(), "50".to_owned()),
            ("Recursive".to_owned(), "true".to_owned()),
            ("SortOrder".to_owned(), "Descending".to_owned()),
            ("StartIndex".to_owned(), "0".to_owned()),
            ("UserId".to_owned(), "user".to_owned()),
        ]);
        for &(key, value) in extra {
            let _ = expected.insert(key.to_owned(), value.to_owned());
        }
        assert_eq!(params, expected);
    }

    /// spec: docs/specs/jellyfin-source.spec.md#discovery-collections
    /// spec: docs/specs/jellyfin-source.spec.md#library-pages
    #[test]
    fn discovery_collections_build_exact_queries_with_sensitive_header_and_keep_recent_intact() {
        let recent_client = session(|request| {
            assert_items_query(
                request,
                &[
                    ("IncludeItemTypes", "Movie,Episode,Video,MusicVideo,Audio"),
                    ("SortBy", "DateCreated"),
                ],
            );
            success(&json!({
                "Items": [{"Id": "mix1", "Name": "Clip", "Type": "Video"}],
                "TotalRecordCount": 1
            }))
        });
        assert_eq!(
            recent_client.recent(None).unwrap().items[0].id.as_ref(),
            "mix1"
        );

        let recent_video_client = session(|request| {
            assert_items_query(
                request,
                &[
                    ("ExcludeLocationTypes", "Virtual"),
                    ("IncludeItemTypes", "Movie,Episode"),
                    ("SortBy", "DateCreated"),
                ],
            );
            success(&json!({
                "Items": [{"Id": "film1", "Name": "Film", "Type": "Movie"}],
                "TotalRecordCount": 1
            }))
        });
        assert_eq!(
            recent_video_client.recent_video(None).unwrap().items[0]
                .id
                .as_ref(),
            "film1"
        );

        let watched_client = session(|request| {
            assert_items_query(
                request,
                &[
                    ("ExcludeLocationTypes", "Virtual"),
                    ("Filters", "IsPlayed"),
                    ("IncludeItemTypes", "Movie,Episode"),
                    ("SortBy", "DatePlayed"),
                ],
            );
            success(&json!({
                "Items": [{"Id": "ep1", "Name": "Pilot", "Type": "Episode", "UserData": {"Played": true}}],
                "TotalRecordCount": 1
            }))
        });
        assert_eq!(
            watched_client.watched(None).unwrap().items[0].id.as_ref(),
            "ep1"
        );

        let music_client = session(|request| {
            assert_items_query(
                request,
                &[
                    ("ExcludeLocationTypes", "Virtual"),
                    ("IncludeItemTypes", "Audio"),
                    ("SortBy", "DateCreated"),
                ],
            );
            success(&json!({
                "Items": [{"Id": "track1", "Name": "Song", "Type": "Audio"}],
                "TotalRecordCount": 1
            }))
        });
        assert_eq!(
            music_client.music(None).unwrap().items[0].id.as_ref(),
            "track1"
        );
    }

    /// spec: docs/specs/jellyfin-source.spec.md#discovery-collections
    /// spec: docs/specs/identity.spec.md#evidence
    #[test]
    fn recent_video_filters_unplayable_and_non_video_rows_while_advancing_cursor_and_preserving_identity()
     {
        /// Raw page 0 containing only rows that `recent_video` must drop.
        const PAGE_ZERO: &[u8] = br#"{"Items":[
            {"Id":"song","Name":"Track","Type":"Audio"},
            {"Id":"show","Name":"Series","Type":"Series"},
            {"Id":"clip","Name":"HomeVideo","Type":"Video"},
            {"Id":"missing-ep","Name":"Unaired","Type":"Episode","LocationType":"Virtual"},
            {"Id":"offline-film","Name":"Offline","Type":"Movie","LocationType":"Offline"},
            {"Id":"unknown-loc","Name":"Weird","Type":"Movie","LocationType":"Unknown"},
            {"Id":"dup-loc","Name":"ConflictLoc","Type":"Movie","LocationType":"Virtual","LocationType":"FileSystem"},
            {"Id":"disc-stub","Name":"Disc","Type":"Movie","IsPlaceHolder":true},
            {"Id":"bad-stub","Name":"BadStub","Type":"Movie","IsPlaceHolder":"false"},
            {"Id":"dup-stub","Name":"DupStub","Type":"Movie","IsPlaceHolder":true,"IsPlaceHolder":false}
        ],"TotalRecordCount":12,"StartIndex":0}"#;

        /// Raw page 1 starting at raw offset 10 with playable movie and episode rows.
        const PAGE_ONE: &[u8] = br#"{"Items":[
            {
                "Id":"ep-two",
                "Name":"Two Parter",
                "Type":"Episode",
                "LocationType":"FileSystem",
                "IsPlaceHolder":false,
                "SeriesName":"Show",
                "ParentIndexNumber":2,
                "IndexNumber":4,
                "IndexNumberEnd":5,
                "RunTimeTicks":27000000000,
                "UserData":{"PlaybackPositionTicks":600000000,"Played":false},
                "ImageTags":{"Primary":"ep&tag"},
                "ProviderIds":{"Imdb":"tt0123456","Tvdb":"777"}
            },
            {
                "Id":"remote-film",
                "Name":"Remote Film",
                "Type":"Movie",
                "LocationType":"Remote",
                "ProductionYear":2025,
                "ProviderIds":{"Tmdb":"42"}
            }
        ],"TotalRecordCount":12,"StartIndex":10}"#;

        let client = session(|request| {
            let params = request
                .url()
                .query_pairs()
                .collect::<std::collections::BTreeMap<_, _>>();
            match params["StartIndex"].as_ref() {
                "0" => (StatusCode::OK, PAGE_ZERO.to_vec()),
                "10" => (StatusCode::OK, PAGE_ONE.to_vec()),
                _ => panic!("Unexpected StartIndex: {}", params["StartIndex"]),
            }
        });

        let first = client.recent_video(None).unwrap();
        assert_eq!(first.items, []);
        assert!(first.next.is_some());

        let second = client.recent_video(first.next).unwrap();
        assert_eq!(second.next, None);
        assert_eq!(second.items.len(), 2);

        let ep = &second.items[0];
        assert_eq!(ep.id.as_ref(), "ep-two");
        assert_eq!(ep.kind, Kind::Episode);
        assert_eq!(ep.series.as_deref(), Some("Show"));
        assert_eq!(
            (ep.parent_index, ep.index, ep.index_end),
            (Some(2), Some(4), Some(5))
        );
        assert_eq!(ep.imdb.as_deref(), Some("tt0123456"));
        assert_eq!(ep.tvdb.as_deref(), Some("777"));
        assert_eq!(ep.edition, None);
        assert_eq!(ep.version, None);
        assert_eq!(ep.duration, Some(Duration::from_mins(45)));
        assert_eq!(ep.position, Some(Duration::from_mins(1)));
        assert_eq!(
            ep.artwork.as_deref(),
            Some("https://media.invalid/jellyfin/Items/ep-two/Images/Primary?tag=ep%26tag")
        );

        let film = &second.items[1];
        assert_eq!(film.id.as_ref(), "remote-film");
        assert_eq!(film.kind, Kind::Movie);
        assert_eq!(film.year, Some(2025));
        assert_eq!(film.tmdb.as_deref(), Some("42"));
    }

    /// spec: docs/specs/jellyfin-source.spec.md#discovery-collections
    /// spec: docs/specs/identity.spec.md#evidence
    #[test]
    fn watched_requires_unambiguous_played_video_rows_and_preserves_identity_and_paging() {
        /// Raw page 0 mixing valid watched videos, unplayed rows, duplicate conflicts, and non-videos.
        const PAGE_ZERO: &[u8] = br#"{"Items":[
            {"Id":"film-played","Name":"Watched Film","Type":"Movie","ProductionYear":2024,"ProviderIds":{"Imdb":"tt1111111","Tmdb":"42"},"UserData":{"Played":true,"PlaybackPositionTicks":0}},
            {"Id":"ep-repeat-user-data","Name":"Watched Ep","Type":"Episode","ParentIndexNumber":1,"IndexNumber":2,"IndexNumberEnd":3,"ProviderIds":{"Tvdb":"88"},"UserData":{"Played":true},"UserData":{"Played":true}},
            {"Id":"film-unplayed","Name":"Unplayed","Type":"Movie","UserData":{"Played":false}},
            {"Id":"film-no-userdata","Name":"NoData","Type":"Movie"},
            {"Id":"film-no-played","Name":"NoPlayed","Type":"Movie","UserData":{"PlaybackPositionTicks":50000000}},
            {"Id":"dup-played-inner","Name":"ConflictInner","Type":"Movie","UserData":{"Played":false,"Played":true}},
            {"Id":"dup-played-outer","Name":"ConflictOuter","Type":"Movie","UserData":{"Played":true},"UserData":{"Played":false}},
            {"Id":"dup-null-userdata","Name":"NullThenTrue","Type":"Movie","UserData":null,"UserData":{"Played":true}},
            {"Id":"bad-played-str","Name":"StrPlayed","Type":"Movie","UserData":{"Played":"true"}},
            {"Id":"bad-userdata-arr","Name":"ArrData","Type":"Movie","UserData":[]},
            {"Id":"played-audio","Name":"Song","Type":"Audio","UserData":{"Played":true}},
            {"Id":"played-series","Name":"Show","Type":"Series","UserData":{"Played":true}},
            {"Id":"played-virtual","Name":"VirtualEp","Type":"Episode","LocationType":"Virtual","UserData":{"Played":true}},
            {"Id":"played-stub","Name":"StubFilm","Type":"Movie","IsPlaceHolder":true,"UserData":{"Played":true}},
            {"Id":"played-conflict-id","Name":"ConflictId","Type":"Movie","ProviderIds":{"Imdb":"tt1111111","Imdb":"tt2222222","Tmdb":"99"},"UserData":{"Played":true}}
        ],"TotalRecordCount":20,"StartIndex":0}"#;

        let client = session(|request| {
            let params = request
                .url()
                .query_pairs()
                .collect::<std::collections::BTreeMap<_, _>>();
            match params["StartIndex"].as_ref() {
                "0" => (StatusCode::OK, PAGE_ZERO.to_vec()),
                "15" => success(&json!({"Items": [], "TotalRecordCount": 20, "StartIndex": 15})),
                _ => panic!("Unexpected StartIndex: {}", params["StartIndex"]),
            }
        });

        let first = client.watched(None).unwrap();
        assert_eq!(first.items.len(), 3);
        assert!(first.next.is_some());

        assert_eq!(first.items[0].id.as_ref(), "film-played");
        assert_eq!(first.items[0].kind, Kind::Movie);
        assert_eq!(first.items[0].year, Some(2024));
        assert_eq!(first.items[0].imdb.as_deref(), Some("tt1111111"));
        assert_eq!(first.items[0].tmdb.as_deref(), Some("42"));
        assert_eq!(first.items[0].position, None);

        assert_eq!(first.items[1].id.as_ref(), "ep-repeat-user-data");
        assert_eq!(first.items[1].kind, Kind::Episode);
        assert_eq!(first.items[1].index_end, Some(3));
        assert_eq!(first.items[1].tvdb.as_deref(), Some("88"));

        assert_eq!(first.items[2].id.as_ref(), "played-conflict-id");
        assert_eq!(first.items[2].imdb.as_deref(), Some(""));
        assert_eq!(first.items[2].tmdb.as_deref(), Some("99"));

        let empty = client.watched(first.next).unwrap();
        assert_eq!(empty.items, []);
        assert_eq!(empty.next, None);
    }

    /// spec: docs/specs/jellyfin-source.spec.md#discovery-collections
    #[test]
    fn music_keeps_only_playable_audio_with_same_origin_album_artwork_and_no_external_ids() {
        let client = session(|request| {
            let params = request
                .url()
                .query_pairs()
                .collect::<std::collections::BTreeMap<_, _>>();
            match params["StartIndex"].as_ref() {
                "0" => success(&json!({
                    "Items": [
                        {
                            "Id": "track-own-art",
                            "Name": "Track One",
                            "Type": "Audio",
                            "Album": "Album A",
                            "Artists": ["Artist A", "Guest"],
                            "ParentIndexNumber": 1,
                            "IndexNumber": 3,
                            "IndexNumberEnd": 4,
                            "RunTimeTicks": 1_800_000_000_u64,
                            "UserData": {"PlaybackPositionTicks": 150_000_000_u64},
                            "ImageTags": {"Primary": "own&tag"},
                            "ProviderIds": {"Imdb": "tt0123456", "Tmdb": "12", "Tvdb": "34"}
                        },
                        {
                            "Id": "track-album-art",
                            "Name": "Track Two",
                            "Type": "Audio",
                            "AlbumId": "album1",
                            "AlbumPrimaryImageTag": "alb&tag"
                        },
                        {
                            "Id": "track-bad-album-id",
                            "Name": "Track Three",
                            "Type": "Audio",
                            "AlbumId": "../private",
                            "AlbumPrimaryImageTag": "secret"
                        },
                        {"Id": "film-noise", "Name": "Film", "Type": "Movie"},
                        {"Id": "album-noise", "Name": "Album", "Type": "MusicAlbum"},
                        {"Id": "virtual-track", "Name": "Missing", "Type": "Audio", "LocationType": "Virtual"},
                        {"Id": "stub-track", "Name": "Stub", "Type": "Audio", "IsPlaceHolder": true}
                    ],
                    "TotalRecordCount": 8,
                    "StartIndex": 0
                })),
                "7" => success(&json!({
                    "Items": [{"Id": "track-tail", "Name": "Tail", "Type": "Audio"}],
                    "TotalRecordCount": 8,
                    "StartIndex": 7
                })),
                _ => panic!("Unexpected StartIndex: {}", params["StartIndex"]),
            }
        });

        let first = client.music(None).unwrap();
        assert_eq!(first.items.len(), 3);
        assert!(first.next.is_some());

        let t1 = &first.items[0];
        assert_eq!(t1.id.as_ref(), "track-own-art");
        assert_eq!(t1.kind, Kind::Audio);
        assert_eq!(t1.album.as_deref(), Some("Album A"));
        assert_eq!(t1.artists, ["Artist A", "Guest"]);
        assert_eq!(
            (t1.parent_index, t1.index, t1.index_end),
            (Some(1), Some(3), None)
        );
        assert_eq!(t1.duration, Some(Duration::from_mins(3)));
        assert_eq!(t1.position, Some(Duration::from_secs(15)));
        assert_eq!((&t1.imdb, &t1.tmdb, &t1.tvdb), (&None, &None, &None));
        assert_eq!(
            t1.artwork.as_deref(),
            Some("https://media.invalid/jellyfin/Items/track-own-art/Images/Primary?tag=own%26tag")
        );

        let t2 = &first.items[1];
        assert_eq!(
            t2.artwork.as_deref(),
            Some("https://media.invalid/jellyfin/Items/album1/Images/Primary?tag=alb%26tag")
        );

        let t3 = &first.items[2];
        assert_eq!(t3.artwork, None);

        let second = client.music(first.next).unwrap();
        assert_eq!(second.next, None);
        assert_eq!(second.items.len(), 1);
        assert_eq!(second.items[0].id.as_ref(), "track-tail");
    }

    /// spec: docs/specs/jellyfin-source.spec.md#discovery-collections
    /// spec: docs/specs/jellyfin-source.spec.md#session
    #[test]
    fn discovery_collections_enforce_paging_bounds_and_safe_error_classification() {
        let mismatched =
            session(|_| success(&json!({"Items": [], "TotalRecordCount": 1, "StartIndex": 1})));
        assert_eq!(mismatched.recent_video(None), Err(Error::InvalidResponse));
        assert_eq!(mismatched.watched(None), Err(Error::InvalidResponse));
        assert_eq!(mismatched.music(None), Err(Error::InvalidResponse));

        let too_many = session(|_| {
            let items: Vec<Value> = (0..51)
                .map(|i| json!({"Id": format!("id{i}"), "Name": "Item", "Type": "Movie"}))
                .collect();
            success(&json!({"Items": items, "TotalRecordCount": 51, "StartIndex": 0}))
        });
        assert_eq!(too_many.recent_video(None), Err(Error::InvalidResponse));
        assert_eq!(too_many.watched(None), Err(Error::InvalidResponse));
        assert_eq!(too_many.music(None), Err(Error::InvalidResponse));

        let denied = session(|_| (StatusCode::UNAUTHORIZED, b"secret-token".to_vec()));
        for result in [
            denied.recent_video(None),
            denied.watched(None),
            denied.music(None),
        ] {
            let err = result.unwrap_err();
            assert_eq!(err, Error::Unauthorized);
            assert!(!format!("{err:?}{err}").contains("secret"));
        }

        let redirected = session(|_| (StatusCode::FOUND, b"https://evil.invalid".to_vec()));
        assert_eq!(redirected.recent_video(None), Err(Error::Http(302)));
        assert_eq!(redirected.watched(None), Err(Error::Http(302)));
        assert_eq!(redirected.music(None), Err(Error::Http(302)));

        let oversized = session(|_| {
            let mut bytes = br#"{"Items":[],"TotalRecordCount":0}"#.to_vec();
            bytes.resize(usize::try_from(MAX_BODY + 1).unwrap(), b' ');
            (StatusCode::OK, bytes)
        });
        assert_eq!(oversized.recent_video(None), Err(Error::InvalidResponse));
        assert_eq!(oversized.watched(None), Err(Error::InvalidResponse));
        assert_eq!(oversized.music(None), Err(Error::InvalidResponse));
    }
}
