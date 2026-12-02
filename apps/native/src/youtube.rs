//! Wire the configured `YouTube` adapter to the screen's worker.
//! spec: docs/specs/gpui-adapter.spec.md#rules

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
            Request::Page(cursor) => {
                let Some(session) = token.as_mut() else {
                    return Reply::Expired;
                };
                page(client, session, cursor.as_deref())
            }
            Request::Play(url) => {
                if token.is_none() {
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
fn page(client: &YouTubeClient, session: &mut AccessToken, cursor: Option<&str>) -> Reply {
    let mut result = client.liked_videos(session, cursor);
    if matches!(result, Err(SourceError::Unauthorized)) {
        let Ok(fresh) = client.refresh(session) else {
            return Reply::Expired;
        };
        *session = fresh;
        result = client.liked_videos(session, cursor);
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
        Err(SourceError::Unauthorized) => Reply::Expired,
        Err(_) => Reply::Failed,
    }
}
