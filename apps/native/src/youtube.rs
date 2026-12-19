//! Wire the configured `YouTube` adapter to the screen's worker.
//! spec: docs/specs/gpui-adapter.spec.md#rules
//! spec: docs/specs/youtube-source.spec.md#device-authorization

use crate::device_store::{DeviceStore, StoredYouTubeClient, YouTubeClientKind};
use std::{
    sync::atomic::{AtomicBool, Ordering},
    time::Instant,
};
use yaai_ui_gpui as ui;
use yaai_ui_gpui::{YouTubeReply as Reply, YouTubeRequest as Request, YouTubeVideo};
use yaai_youtube_source as source;
use yaai_youtube_source::{
    AccessToken, CachedTvRegistration, DeviceCode, PollOutcome, SourceError, TvOAuthCache,
    YouTubeClient,
};

/// Sample monotonic time at the desktop worker boundary for TV credential cache expiry.
#[expect(
    clippy::disallowed_methods,
    reason = "BP-RUST-075: desktop worker samples cache age at the boundary"
)]
fn worker_time() -> Instant {
    Instant::now()
}

/// Configured desktop OAuth client source.
/// spec: docs/specs/youtube-source.spec.md#device-authorization
enum ClientSource {
    /// Explicit environment override supplied by the operator.
    Explicit(YouTubeClient),
    /// Partial or malformed environment override; fail closed without falling back.
    Invalid,
    /// Runtime discovery from `YouTube`'s TV web app, cached in memory and local SQLite.
    Discovered(TvOAuthCache),
}

impl ClientSource {
    /// Resolve desktop OAuth configuration from process environment variables.
    fn from_env() -> Self {
        Self::from_values(
            std::env::var("YAAI_YOUTUBE_CLIENT_ID").ok(),
            std::env::var("YAAI_YOUTUBE_CLIENT_SECRET").ok(),
        )
    }

    /// Classify explicit credentials, partial failures and absent configuration.
    fn from_values(id: Option<String>, secret: Option<String>) -> Self {
        let id = id.filter(|value| !value.is_empty());
        let secret = secret.filter(|value| !value.is_empty());
        match (id, secret) {
            (None, None) => Self::Discovered(TvOAuthCache::new()),
            (Some(id), Some(secret)) => {
                YouTubeClient::new(id, secret).map_or(Self::Invalid, Self::Explicit)
            }
            (Some(_), None) | (None, Some(_)) => Self::Invalid,
        }
    }

    /// Return the active client, following `SmartTube` TV discovery with SQLite caching
    /// and persisted custom fallback when no environment override is configured.
    fn resolve(&mut self, store: &mut DeviceStore) -> Result<YouTubeClient, SourceError> {
        match self {
            Self::Explicit(client) => Ok(client.clone()),
            Self::Invalid => Err(SourceError::MissingConfiguration),
            Self::Discovered(cache) => {
                let now = worker_time();
                let cached_tv = store
                    .load_youtube_client(YouTubeClientKind::Tv)
                    .ok()
                    .flatten()
                    .and_then(|row| {
                        CachedTvRegistration::new(
                            row.client_id,
                            row.client_secret,
                            row.script_url.as_deref()?,
                        )
                        .ok()
                    });
                let mut fresh_tv: Option<CachedTvRegistration> = None;
                match cache.get_with(now, || {
                    let discovered = YouTubeClient::discover_tv_cached(cached_tv.as_ref())?;
                    let client = discovered.to_client()?;
                    fresh_tv = Some(discovered);
                    Ok(client)
                }) {
                    Ok(client) => {
                        if let Some(discovered) = fresh_tv
                            && cached_tv.as_ref() != Some(&discovered)
                        {
                            let _ = store.save_youtube_client(
                                YouTubeClientKind::Tv,
                                &StoredYouTubeClient {
                                    client_id: discovered.client_id().to_owned(),
                                    client_secret: discovered.client_secret().to_owned(),
                                    script_url: Some(discovered.script_url().to_owned()),
                                },
                            );
                        }
                        Ok(client)
                    }
                    Err(error) => {
                        if let Some(saved) = cached_tv
                            && let Ok(client) = saved.to_client()
                            && !cache.is_rejected(&client)
                        {
                            cache.seed(client.clone(), now);
                            return Ok(client);
                        }
                        if TvOAuthCache::is_transient_outage(error) {
                            return Err(error);
                        }
                        if let Some(custom) = store
                            .load_youtube_client(YouTubeClientKind::Custom)
                            .ok()
                            .flatten()
                            && let Ok(client) =
                                YouTubeClient::new(custom.client_id, custom.client_secret)
                        {
                            return Ok(client);
                        }
                        Err(error)
                    }
                }
            }
        }
    }

    /// Re-discover rotated `YouTube` TV credentials after a client-credential rejection.
    fn refresh_after_rejection(
        &mut self,
        store: &mut DeviceStore,
        rejected: &YouTubeClient,
    ) -> Result<YouTubeClient, SourceError> {
        match self {
            Self::Discovered(cache) => {
                let mut fresh_tv: Option<CachedTvRegistration> = None;
                let result = cache.refresh_after_rejection_with(worker_time(), rejected, || {
                    let discovered = YouTubeClient::discover_tv_cached(None)?;
                    let client = discovered.to_client()?;
                    fresh_tv = Some(discovered);
                    Ok(client)
                });
                match result {
                    Ok(client) => {
                        if let Some(discovered) = fresh_tv {
                            let _ = store.save_youtube_client(
                                YouTubeClientKind::Tv,
                                &StoredYouTubeClient {
                                    client_id: discovered.client_id().to_owned(),
                                    client_secret: discovered.client_secret().to_owned(),
                                    script_url: Some(discovered.script_url().to_owned()),
                                },
                            );
                        }
                        Ok(client)
                    }
                    Err(error) if TvOAuthCache::is_transient_outage(error) => Err(error),
                    Err(error) => {
                        let _ = store.clear_youtube_client(YouTubeClientKind::Tv);
                        if let Some(custom) = store
                            .load_youtube_client(YouTubeClientKind::Custom)
                            .ok()
                            .flatten()
                            && let Ok(client) =
                                YouTubeClient::new(custom.client_id, custom.client_secret)
                        {
                            return Ok(client);
                        }
                        Err(error)
                    }
                }
            }
            Self::Explicit(_) | Self::Invalid => Err(SourceError::Unauthorized),
        }
    }

    /// Start device sign-in, re-discovering rotated `YouTube` TV credentials at most once.
    fn start_sign_in(
        &mut self,
        store: &mut DeviceStore,
        client: &mut YouTubeClient,
    ) -> Result<DeviceCode, SourceError> {
        match client.start_sign_in() {
            Err(error) if self.is_discovered() && TvOAuthCache::is_client_rejection(error) => {
                *client = self.refresh_after_rejection(store, client)?;
                client.start_sign_in()
            }
            other => other,
        }
    }

    /// Poll a pending device challenge, re-discovering rotated TV credentials at most once.
    fn poll_sign_in(
        &mut self,
        store: &mut DeviceStore,
        client: &mut YouTubeClient,
        code: &DeviceCode,
    ) -> Result<PollOutcome, SourceError> {
        match client.poll_sign_in(code) {
            Err(error) if self.is_discovered() && TvOAuthCache::is_client_rejection(error) => {
                let previous_id = client.client_id().to_owned();
                let fresh = self.refresh_after_rejection(store, client)?;
                if fresh.client_id() == previous_id {
                    *client = fresh;
                    client.poll_sign_in(code)
                } else {
                    Err(error)
                }
            }
            other => other,
        }
    }

    /// Refresh an access token, re-discovering rotated TV credentials at most once.
    fn refresh(
        &mut self,
        store: &mut DeviceStore,
        client: &mut YouTubeClient,
        token: &AccessToken,
    ) -> Result<AccessToken, SourceError> {
        match client.refresh(token) {
            Err(error) if self.is_discovered() && TvOAuthCache::is_client_rejection(error) => {
                let previous_id = client.client_id().to_owned();
                *client = self.refresh_after_rejection(store, client)?;
                if client.client_id() == previous_id {
                    client.refresh(token)
                } else {
                    Err(SourceError::NoRefreshToken)
                }
            }
            other => other,
        }
    }

    /// Whether this worker uses runtime-discovered `YouTube` TV credentials.
    const fn is_discovered(&self) -> bool {
        matches!(self, Self::Discovered(_))
    }
}

/// OAuth credentials and tokens remain on the worker side of the screen boundary.
pub(super) fn worker(
    player: yaai_ui_gpui::YouTubePlayer,
) -> impl FnMut(Request, &AtomicBool) -> Reply + Send {
    let mut source = ClientSource::from_env();
    let mut device: Option<DeviceCode> = None;
    let mut token: Option<Session> = None;
    let mut store: Option<DeviceStore> = None;
    move |request, cancelled| {
        if matches!(source, ClientSource::Invalid) {
            return Reply::Configuration;
        }
        if store.is_none() {
            store = DeviceStore::open().ok();
        }
        let Some(store) = store.as_mut() else {
            return Reply::Failed;
        };
        let mut client = match source.resolve(store) {
            Ok(client) => client,
            Err(SourceError::MissingConfiguration) => return Reply::Configuration,
            Err(_) => return Reply::Failed,
        };
        let id = client.client_id().to_owned();
        match request {
            Request::Restore => restore(&mut source, &mut client, store, &mut token),
            Request::SignOut => {
                if store.clear(&id).is_err() {
                    return Reply::Failed;
                }
                device = None;
                token = None;
                Reply::SignedOut
            }
            Request::SignIn => {
                token = None;
                device = source.start_sign_in(store, &mut client).ok();
                device.as_ref().map_or(Reply::Failed, |code| Reply::Code {
                    url: code.verification_url.clone(),
                    code: code.user_code.clone(),
                    interval: code.interval,
                    expires_in: code.expires_in,
                })
            }
            Request::Poll => {
                if let Some(session) = token.as_mut() {
                    return session.authorize(store, &id);
                }
                match device
                    .as_ref()
                    .and_then(|code| source.poll_sign_in(store, &mut client, code).ok())
                {
                    Some(PollOutcome::Pending) => Reply::Pending,
                    Some(PollOutcome::SlowDown) => Reply::SlowDown,
                    Some(PollOutcome::Denied) => Reply::Denied,
                    Some(PollOutcome::Expired) => Reply::Expired,
                    Some(PollOutcome::Authorized(session)) => {
                        device = None;
                        authorize(&mut token, store, client.client_id(), session)
                    }
                    None => Reply::Failed,
                }
            }
            operation @ (Request::Page { .. }
            | Request::Account(_)
            | Request::Rate { .. }
            | Request::Save { .. }
            | Request::Comments { .. }
            | Request::Branding(_)
            | Request::Play { .. }) => {
                let Some(session) = token.as_mut() else {
                    return Reply::Expired;
                };
                if !session.ensure_saved(store, &id) {
                    return Reply::SaveFailed;
                }
                let mut result =
                    account_operation(&client, &session.token, &operation, cancelled, &player);
                if matches!(result, Err(SourceError::Unauthorized)) {
                    match source.refresh(store, &mut client, &session.token) {
                        Ok(fresh) => *session = Session::new(fresh),
                        Err(
                            SourceError::Revoked
                            | SourceError::InsufficientScope
                            | SourceError::NoRefreshToken,
                        ) => {
                            token = None;
                            return forget(store, client.client_id());
                        }
                        Err(_) => return Reply::Failed,
                    }
                    if !session.ensure_saved(store, client.client_id()) {
                        return Reply::SaveFailed;
                    }
                    result =
                        account_operation(&client, &session.token, &operation, cancelled, &player);
                }
                result.unwrap_or(Reply::Failed)
            }
        }
    }
}

/// Recover a saved grant or retry a pending credential write.
fn restore(
    source: &mut ClientSource,
    client: &mut YouTubeClient,
    store: &mut DeviceStore,
    token: &mut Option<Session>,
) -> Reply {
    let id = client.client_id().to_owned();
    if let Some(session) = token.as_mut() {
        return session.authorize(store, &id);
    }
    let credential = match store.load(&id) {
        Ok(Some(value)) => value,
        Ok(None) => return Reply::SignedOut,
        Err(_) => return Reply::Failed,
    };
    let restored = match client.restore(&credential) {
        Err(error) if source.is_discovered() && TvOAuthCache::is_client_rejection(error) => {
            match source.refresh_after_rejection(store, client) {
                Ok(fresh) => {
                    let same_id = fresh.client_id() == id;
                    *client = fresh;
                    if same_id {
                        client.restore(&credential)
                    } else {
                        match store.load(client.client_id()) {
                            Ok(Some(other)) => client.restore(&other),
                            Ok(None) => return Reply::SignedOut,
                            Err(_) => return Reply::Failed,
                        }
                    }
                }
                Err(error) => Err(error),
            }
        }
        other => other,
    };
    match restored {
        Ok(session) => authorize(token, store, client.client_id(), session),
        Err(SourceError::Revoked | SourceError::InsufficientScope) => {
            forget(store, client.client_id())
        }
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

/// Resolve community and provider artwork through their respective bounded transports.
pub(super) fn thumbnail(address: &str) -> Option<Vec<u8>> {
    if address.starts_with("https://dearrow-thumb.ajay.app/") {
        crate::playback::thumbnail(address, &AtomicBool::new(false)).ok()
    } else {
        source::thumbnail(address)
    }
}

/// Interpret a signed-in screen operation on the session worker.
// screen: docs/screens/youtube-home.screen.md#events
fn account_operation(
    client: &YouTubeClient,
    session: &AccessToken,
    request: &Request,
    cancelled: &AtomicBool,
    player: &ui::YouTubePlayer,
) -> Result<Reply, SourceError> {
    match request {
        Request::Page { collection, cursor } => {
            collection_page(client, session, *collection, cursor.as_ref())
        }
        Request::Account(video) => {
            let id = source::VideoId::try_from(video.0.as_str())?;
            Ok(Reply::Account {
                rating: match client.rating(session, &id)? {
                    source::Rating::Unrated => ui::Rating::None,
                    source::Rating::Like => ui::Rating::Like,
                    source::Rating::Dislike => ui::Rating::Dislike,
                },
                saved: client.watch_later_contains(session, &id)?,
            })
        }
        Request::Rate { video, rating } => {
            let id = source::VideoId::try_from(video.0.as_str())?;
            let target = match rating {
                ui::Rating::None => source::Rating::Unrated,
                ui::Rating::Like => source::Rating::Like,
                ui::Rating::Dislike => source::Rating::Dislike,
            };
            client.set_rating(session, &id, client.rating(session, &id)?, target)?;
            if client.rating(session, &id)? == target {
                Ok(Reply::Rated(*rating))
            } else {
                Err(SourceError::InvalidResponse)
            }
        }
        Request::Save { video, saved } => {
            let id = source::VideoId::try_from(video.0.as_str())?;
            client.set_watch_later(session, &id, *saved)?;
            if client.watch_later_contains(session, &id)? == *saved {
                Ok(Reply::Saved(*saved))
            } else {
                Err(SourceError::InvalidResponse)
            }
        }
        Request::Comments { video, cursor } => {
            let id = source::VideoId::try_from(video.0.as_str())?;
            let result = match cursor {
                Some(c) => client
                    .more_comments(session, &c.0)
                    .map(source::Comments::Page),
                None => client.comments(session, &id),
            }?;
            Ok(match result {
                source::Comments::Disabled => Reply::CommentsDisabled,
                source::Comments::Page(p) => Reply::Comments {
                    comments: p
                        .comments
                        .into_iter()
                        .map(|c| ui::YouTubeComment {
                            author: c.author.unwrap_or_default(),
                            text: c.text,
                        })
                        .collect(),
                    next: p.next_page_token.map(ui::PageToken),
                },
            })
        }
        Request::Branding(videos) => Ok(branding(videos, cancelled)),
        Request::Play {
            video,
            watch_url,
            sponsor_block,
        } => play(
            client,
            session,
            video,
            watch_url,
            *sponsor_block,
            cancelled,
            player,
        ),
        Request::Restore | Request::Poll | Request::SignOut | Request::SignIn => {
            Err(SourceError::InvalidResponse)
        }
    }
}

/// Play an explicit selection and report confirmed positions under the current session.
fn play(
    client: &YouTubeClient,
    session: &AccessToken,
    video: &ui::VideoId,
    watch_url: &str,
    sponsor_block: bool,
    cancelled: &AtomicBool,
    player: &ui::YouTubePlayer,
) -> Result<Reply, SourceError> {
    let id = source::VideoId::try_from(video.0.as_str())?;
    let mut tracking = None;
    let mut on_progress = |position: std::time::Duration, length: std::time::Duration| {
        if length.is_zero() {
            return;
        }
        if tracking.is_none() {
            let mut seed = [0; 12];
            if getrandom::fill(&mut seed).is_err() {
                return;
            }
            tracking = client
                .start_playback(session, &id, source::PlaybackNonce::from_seed(seed))
                .ok();
        }
        if let Some(history) = tracking.as_mut() {
            let _ = client.report_progress(session, history, position, length); // History failures leave playback available.
        }
    };
    // Network acknowledgements must never stall the native frame loop.
    std::thread::scope(|scope| {
        let (positions, incoming) = std::sync::mpsc::sync_channel(1);
        let reporter = std::thread::Builder::new()
            .name("youtube-history".into())
            .spawn_scoped(scope, move || {
                for (position, length) in incoming {
                    on_progress(position, length);
                }
            });
        let result = crate::playback::watch(
            watch_url,
            player,
            sponsor_block,
            cancelled,
            &mut |position, length| {
                let _ = positions.try_send((position, length)); // Bound history work during a slow provider response.
            },
        );
        drop(positions);
        if let Ok(reporter) = reporter {
            let _ = reporter.join();
        } // Tracking cannot turn successful playback into failure.
        Ok(match result {
            Ok(()) | Err(crate::playback::PlaybackError::Cancelled) => Reply::Played,
            Err(_) => Reply::PlaybackFailed,
        })
    })
}

/// Retain the original branding for every unavailable community entry.
fn branding(videos: &[ui::VideoId], cancelled: &AtomicBool) -> Reply {
    Reply::Branding(
        videos
            .iter()
            .take_while(|_| !cancelled.load(Ordering::Relaxed))
            .filter_map(|v| {
                let brand = crate::playback::branding(
                    &format!("https://www.youtube.com/watch?v={}", v.0),
                    cancelled,
                )
                .ok()?;
                Some((
                    v.clone(),
                    ui::Branding {
                        title: brand.title,
                        thumbnail_url: brand.thumbnail.and_then(|t| t.address()),
                    },
                ))
            })
            .collect(),
    )
}

/// Map a provider page and continuation into the screen protocol.
fn collection_page(
    client: &YouTubeClient,
    session: &AccessToken,
    collection: ui::YouTubeCollection,
    cursor: Option<&ui::PageToken>,
) -> Result<Reply, SourceError> {
    let cursor = cursor.map(|c| c.0.as_str());
    let target = match collection {
        ui::YouTubeCollection::Home => source::Collection::Home,
        ui::YouTubeCollection::History => source::Collection::History,
        ui::YouTubeCollection::WatchLater => source::Collection::WatchLater,
        ui::YouTubeCollection::Trending => source::Collection::Trending,
    };
    let page = client.collection(session, target, cursor)?;
    Ok(Reply::Page {
        videos: page
            .videos
            .into_iter()
            .map(|v| YouTubeVideo {
                id: ui::VideoId(v.id.to_string()),
                title: v.title,
                thumbnail_url: v.thumbnail_url,
                watch_url: v.watch_url,
            })
            .collect(),
        next: page.next_page_token.map(ui::PageToken),
    })
}

#[cfg(test)]
mod tests {
    //! Verify desktop OAuth client precedence without contacting external services.
    use super::ClientSource;

    /// Absent environment variables select runtime TV discovery; partial values fail closed.
    /// spec: docs/specs/youtube-source.spec.md#device-authorization
    #[test]
    fn desktop_client_source_precedence_and_partial_rejection() {
        assert!(ClientSource::from_values(None, None).is_discovered());
        assert!(
            ClientSource::from_values(Some(String::new()), Some(String::new())).is_discovered()
        );

        let mut store = crate::device_store::DeviceStore::open_in_memory_for_test();
        let mut explicit =
            ClientSource::from_values(Some("id.test".to_owned()), Some("secret".to_owned()));
        assert!(!explicit.is_discovered());
        assert_eq!(explicit.resolve(&mut store).unwrap().client_id(), "id.test");

        for (id, secret) in [
            (Some("id.test".to_owned()), None),
            (None, Some("secret".to_owned())),
            (Some("id.test".to_owned()), Some(String::new())),
            (Some("   ".to_owned()), Some("secret".to_owned())),
            (Some("id.test".to_owned()), Some("   ".to_owned())),
        ] {
            let mut source = ClientSource::from_values(id, secret);
            assert!(!source.is_discovered());
            assert_eq!(
                source.resolve(&mut store).err(),
                Some(yaai_youtube_source::SourceError::MissingConfiguration)
            );
        }
    }
}
