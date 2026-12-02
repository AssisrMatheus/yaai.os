//! Native `YouTube` liked-video screen and its worker interpreter.
//! screen: docs/screens/youtube-library.screen.md

mod overlay;
mod playback;
mod state;
pub use playback::{
    YouTubePlayback, YouTubePlaybackControl, YouTubePlaybackGeneration, YouTubePlayer,
    YouTubeTransportState,
};

use crate::control::NativeControl as _;
use crate::{
    appearance::{Appearance, Interaction, Item},
    launch::Theme,
};
use gpui::{
    Bounds, Context, FocusHandle, Image, ImageFormat, Render, Role, ScrollStrategy,
    UniformListScrollHandle, Window, WindowBounds, WindowOptions, div, img, prelude::*, px, size,
    uniform_list,
};
use state::{Action, Back, Model, Status};
pub use state::{YouTubeReply, YouTubeRequest, YouTubeVideo};
use std::{
    cell::RefCell,
    collections::HashMap,
    error::Error,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};
use yaai_i18n::{Formatters, Locale, Message};
use yaai_sample_library::Key;

/// Network callback owned by the composition root.
type Thumbnail = Arc<dyn Fn(&str) -> Option<Vec<u8>> + Send + Sync>;

/// Native window resources and its renderer-independent presentation.
struct Library {
    /// Screen model.
    model: Model,
    /// Bounded native picture and transport endpoints.
    playback: YouTubePlayback,
    /// Current immutable native picture; discarded on every terminal playback result.
    picture: Option<Arc<gpui::RenderImage>>,
    /// Transport values and transient pointer state for this activation.
    overlay: overlay::Overlay,
    /// Cancelled when playback ends or the inactivity deadline changes.
    hide_controls: Option<gpui::Task<()>>,
    /// Single-session worker inbox.
    requests: async_channel::Sender<YouTubeRequest>,
    /// Per-playback cancellation; does not dispose the authenticated worker.
    playback_cancelled: Arc<AtomicBool>,
    /// Localised number and message formatting.
    formats: Formatters,
    /// Native input focus.
    focus: FocusHandle,
    /// Scroll position shared with remote focus movement.
    scroll: UniformListScrollHandle,
    /// Page-local thumbnail cache, including pending or unavailable images.
    images: HashMap<String, Option<Arc<Image>>>,
    /// Thumbnail loader for visible rows.
    thumbnail: Thumbnail,
    /// Active palette.
    appearance: Appearance,
}

impl Library {
    /// Schedule one bounded worker operation.
    fn submit(&mut self, request: YouTubeRequest, cx: &mut Context<'_, Self>) {
        if matches!(request, YouTubeRequest::Play(_)) {
            self.playback_cancelled.store(false, Ordering::Release);
            let _ = self.playback.generation.fetch_add(1, Ordering::AcqRel);
        }
        self.model.start(&request);
        if matches!(request, YouTubeRequest::Page(_) | YouTubeRequest::SignOut) {
            self.images.clear();
        }
        if self.requests.try_send(request).is_err() {
            let reply = if matches!(self.model.request, YouTubeRequest::Play(_)) {
                YouTubeReply::PlaybackFailed
            } else {
                YouTubeReply::Failed
            };
            let _ = self.model.receive(reply, now_at_boundary());
        }
        cx.notify();
    }

    /// Apply the completed result, and schedule the next allowed poll.
    fn receive(&mut self, reply: YouTubeReply, window: &mut Window, cx: &mut Context<'_, Self>) {
        self.hide_controls = None;
        self.overlay = overlay::Overlay::default();
        if let Some(picture) = self.picture.take() {
            let _ = window.drop_image(picture); // The image belongs to this window; discard its previous atlas entry.
        }
        let now = now_at_boundary();
        if let Some(request) = self.model.receive(reply, now) {
            self.submit(request, cx);
            return;
        }
        if matches!(self.model.status, Status::Code(..)) {
            let remaining = self
                .model
                .deadline
                .map_or_default(|deadline| deadline.saturating_duration_since(now));
            let timer = cx
                .background_executor()
                .timer(self.model.interval.min(remaining));
            cx.spawn(async move |this, cx| {
                timer.await;
                let _ = this.update_in(cx, |this, window, cx| {
                    if this
                        .model
                        .deadline
                        .is_none_or(|deadline| now_at_boundary() >= deadline)
                    {
                        this.receive(YouTubeReply::Expired, window, cx);
                    } else {
                        this.submit(YouTubeRequest::Poll, cx);
                    }
                });
            })
            .detach();
        }
        self.scroll
            .scroll_to_item(self.model.focus, ScrollStrategy::Nearest);
        cx.notify();
    }

    /// Activate the same control for remote and pointer input.
    fn activate(&mut self, index: usize, cx: &mut Context<'_, Self>) {
        if let Some(action) = self.model.action(index) {
            self.model.focus_on(index);
            match action {
                Action::Open(url) => cx.open_url(&url),
                Action::Request(request) => self.submit(request, cx),
            }
            cx.notify();
        }
    }

    /// Interpret six-button remote input.
    fn key(&mut self, key: Key, window: &mut Window, cx: &mut Context<'_, Self>) {
        if let Some(control) = self.model.playback_control(key) {
            self.reveal(cx);
            let _ = self.playback.send(control); // Excess remote repeats are dropped.
            return;
        }
        match key {
            Key::Up => self.model.focus_on(self.model.focus.saturating_sub(1)),
            Key::Down => self.model.focus_on(self.model.focus.saturating_add(1)),
            Key::Ok => self.activate(self.model.focus, cx),
            Key::Back => match self.model.back() {
                Back::CancelPlayback => self.playback_cancelled.store(true, Ordering::Release),
                Back::Close => window.remove_window(),
            },
            Key::Left | Key::Right => return,
        }
        self.scroll
            .scroll_to_item(self.model.focus, ScrollStrategy::Nearest);
        cx.notify();
    }

    /// Fetch each visible thumbnail once per page, independently from authentication.
    fn image(&mut self, url: String, cx: &mut Context<'_, Self>) -> Option<Arc<Image>> {
        if let Some(image) = self.images.get(&url) {
            return image.clone();
        }
        let _ = self.images.insert(url.clone(), None);
        let load = Arc::clone(&self.thumbnail);
        let source = url.clone();
        let pending = cx.background_executor().spawn(async move {
            load(&source).map(|bytes| Arc::new(Image::from_bytes(ImageFormat::Jpeg, bytes)))
        });
        cx.spawn(async move |this, cx| {
            let image = pending.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(entry) = this.images.get_mut(&url) {
                    *entry = image;
                    cx.notify();
                }
            });
        })
        .detach();
        None
    }

    /// Render the current live status.
    fn status(&mut self) -> Option<String> {
        let message = match &self.model.status {
            Status::Code(url, code) => Message::YouTubeCode { url, code },
            Status::Working if self.model.request == YouTubeRequest::SignIn => {
                Message::YouTubeAuthorizing
            }
            Status::Working => Message::YouTubeLoading,
            Status::Playing => Message::YouTubePlaying,
            Status::PlaybackFailed => Message::YouTubePlaybackFailed,
            Status::Failed => Message::YouTubeFailed,
            Status::Expired => Message::YouTubeExpired,
            Status::Denied => Message::YouTubeDenied,
            Status::Configuration => Message::YouTubeConfiguration,
            Status::Ready if self.model.videos.is_empty() => Message::YouTubeEmpty,
            Status::Ready | Status::SignedOut => return None,
        };
        message.render(Locale::En, &mut self.formats).ok()
    }

    /// Render a single accessible control with a reserved artwork slot.
    fn row(&mut self, index: usize, cx: &mut Context<'_, Self>) -> gpui::AnyElement {
        let (name, thumbnail) = if let Some(video) = self.model.videos.get(index) {
            (video.title.clone(), video.thumbnail_url.clone())
        } else {
            let label = match self.model.action(index) {
                Some(Action::Open(_)) => Message::YouTubeOpenVerification,
                Some(Action::Request(YouTubeRequest::Page(_)))
                    if matches!(self.model.status, Status::Ready | Status::PlaybackFailed) =>
                {
                    Message::YouTubeMore
                }
                Some(Action::Request(YouTubeRequest::SignOut)) => Message::YouTubeSignOut,
                _ if matches!(
                    self.model.status,
                    Status::Failed | Status::Expired | Status::Denied
                ) =>
                {
                    Message::YouTubeRetry
                }
                _ => Message::YouTubeSignIn,
            };
            (
                label
                    .render(Locale::En, &mut self.formats)
                    .unwrap_or_default(),
                None,
            )
        };
        let focused = self.model.focus == index;
        let paint = self.appearance.paint(
            &name,
            Item {
                index,
                count: self.model.count(),
                interaction: if focused {
                    Interaction::Focused
                } else {
                    Interaction::Ready
                },
                ..Item::default()
            },
        );
        let artwork = thumbnail.and_then(|url| self.image(url, cx));
        div()
            .id(("youtube-row", index))
            .aria_label(name.clone())
            .when(focused, StatefulInteractiveElement::aria_active_descendant)
            .flex()
            .w_full()
            .items_center()
            .gap_4()
            .h(gpui::rems(5.))
            .px_4()
            .bg(paint.surface)
            .text_color(paint.text)
            .border(self.appearance.metrics.control)
            .border_color(paint.edge)
            .rounded(px(paint.radius))
            .when(self.model.videos.get(index).is_some(), |row| {
                row.child(
                    div()
                        .flex_none()
                        .w(gpui::rems(7.))
                        .h(gpui::rems(4.))
                        .children(artwork.map(|image| {
                            img(image).size_full().object_fit(gpui::ObjectFit::Contain)
                        })),
                )
            })
            .child(div().min_w_0().truncate().child(name))
            .activate(
                Role::Button,
                self.model.action(index).is_some(),
                cx.listener(move |this, _, _, cx| this.activate(index, cx)),
            )
            .into_any_element()
    }
}

impl Library {
    /// Render the native picture with independently actionable overlay controls.
    fn playback_view(&mut self, window: &Window, cx: &mut Context<'_, Self>) -> gpui::AnyElement {
        let paint = self.appearance.paint("", Item::default());
        let title = self
            .model
            .videos
            .get(self.model.focus)
            .map_or_else(String::new, |video| video.title.clone());
        div()
            .id("youtube-playback")
            .aria_label(title.clone())
            .bg(paint.surface)
            .text_color(paint.text)
            .track_focus(&self.focus)
            .size_full()
            .on_key_down(cx.listener(|this, key: &gpui::KeyDownEvent, window, cx| {
                if let Some(key) = crate::view::remote(&key.keystroke.key) {
                    this.key(key, window, cx);
                }
            }))
            .on_mouse_move(
                cx.listener(|this, event: &gpui::MouseMoveEvent, window, cx| {
                    this.move_pointer(event.position.x, window, cx);
                }),
            )
            .on_mouse_up(gpui::MouseButton::Left, cx.listener(Self::finish_seek))
            .on_mouse_up_out(gpui::MouseButton::Left, cx.listener(Self::finish_seek))
            .child(
                div()
                    .id("picture-action")
                    .absolute()
                    .inset_0()
                    .aria_label(title.clone())
                    .activate(
                        Role::Button,
                        true,
                        cx.listener(|this, _, window, cx| this.key(Key::Ok, window, cx)),
                    )
                    .children(self.picture.clone().map(|picture| {
                        let bounds = picture_bounds(window.viewport_size(), picture.size(0));
                        img(picture)
                            .absolute()
                            .left(bounds.origin.x)
                            .top(bounds.origin.y)
                            .w(bounds.size.width)
                            .h(bounds.size.height)
                            .object_fit(gpui::ObjectFit::Contain)
                    })),
            )
            .children(self.overlay.visible.then(|| self.controls(cx)))
            .children(
                self.picture
                    .is_none()
                    .then(|| self.status())
                    .flatten()
                    .map(|status| {
                        div()
                            .id("youtube-opening")
                            .control(Role::Status)
                            .child(status)
                    }),
            )
            .into_any_element()
    }
}

impl Render for Library {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        if matches!(self.model.status, Status::Playing) {
            return self.playback_view(window, cx);
        }
        let paint = self.appearance.paint("", Item::default());
        let owner = cx.entity();
        let title = Message::YouTubeTitle
            .render(Locale::En, &mut self.formats)
            .unwrap_or_default();
        div()
            .id("youtube-library")
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .flex_col()
            .p_6()
            .gap_2()
            .bg(paint.surface)
            .text_color(paint.text)
            .on_key_down(cx.listener(|this, key: &gpui::KeyDownEvent, window, cx| {
                if let Some(key) = crate::view::remote(&key.keystroke.key) {
                    this.key(key, window, cx);
                }
            }))
            .child(
                div()
                    .text_size(self.appearance.metrics.heading.size)
                    .child(title),
            )
            .children(self.status().map(|status| {
                div()
                    .id("youtube-status")
                    .control(Role::Status)
                    .child(status)
            }))
            .child(
                uniform_list(
                    "youtube-actions",
                    self.model.count(),
                    move |range, _, cx| {
                        owner.update(cx, |this, cx| {
                            range.map(|index| this.row(index, cx)).collect()
                        })
                    },
                )
                .track_scroll(&self.scroll)
                .flex_1(),
            )
            .into_any_element()
    }
}

/// Resolve both axes before image layout so its intrinsic ratio cannot enlarge the viewport.
/// spec: docs/screens/youtube-library.screen.md#states
fn picture_bounds(
    viewport: gpui::Size<gpui::Pixels>,
    picture: gpui::Size<gpui::DevicePixels>,
) -> Bounds<gpui::Pixels> {
    gpui::ObjectFit::Contain.get_bounds(Bounds::new(gpui::Point::default(), viewport), picture)
}

/// Bind the bounded native picture stream to its owning window and discard stale activations.
fn subscribe_frames(playback: &YouTubePlayback, cx: &mut Context<'_, Library>) {
    let samples = playback.samples.clone();
    cx.spawn(async move |owner, cx| {
        while let Ok((generation, state)) = samples.recv().await {
            if owner
                .update(cx, |this, cx| {
                    if matches!(this.model.status, Status::Playing)
                        && generation.0 == this.playback.generation.load(Ordering::Acquire)
                    {
                        this.overlay.sample(state, now_at_boundary());
                        if this.overlay.visible {
                            cx.notify();
                        }
                    }
                })
                .is_err()
            {
                break;
            }
        }
    })
    .detach();
    let frames = playback.frames.clone();
    cx.spawn(async move |owner, cx| {
        while let Ok(picture) = frames.recv().await {
            if owner
                .update_in(cx, |this: &mut Library, window, cx| {
                    if matches!(this.model.status, Status::Playing)
                        && picture.generation.0 == this.playback.generation.load(Ordering::Acquire)
                    {
                        if let Some(previous) = this.picture.replace(picture.image) {
                            let _ = window.drop_image(previous); // Each replaced native frame releases its GPU atlas entry.
                        }
                        cx.notify();
                    }
                })
                .is_err()
            {
                break;
            }
        }
    })
    .detach();
}

/// Open the `YouTube` proof of concept and process session requests on one background worker.
///
/// # Errors
/// Returns a worker startup or native window creation failure.
pub fn run_youtube(
    playback: YouTubePlayback,
    worker: impl FnMut(YouTubeRequest, &AtomicBool) -> YouTubeReply + Send + 'static,
    thumbnail: impl Fn(&str) -> Option<Vec<u8>> + Send + Sync + 'static,
) -> Result<(), Box<dyn Error>> {
    let (requests, inbox) = async_channel::bounded(1);
    let (outbox, replies) = async_channel::bounded(1);
    let cancelled = Arc::new(AtomicBool::new(false));
    let playback_cancelled = Arc::new(AtomicBool::new(false));
    let worker_cancelled = Arc::clone(&cancelled);
    let worker_playback_cancelled = Arc::clone(&playback_cancelled);
    let mut worker = worker;
    let thread = std::thread::Builder::new()
        .name("youtube-session".into())
        .spawn(move || {
            while let Ok(request) = inbox.recv_blocking() {
                if worker_cancelled.load(Ordering::Acquire) {
                    break;
                }
                if outbox
                    .send_blocking(worker(request, &worker_playback_cancelled))
                    .is_err()
                {
                    break;
                }
            }
        })?;
    let _worker = Worker {
        cancelled,
        playback_cancelled: Arc::clone(&playback_cancelled),
        requests: requests.clone(),
        replies: replies.clone(),
        thread: Some(thread),
    };
    let failure = Rc::new(RefCell::new(None));
    let startup = Rc::clone(&failure);
    platform::application().run(move |cx| {
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                None,
                size(px(960.), px(640.)),
                cx,
            ))),
            ..WindowOptions::default()
        };
        if let Err(error) = cx.open_window(options, move |window, cx| {
            cx.new(|cx| {
                let mut formats = Formatters::new();
                if let Ok(title) = Message::YouTubeTitle.render(Locale::En, &mut formats) {
                    window.set_window_title(&title);
                }
                let focus = cx.focus_handle();
                window.focus(&focus, cx);
                cx.spawn(async move |owner, cx| {
                    while let Ok(reply) = replies.recv().await {
                        if owner
                            .update_in(cx, |this: &mut Library, window, cx| {
                                this.receive(reply, window, cx);
                            })
                            .is_err()
                        {
                            break;
                        }
                    }
                })
                .detach();
                subscribe_frames(&playback, cx);
                let mut library = Library {
                    playback,
                    picture: None,
                    overlay: overlay::Overlay::default(),
                    hide_controls: None,
                    model: Model::default(),
                    requests,
                    playback_cancelled,
                    formats,
                    focus,
                    scroll: UniformListScrollHandle::new(),
                    images: HashMap::new(),
                    thumbnail: Arc::new(thumbnail),
                    appearance: Appearance::new(Theme::Hearth, false),
                };
                library.submit(YouTubeRequest::Restore, cx);
                library
            })
        }) {
            *startup.borrow_mut() = Some(std::io::Error::other(error));
            cx.quit();
        }
    });
    if let Some(error) = failure.take() {
        return Err(error.into());
    }
    Ok(())
}

/// Release channels and cancel native playback before joining the session worker.
struct Worker {
    /// Cancellation shared with the native playback interpreter.
    cancelled: Arc<AtomicBool>,
    /// Stop active playback as well as the session loop during teardown.
    playback_cancelled: Arc<AtomicBool>,
    /// Closing the inbox wakes an idle worker.
    requests: async_channel::Sender<YouTubeRequest>,
    /// Closing the outbox releases a worker whose last reply was not consumed.
    replies: async_channel::Receiver<YouTubeReply>,
    /// Joined after the native event loop has stopped, never during rendering.
    thread: Option<std::thread::JoinHandle<()>>,
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.cancelled.store(true, Ordering::Release);
        self.playback_cancelled.store(true, Ordering::Release);
        let _ = self.requests.close(); // Closing an already closed inbox is harmless.
        let _ = self.replies.close(); // Closing an already closed outbox is harmless.
        if let Some(thread) = self.thread.take() {
            let _ = thread.join(); // Teardown has no live screen to receive a worker panic.
        }
    }
}

/// Sample monotonic time at the native event boundary and pass it to pure update.
#[expect(
    clippy::disallowed_methods,
    reason = "BP-RUST-075: the native interpreter supplies the model clock"
)]
fn now_at_boundary() -> Instant {
    Instant::now()
}

#[cfg(test)]
mod tests {
    //! Worker teardown must release both directions before joining.
    use super::*;

    /// The whole picture fits and stays centered when either window axis shrinks.
    /// spec: docs/screens/youtube-library.screen.md#states
    #[test]
    fn picture_fits_both_resize_axes() {
        let picture = size(1280.into(), 720.into());
        for (viewport, expected_origin, expected_size) in [
            (
                size(px(1280.), px(720.)),
                gpui::point(px(0.), px(0.)),
                size(px(1280.), px(720.)),
            ),
            (
                size(px(1280.), px(360.)),
                gpui::point(px(320.), px(0.)),
                size(px(640.), px(360.)),
            ),
            (
                size(px(640.), px(720.)),
                gpui::point(px(0.), px(180.)),
                size(px(640.), px(360.)),
            ),
            (
                size(px(1920.), px(1080.)),
                gpui::point(px(0.), px(0.)),
                size(px(1920.), px(1080.)),
            ),
        ] {
            let bounds = picture_bounds(viewport, picture);
            assert_eq!(bounds.origin, expected_origin);
            assert_eq!(bounds.size, expected_size);
        }
    }

    /// Closing the owner cancels the worker and wakes its blocked inbox without a reply consumer.
    #[test]
    fn worker_shutdown_cancels_closes_and_joins() {
        let (requests, inbox) = async_channel::bounded::<YouTubeRequest>(1);
        let (_outbox, replies) = async_channel::bounded::<YouTubeReply>(1);
        let cancelled = Arc::new(AtomicBool::new(false));
        let playback_cancelled = Arc::new(AtomicBool::new(false));
        let worker_cancelled = Arc::clone(&cancelled);
        let (done, finished) = std::sync::mpsc::channel();
        let thread = std::thread::spawn(move || {
            assert!(inbox.recv_blocking().is_err());
            done.send(worker_cancelled.load(Ordering::Acquire)).unwrap();
        });
        drop(Worker {
            cancelled: Arc::clone(&cancelled),
            playback_cancelled: Arc::clone(&playback_cancelled),
            requests: requests.clone(),
            replies: replies.clone(),
            thread: Some(thread),
        });
        assert!(cancelled.load(Ordering::Acquire));
        assert!(playback_cancelled.load(Ordering::Acquire));
        assert!(requests.is_closed());
        assert!(replies.is_closed());
        assert_eq!(finished.try_recv(), Ok(true));
    }
}
