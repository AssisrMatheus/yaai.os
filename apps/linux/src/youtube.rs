//! Wire the configured `YouTube` adapter to the screen's worker.
//! spec: docs/specs/gpui-adapter.spec.md#rules

use std::sync::atomic::{AtomicBool, Ordering};
use yaai_ui_gpui as ui;
use yaai_ui_gpui::{YouTubeReply as Reply, YouTubeRequest as Request, YouTubeVideo};
use yaai_youtube_source as source;
use yaai_youtube_source::{AccessToken, DeviceCode, PollOutcome, SourceError, YouTubeClient};

/// OAuth credentials and tokens remain on the worker side of the screen boundary.
pub(super) fn worker() -> impl FnMut(Request, &AtomicBool) -> Reply + Send {
    let client = std::env::var("YAAI_YOUTUBE_CLIENT_ID")
        .ok()
        .zip(std::env::var("YAAI_YOUTUBE_CLIENT_SECRET").ok())
        .and_then(|(id, secret)| YouTubeClient::new(id, secret).ok());
    let mut device: Option<DeviceCode> = None;
    let mut token: Option<AccessToken> = None;
    move |request, cancelled| {
        let Some(client) = &client else {
            return Reply::Configuration;
        };
        match request {
            Request::SignOut => {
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
            Request::Poll => match device
                .as_ref()
                .and_then(|code| client.poll_sign_in(code).ok())
            {
                Some(PollOutcome::Pending) => Reply::Pending,
                Some(PollOutcome::SlowDown) => Reply::SlowDown,
                Some(PollOutcome::Denied) => Reply::Denied,
                Some(PollOutcome::Expired) => Reply::Expired,
                Some(PollOutcome::Authorized(session)) => {
                    token = Some(session);
                    device = None;
                    Reply::Authorized
                }
                None => Reply::Failed,
            },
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
                account_operation(client, session, &operation, cancelled).unwrap_or_else(|error| {
                    match error {
                        SourceError::Unauthorized | SourceError::NoRefreshToken => Reply::Expired,
                        SourceError::MissingConfiguration
                        | SourceError::Transport
                        | SourceError::Http(_)
                        | SourceError::InvalidResponse
                        | SourceError::InvalidVideoId => Reply::Failed,
                    }
                })
            }
        }
    }
}

/// Refresh once when the provider rejects an expired session.
fn authorized<T>(
    client: &YouTubeClient,
    session: &mut AccessToken,
    mut operation: impl FnMut(&AccessToken) -> Result<T, SourceError>,
) -> Result<T, SourceError> {
    match operation(session) {
        Err(SourceError::Unauthorized) => {
            *session = client.refresh(session)?;
            operation(session)
        }
        result => result,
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
    session: &mut AccessToken,
    request: &Request,
    cancelled: &AtomicBool,
) -> Result<Reply, SourceError> {
    match request {
        Request::Page { collection, cursor } => {
            collection_page(client, session, *collection, cursor.as_ref())
        }
        Request::Account(video) => {
            let id = source::VideoId::try_from(video.0.as_str())?;
            authorized(client, session, |token| {
                Ok(Reply::Account {
                    rating: match client.rating(token, &id)? {
                        source::Rating::Unrated => ui::Rating::None,
                        source::Rating::Like => ui::Rating::Like,
                        source::Rating::Dislike => ui::Rating::Dislike,
                    },
                    saved: client.watch_later_contains(token, &id)?,
                })
            })
        }
        Request::Rate { video, rating } => {
            let id = source::VideoId::try_from(video.0.as_str())?;
            let target = match rating {
                ui::Rating::None => source::Rating::Unrated,
                ui::Rating::Like => source::Rating::Like,
                ui::Rating::Dislike => source::Rating::Dislike,
            };
            authorized(client, session, |token| {
                client.set_rating(token, &id, client.rating(token, &id)?, target)?;
                if client.rating(token, &id)? == target {
                    Ok(())
                } else {
                    Err(SourceError::InvalidResponse)
                }
            })?;
            Ok(Reply::Rated(*rating))
        }
        Request::Save { video, saved } => {
            let id = source::VideoId::try_from(video.0.as_str())?;
            authorized(client, session, |token| {
                client.set_watch_later(token, &id, *saved)?;
                if client.watch_later_contains(token, &id)? == *saved {
                    Ok(())
                } else {
                    Err(SourceError::InvalidResponse)
                }
            })?;
            Ok(Reply::Saved(*saved))
        }
        Request::Comments { video, cursor } => {
            let id = source::VideoId::try_from(video.0.as_str())?;
            let result = authorized(client, session, |token| match cursor {
                Some(c) => client
                    .more_comments(token, &c.0)
                    .map(source::Comments::Page),
                None => client.comments(token, &id),
            })?;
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
        } => play(client, session, video, watch_url, *sponsor_block, cancelled),
        Request::Poll | Request::SignOut | Request::SignIn => Err(SourceError::InvalidResponse),
    }
}

/// Play an explicit selection and report confirmed positions under the current session.
fn play(
    client: &YouTubeClient,
    session: &mut AccessToken,
    video: &ui::VideoId,
    watch_url: &str,
    sponsor_block: bool,
    cancelled: &AtomicBool,
) -> Result<Reply, SourceError> {
    let id = source::VideoId::try_from(video.0.as_str())?;
    let mut tracking = None;
    let mut on_progress = |progress: crate::playback::Progress| {
        let Some(length) = progress.duration else {
            return;
        };
        if tracking.is_none() {
            let mut seed = [0; 12];
            if getrandom::fill(&mut seed).is_err() {
                return;
            }
            tracking = authorized(client, session, |token| {
                client.start_playback(token, &id, source::PlaybackNonce::from_seed(seed))
            })
            .ok();
        }
        if let Some(history) = tracking.as_mut() {
            let _ = authorized(client, session, |token| {
                client.report_progress(token, history, progress.position, length)
            }); // History failures leave playback available.
        }
    };
    Ok(
        match crate::playback::watch(
            watch_url,
            crate::playback::PlaybackOptions {
                skip_sponsors: sponsor_block,
            },
            cancelled,
            &mut on_progress,
        ) {
            Ok(()) | Err(crate::playback::PlaybackError::Cancelled) => Reply::Played,
            Err(_) => Reply::PlaybackFailed,
        },
    )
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
    session: &mut AccessToken,
    collection: ui::YouTubeCollection,
    cursor: Option<&ui::PageToken>,
) -> Result<Reply, SourceError> {
    let cursor = cursor.map(|c| c.0.as_str());
    let page = authorized(client, session, |token| match collection {
        ui::YouTubeCollection::Home => client.liked_videos(token, cursor),
        ui::YouTubeCollection::History => {
            client.collection(token, source::Collection::History, cursor)
        }
        ui::YouTubeCollection::WatchLater => {
            client.collection(token, source::Collection::WatchLater, cursor)
        }
        ui::YouTubeCollection::Trending => {
            client.collection(token, source::Collection::Trending, cursor)
        }
    })?;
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
