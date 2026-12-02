//! Native `YouTube` liked-video screen and its worker interpreter.
//! screen: docs/screens/youtube-library.screen.md

mod state;

use crate::{
    appearance::{Appearance, Interaction, Item},
    launch::Theme,
};
use gpui::{
    Bounds, Context, FocusHandle, Image, ImageFormat, Render, Role, ScrollStrategy,
    UniformListScrollHandle, Window, WindowBounds, WindowOptions, div, img, prelude::*, px, size,
    uniform_list,
};
use state::{Action, Model, Status};
pub use state::{YouTubeReply, YouTubeRequest, YouTubeVideo};
use std::{cell::RefCell, collections::HashMap, error::Error, rc::Rc, sync::Arc, time::Instant};
use yaai_i18n::{Formatters, Locale, Message};
use yaai_sample_library::Key;

/// Network callback owned by the composition root.
type Thumbnail = Arc<dyn Fn(&str) -> Option<Vec<u8>> + Send + Sync>;

/// Native window resources and its renderer-independent presentation.
struct Library {
    /// Screen model.
    model: Model,
    /// Single-session worker inbox.
    requests: async_channel::Sender<YouTubeRequest>,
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
        self.model.start(&request);
        if matches!(request, YouTubeRequest::Page(_) | YouTubeRequest::SignOut) {
            self.images.clear();
        }
        if self.requests.try_send(request).is_err() {
            let _ = self.model.receive(YouTubeReply::Failed, now_at_boundary());
        }
        cx.notify();
    }

    /// Apply the completed result, and schedule the next allowed poll.
    fn receive(&mut self, reply: YouTubeReply, cx: &mut Context<'_, Self>) {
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
                let _ = this.update(cx, |this, cx| {
                    if this
                        .model
                        .deadline
                        .is_none_or(|deadline| now_at_boundary() >= deadline)
                    {
                        this.receive(YouTubeReply::Expired, cx);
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
            self.model.focus = index;
            match action {
                Action::Open(url) => cx.open_url(&url),
                Action::Request(request) => self.submit(request, cx),
            }
            cx.notify();
        }
    }

    /// Interpret six-button remote input.
    fn key(&mut self, key: Key, window: &mut Window, cx: &mut Context<'_, Self>) {
        match key {
            Key::Up => self.model.focus = self.model.focus.saturating_sub(1),
            Key::Down => {
                self.model.focus = self
                    .model
                    .focus
                    .saturating_add(1)
                    .min(self.model.count().saturating_sub(1));
            }
            Key::Ok => self.activate(self.model.focus, cx),
            Key::Back => window.remove_window(),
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
                    if matches!(self.model.status, Status::Ready) =>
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
            .role(Role::Button)
            .aria_label(name.clone())
            .when(focused, StatefulInteractiveElement::aria_active_descendant)
            .flex()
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
            .child(name)
            .on_click(cx.listener(move |this, _, _, cx| this.activate(index, cx)))
            .into_any_element()
    }
}

impl Render for Library {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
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
            .children(
                self.status()
                    .map(|status| div().id("youtube-status").role(Role::Status).child(status)),
            )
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
    }
}

/// Open the `YouTube` proof of concept and process session requests on one background worker.
///
/// # Errors
/// Returns a worker startup or native window creation failure.
pub fn run_youtube(
    worker: impl FnMut(YouTubeRequest) -> YouTubeReply + Send + 'static,
    thumbnail: impl Fn(&str) -> Option<Vec<u8>> + Send + Sync + 'static,
) -> Result<(), Box<dyn Error>> {
    let (requests, inbox) = async_channel::bounded(1);
    let (outbox, replies) = async_channel::bounded(1);
    let mut worker = worker;
    let _worker = std::thread::Builder::new()
        .name("youtube-session".into())
        .spawn(move || {
            while let Ok(request) = inbox.recv_blocking() {
                if outbox.send_blocking(worker(request)).is_err() {
                    break;
                }
            }
        })?;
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
                            .update(cx, |this: &mut Library, cx| this.receive(reply, cx))
                            .is_err()
                        {
                            break;
                        }
                    }
                })
                .detach();
                Library {
                    model: Model::default(),
                    requests,
                    formats,
                    focus,
                    scroll: UniformListScrollHandle::new(),
                    images: HashMap::new(),
                    thumbnail: Arc::new(thumbnail),
                    appearance: Appearance::new(Theme::Hearth, false),
                }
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

/// Sample monotonic time at the native event boundary and pass it to pure update.
#[expect(
    clippy::disallowed_methods,
    reason = "BP-RUST-075: the native interpreter supplies the model clock"
)]
fn now_at_boundary() -> Instant {
    Instant::now()
}
