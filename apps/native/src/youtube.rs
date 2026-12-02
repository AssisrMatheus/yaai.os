//! Wire the configured `YouTube` adapter to the screen's worker.
//! spec: docs/specs/gpui-adapter.spec.md#rules

use crate::device_store::DeviceStore;
use yaai_ui_gpui::{YouTubeReply as Reply, YouTubeRequest as Request, YouTubeVideo};
use yaai_youtube_source::{AccessToken, DeviceCode, PollOutcome, SourceError, YouTubeClient};

/// OAuth credentials and tokens remain on the worker side of the screen boundary.
pub(super) fn worker(
    player: yaai_ui_gpui::YouTubePlayer,
) -> impl FnMut(Request, &std::sync::atomic::AtomicBool) -> Reply + Send {
    let client = std::env::var("YAAI_YOUTUBE_CLIENT_ID")
        .ok()
        .zip(std::env::var("YAAI_YOUTUBE_CLIENT_SECRET").ok())
        .and_then(|(id, secret)| YouTubeClient::new(id, secret).ok());
    let mut device: Option<DeviceCode> = None;
    let mut token: Option<Session> = None;
    let mut store: Option<DeviceStore> = None;
    move |request, cancelled| {
        let Some(client) = &client else {
            return Reply::Configuration;
        };
        if store.is_none() {
            store = DeviceStore::open().ok();
        }
        let Some(store) = store.as_mut() else {
            return Reply::Failed;
        };
        let id = client.client_id();
        match request {
            Request::Restore => {
                if let Some(session) = token.as_mut() {
                    return session.authorize(store, id);
                }
                let credential = match store.load(id) {
                    Ok(Some(value)) => value,
                    Ok(None) => return Reply::SignedOut,
                    Err(_) => return Reply::Failed,
                };
                match client.restore(&credential) {
                    Ok(session) => authorize(&mut token, store, id, session),
                    Err(SourceError::Revoked) => forget(store, id),
                    Err(_) => Reply::Failed,
                }
            }
            Request::SignOut => {
                if store.clear(id).is_err() {
                    return Reply::Failed;
                }
                device = None;
                token = None;
                Reply::SignedOut
            }
            Request::SignIn => {
                token = None;
                device = client.start_sign_in().ok();
                device.as_ref().map_or(Reply::Failed, |code| Reply::Code {
                    url: code.verification_url.clone(),
                    code: code.user_code.clone(),
                    interval: code.interval,
                    expires_in: code.expires_in,
                })
            }
            Request::Poll => {
                if let Some(session) = token.as_mut() {
                    return session.authorize(store, id);
                }
                match device
                    .as_ref()
                    .and_then(|code| client.poll_sign_in(code).ok())
                {
                    Some(PollOutcome::Pending) => Reply::Pending,
                    Some(PollOutcome::SlowDown) => Reply::SlowDown,
                    Some(PollOutcome::Denied) => Reply::Denied,
                    Some(PollOutcome::Expired) => Reply::Expired,
                    Some(PollOutcome::Authorized(session)) => {
                        device = None;
                        authorize(&mut token, store, id, session)
                    }
                    None => Reply::Failed,
                }
            }
            Request::Page(cursor) => {
                let Some(session) = token.as_mut() else {
                    return Reply::Expired;
                };
                page(client, store, session, cursor.as_deref())
            }
            Request::Play(url) => {
                if !token.as_ref().is_some_and(|session| session.persisted) {
                    return Reply::Expired;
                }
                match crate::playback::play(&url, cancelled, &player) {
                    Ok(()) | Err(crate::playback::PlaybackError::Cancelled) => Reply::Played,
                    Err(_) => Reply::PlaybackFailed,
                }
            }
        }
    }
}

/// Retry an expired access token once before returning the session to sign-in.
fn page(
    client: &YouTubeClient,
    store: &mut DeviceStore,
    session: &mut Session,
    cursor: Option<&str>,
) -> Reply {
    if !session.ensure_saved(store, client.client_id()) {
        return Reply::SaveFailed;
    }
    let mut result = client.liked_videos(&session.token, cursor);
    if matches!(result, Err(SourceError::Unauthorized)) {
        let fresh = match client.refresh(&session.token) {
            Ok(fresh) => fresh,
            Err(SourceError::Revoked | SourceError::NoRefreshToken) => {
                return forget(store, client.client_id());
            }
            Err(_) => return Reply::Failed,
        };
        *session = Session::new(fresh);
        if !session.ensure_saved(store, client.client_id()) {
            return Reply::SaveFailed;
        }
        result = client.liked_videos(&session.token, cursor);
    }
    match result {
        Ok(page) => Reply::Page {
            videos: page
                .videos
                .into_iter()
                .map(|video| YouTubeVideo {
                    title: video.title,
                    thumbnail_url: video.thumbnail_url,
                    watch_url: video.watch_url,
                })
                .collect(),
            next: page.next_page_token,
        },
        Err(_) => Reply::Failed,
    }
}

/// Worker-only session; a newly issued credential must be saved before use.
struct Session {
    /// Provider-issued access and refresh credentials.
    token: AccessToken,
    /// Whether the newest refresh credential is durable.
    persisted: bool,
}

impl Session {
    /// Keep a newly issued credential pending its durable write.
    fn new(token: AccessToken) -> Self {
        Self {
            token,
            persisted: false,
        }
    }

    /// Retry a failed save without requesting a second grant.
    fn ensure_saved(&mut self, store: &mut DeviceStore, id: &str) -> bool {
        if !self.persisted {
            self.persisted = self
                .token
                .refresh_credential()
                .is_some_and(|credential| store.save(id, credential).is_ok());
        }
        self.persisted
    }

    /// Report success only after the persistent write commits.
    fn authorize(&mut self, store: &mut DeviceStore, id: &str) -> Reply {
        if self.ensure_saved(store, id) {
            Reply::Authorized
        } else {
            Reply::SaveFailed
        }
    }
}

/// Hold a received session even when its first storage attempt fails.
fn authorize(
    token: &mut Option<Session>,
    store: &mut DeviceStore,
    id: &str,
    fresh: AccessToken,
) -> Reply {
    if fresh.refresh_credential().is_none() {
        return Reply::Expired;
    }
    token.insert(Session::new(fresh)).authorize(store, id)
}

/// Remove a definitively revoked session, retaining a retry on storage failure.
fn forget(store: &mut DeviceStore, id: &str) -> Reply {
    if store.clear(id).is_ok() {
        Reply::Expired
    } else {
        Reply::Failed
    }
}
