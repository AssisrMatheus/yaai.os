//! Native `YouTube` sign-in and Home screens and their worker interpreter.
//! screen: docs/screens/youtube-library.screen.md
//! screen: docs/screens/youtube-home.screen.md

mod home;
mod overlay;
mod playback;
mod protocol;
mod state;
pub use playback::{
    YouTubePlayback, YouTubePlaybackControl, YouTubePlaybackGeneration, YouTubePlayer,
    YouTubeTransportState,
};

use crate::appearance::{Appearance, Interaction, Item};
use crate::control::NativeControl as _;
use gpui::{
    AnyElement, Bounds, Context, FocusHandle, Image, ImageFormat, Render, Role, ScrollHandle,
    ScrollStrategy, SharedString, Toggled, UniformListScrollHandle, Window, WindowBounds,
    WindowOptions, div, img, prelude::*, px, size, uniform_list,
};
use home::{Control, Home, Known, Line, Load, Notice, Part, Position, Service};
pub use protocol::{
    Branding, PageToken, Rating, VideoId, YouTubeCollection, YouTubeComment, YouTubeReply,
    YouTubeRequest, YouTubeVideo,
};
use protocol::{Effect, Ticket};
use state::{Model, Screen, Session, Status};
use std::{
    cell::RefCell,
    collections::{HashMap, VecDeque},
    error::Error,
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Instant,
};
use vision_components::Mode;
use yaai_i18n::{Formatters, Locale, Message};
use yaai_sample_library::Key;

/// Network callback owned by the composition root.
type Thumbnail = Arc<dyn Fn(&str) -> Option<Vec<u8>> + Send + Sync>;

/// Operations the worker may hold before new submissions fail locally (BP-TEA-006).
const QUEUE: usize = 16;

/// Thumbnails kept before the cache starts over; visible rows reload on demand.
const IMAGE_LIMIT: usize = 256;

/// Lines above the scrolled video list: the tabs and the service toggles.
const FIXED_LINES: usize = 2;

/// One request with the identity its reply must echo.
#[derive(Debug)]
struct Envelope {
    /// Session generation; the worker skips requests of an earlier session.
    epoch: u64,
    /// Identity echoed with the reply.
    ticket: Ticket,
    /// Operation to perform.
    request: YouTubeRequest,
}

/// Load state of one thumbnail.
#[derive(Debug, Clone)]
enum Artwork {
    /// Requested and not yet answered.
    Pending,
    /// Decoded image.
    Ready(Arc<Image>),
    /// Unavailable; the next candidate is tried.
    Missing,
}

/// Visual and accessible state of one control.
#[derive(Debug, Clone)]
struct Face {
    /// Visible text.
    label: SharedString,
    /// Accessible name, containing the visible text.
    name: SharedString,
    /// Accessible role.
    role: Role,
    /// Selected tab.
    selected: Option<bool>,
    /// Toggle state.
    toggled: Option<bool>,
    /// Whether the content the control reveals is shown.
    expanded: Option<bool>,
    /// Activation is not currently possible.
    disabled: bool,
}

/// Native window resources and the renderer-independent session.
struct YouTube {
    /// Screen routing and models.
    session: Session,
    /// Single-session worker inbox.
    requests: async_channel::Sender<Envelope>,
    /// Current session generation shared with the worker.
    epoch: Arc<AtomicU64>,
    /// Per-playback cancellation; does not dispose the authenticated worker.
    playback_cancelled: Arc<AtomicBool>,
    /// Bounded native picture and transport endpoints.
    playback: YouTubePlayback,
    /// Transport values and transient pointer state for this activation.
    overlay: overlay::Overlay,
    /// Cancelled when playback ends or the inactivity deadline changes.
    hide_controls: Option<gpui::Task<()>>,
    /// Current native picture, released when playback ends.
    picture: Option<Arc<gpui::RenderImage>>,
    /// Interface locale.
    locale: Locale,
    /// Localised number and message formatting.
    formats: Formatters,
    /// Native input focus.
    focus: FocusHandle,
    /// Scroll position of the video list.
    scroll: UniformListScrollHandle,
    /// Scroll position of the expanded comments.
    comments_scroll: ScrollHandle,
    /// Thumbnail cache, including pending and unavailable images.
    images: HashMap<String, Artwork>,
    /// Thumbnail loader for visible rows.
    thumbnail: Thumbnail,
    /// Active palette.
    appearance: Appearance,
    /// Last window title set, so a screen change retitles the window once.
    window_title: String,
}

impl YouTube {
    /// Render one message in the interface locale.
    fn text(&mut self, message: &Message<'_>) -> SharedString {
        message
            .render(self.locale, &mut self.formats)
            .unwrap_or_default()
            .into()
    }

    /// Interpret effects from one update, feeding local send failures back in order.
    fn apply(&mut self, effects: Vec<Effect>, window: &mut Window, cx: &mut Context<'_, Self>) {
        let mut queue = VecDeque::from(effects);
        while let Some(effect) = queue.pop_front() {
            match effect {
                Effect::Send(ticket, request) => {
                    if matches!(request, YouTubeRequest::Play { .. }) {
                        self.playback_cancelled.store(false, Ordering::Release);
                        let _ = self.playback.generation.fetch_add(1, Ordering::AcqRel);
                    }
                    let envelope = Envelope {
                        epoch: self.epoch.load(Ordering::Acquire),
                        ticket,
                        request,
                    };
                    if let Err(error) = self.requests.try_send(envelope) {
                        let envelope = error.into_inner();
                        queue.extend(self.session.rejected(
                            ticket,
                            &envelope.request,
                            now_at_boundary(),
                        ));
                    }
                }
                Effect::Open(url) => cx.open_url(&url),
                Effect::Control(control) => {
                    self.reveal_controls(cx);
                    let _ = self.playback.send(control);
                }
                Effect::CancelPlayback => self.playback_cancelled.store(true, Ordering::Release),
                Effect::Reset => {
                    let _ = self.epoch.fetch_add(1, Ordering::AcqRel);
                    self.playback_cancelled.store(true, Ordering::Release);
                    self.images.clear();
                }
                Effect::Close => window.remove_window(),
            }
        }
        if !self.playing() {
            self.hide_controls = None;
            self.overlay = overlay::Overlay::default();
            self.discard_picture(window);
        }
        self.reveal();
        cx.notify();
    }

    /// Whether the native player owns the screen.
    fn playing(&self) -> bool {
        matches!(&self.session.screen, Screen::Home(home) if home.playing)
    }

    /// Release the last native picture from this window's atlas.
    fn discard_picture(&mut self, window: &mut Window) {
        if let Some(picture) = self.picture.take() {
            let _ = window.drop_image(picture); // The image belongs to this window; discard its atlas entry.
        }
    }

    /// Title of the video whose playback was activated.
    fn playing_title(&self) -> SharedString {
        let Screen::Home(home) = &self.session.screen else {
            return SharedString::default();
        };
        match home.focused() {
            Some(Control::Video(index, _)) => home
                .feed()
                .videos
                .get(index)
                .map(|video| SharedString::from(home.title(video).to_owned()))
                .unwrap_or_default(),
            Some(
                Control::Tab(_)
                | Control::Toggle(_)
                | Control::SignOut
                | Control::More
                | Control::Retry
                | Control::Comment(_),
            )
            | None => SharedString::default(),
        }
    }

    /// The native picture with transport input, or the opening status until the first picture.
    fn playback_view(&mut self, window: &Window, cx: &mut Context<'_, Self>) -> AnyElement {
        let paint = self.appearance.paint("", Item::default());
        let title = self.playing_title();
        div()
            .id("youtube-playback")
            .aria_label(title.clone())
            .bg(self.appearance.canvas)
            .text_color(paint.text)
            .track_focus(&self.focus)
            .size_full()
            .on_key_down(cx.listener(|this, key: &gpui::KeyDownEvent, window, cx| {
                if matches!(key.keystroke.key.as_str(), "q" | "menu" | "contextmenu") {
                    this.toggle_quality(cx);
                } else if let Some(key) = crate::view::remote(&key.keystroke.key)
                    && !this.quality_key(key, cx)
                {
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

    /// Apply a worker result and schedule the next allowed poll.
    fn receive(
        &mut self,
        ticket: Ticket,
        reply: YouTubeReply,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let now = now_at_boundary();
        let polling = matches!(&self.session.screen, Screen::Library(_));
        let effects = self.session.receive(ticket, reply, now);
        self.apply(effects, window, cx);
        if let Some(delay) = self.session.polling(now).filter(|_| polling) {
            let timer = cx.background_executor().timer(delay);
            cx.spawn_in(window, async move |this, cx| {
                timer.await;
                let _ = this.update_in(cx, |this, window, cx| {
                    let effects = this.session.poll(now_at_boundary());
                    this.apply(effects, window, cx);
                });
            })
            .detach();
        }
    }

    /// Keep the focused line in view.
    fn reveal(&self) {
        let Screen::Home(home) = &self.session.screen else {
            return;
        };
        if home.thread.is_some() {
            self.comments_scroll.scroll_to_item(home.focus.line);
        } else if let Some(line) = home.focus.line.checked_sub(FIXED_LINES) {
            self.scroll.scroll_to_item(line, ScrollStrategy::Nearest);
        }
    }

    /// Interpret six-button remote input.
    fn key(&mut self, key: Key, window: &mut Window, cx: &mut Context<'_, Self>) {
        let effects = self.session.key(key);
        self.apply(effects, window, cx);
    }

    /// Activate a Home control under the pointer.
    fn click(&mut self, position: Position, window: &mut Window, cx: &mut Context<'_, Self>) {
        let effects = self.session.click(position);
        self.apply(effects, window, cx);
    }

    /// The first loadable thumbnail among the candidates, requesting the next unknown one.
    fn artwork(
        &mut self,
        candidates: [Option<String>; 2],
        cx: &mut Context<'_, Self>,
    ) -> Option<Arc<Image>> {
        for url in candidates.into_iter().flatten() {
            match self.images.get(&url) {
                Some(Artwork::Ready(image)) => return Some(Arc::clone(image)),
                Some(Artwork::Pending) => return None,
                Some(Artwork::Missing) => {}
                None => {
                    self.load(url, cx);
                    return None;
                }
            }
        }
        None
    }

    /// Fetch one thumbnail off the UI thread.
    fn load(&mut self, url: String, cx: &mut Context<'_, Self>) {
        if self.images.len() >= IMAGE_LIMIT {
            self.images.clear();
        }
        let _ = self.images.insert(url.clone(), Artwork::Pending);
        let load = Arc::clone(&self.thumbnail);
        let source = url.clone();
        let pending = cx.background_executor().spawn(async move {
            load(&source).map(|bytes| Arc::new(Image::from_bytes(ImageFormat::Jpeg, bytes)))
        });
        cx.spawn(async move |this, cx| {
            let image = pending.await;
            let _ = this.update(cx, |this, cx| {
                if let Some(entry) = this.images.get_mut(&url) {
                    *entry = image.map_or(Artwork::Missing, Artwork::Ready);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// The live status of the screen on display.
    fn status(&mut self) -> Option<SharedString> {
        let message = match &self.session.screen {
            Screen::Library(model) => library_status(model)?,
            Screen::Home(home) => home_status(home)?,
        };
        message
            .render(self.locale, &mut self.formats)
            .ok()
            .map(SharedString::from)
    }

    /// Render one control shared by remote, pointer and assistive technology.
    fn control(
        &mut self,
        id: (&'static str, usize),
        face: Face,
        position: Option<Position>,
        on_activate: impl Fn(&mut Self, &mut Window, &mut Context<'_, Self>) + 'static,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let focused = self.focused(position);
        let paint = self.appearance.paint(
            &face.name,
            Item {
                index: position.map_or(0, |position| position.column),
                count: 1,
                interaction: if face.disabled {
                    Interaction::Unavailable
                } else if focused {
                    Interaction::Focused
                } else {
                    Interaction::Enabled
                },
                selected: face.selected.or(face.toggled).unwrap_or_default(),
                ..Item::default()
            },
        );
        div()
            .id(id)
            .aria_label(face.name)
            .when_some(face.selected, StatefulInteractiveElement::aria_selected)
            .when_some(face.expanded, StatefulInteractiveElement::aria_expanded)
            .when_some(face.toggled, |control, toggled| {
                control.aria_toggled(Toggled::from(toggled))
            })
            .when(focused, StatefulInteractiveElement::aria_active_descendant)
            .flex_none()
            .px_4()
            .py_2()
            .bg(paint.surface)
            .text_color(paint.text)
            .border(if focused {
                self.appearance.metrics.control
            } else {
                self.appearance.metrics.rest
            })
            .border_color(paint.edge)
            .rounded(px(paint.radius))
            .flex()
            .items_center()
            .gap_2()
            .when(face.disabled, |el| {
                el.opacity(self.appearance.metrics.disabled_opacity)
            })
            .when_some(face.selected.or(face.toggled), |el, selected| {
                el.child(self.appearance.metrics.selection_mark(selected, paint.mark))
            })
            .child(face.label)
            .activate(
                face.role,
                !face.disabled,
                cx.listener(move |this, _, window, cx| on_activate(this, window, cx)),
            )
            .into_any_element()
    }

    /// Render a Home control that focuses and activates its position.
    fn positioned(
        &mut self,
        id: (&'static str, usize),
        face: Face,
        position: Position,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        self.control(
            id,
            face,
            Some(position),
            move |this, window, cx| this.click(position, window, cx),
            cx,
        )
    }

    /// Whether this Home position holds focus.
    fn focused(&self, position: Option<Position>) -> bool {
        match &self.session.screen {
            Screen::Home(home) => position == Some(home.focus),
            Screen::Library(_) => true,
        }
    }

    /// Render one line below the fixed controls.
    fn line(&mut self, index: usize, cx: &mut Context<'_, Self>) -> AnyElement {
        let Screen::Home(home) = &self.session.screen else {
            return div().into_any_element();
        };
        let line = home.lines().get(index).copied();
        match line {
            Some(Line::Video(video)) => self.video(index, video, cx),
            Some(Line::Comment(comment)) => self.comment(index, comment, cx),
            Some(Line::More) => {
                let label = if home.thread.is_some() {
                    self.text(&Message::YouTubeMoreComments)
                } else {
                    self.text(&Message::YouTubeMore)
                };
                let disabled = self.loading();
                self.single(index, label, disabled, cx)
            }
            Some(Line::Retry) => {
                let label = self.text(&Message::YouTubeRetry);
                self.single(index, label, false, cx)
            }
            Some(Line::Tabs | Line::Services) | None => div().into_any_element(),
        }
    }

    /// Whether the collection or thread on display is loading.
    fn loading(&self) -> bool {
        let Screen::Home(home) = &self.session.screen else {
            return false;
        };
        home.thread
            .as_ref()
            .map_or(home.feed().load, |thread| thread.load)
            == Load::Loading
    }

    /// A line holding one button.
    fn single(
        &mut self,
        index: usize,
        label: SharedString,
        disabled: bool,
        cx: &mut Context<'_, Self>,
    ) -> AnyElement {
        let face = Face {
            name: label.clone(),
            label,
            role: Role::Button,
            selected: None,
            toggled: None,
            expanded: None,
            disabled,
        };
        let position = Position {
            line: index,
            column: 0,
        };
        div()
            .h(gpui::rems(9.))
            .flex()
            .items_center()
            .child(self.positioned(("youtube-line", index), face, position, cx))
            .into_any_element()
    }

    /// One comment, focusable so the remote can read through the thread.
    fn comment(&mut self, index: usize, comment: usize, cx: &mut Context<'_, Self>) -> AnyElement {
        let Screen::Home(home) = &self.session.screen else {
            return div().into_any_element();
        };
        let Some(entry) = home
            .thread
            .as_ref()
            .and_then(|thread| thread.comments.get(comment))
            .cloned()
        else {
            return div().into_any_element();
        };
        let text = self.text(&Message::YouTubeComment {
            author: &entry.author,
            text: &entry.text,
        });
        let position = Position {
            line: index,
            column: 0,
        };
        let focused = self.focused(Some(position));
        let paint = self.appearance.paint(
            &text,
            Item {
                index: comment,
                interaction: if focused {
                    Interaction::Focused
                } else {
                    Interaction::Enabled
                },
                ..Item::default()
            },
        );
        div()
            .id(("youtube-comment", comment))
            .aria_label(text.clone())
            .when(focused, StatefulInteractiveElement::aria_active_descendant)
            .w_full()
            .p_4()
            .bg(paint.surface)
            .text_color(paint.text)
            .border(if focused {
                self.appearance.metrics.control
            } else {
                self.appearance.metrics.rest
            })
            .border_color(paint.edge)
            .rounded(px(paint.radius))
            .child(text)
            .activate(
                Role::ListItem,
                true,
                cx.listener(move |this, _, window, cx| this.click(position, window, cx)),
            )
            .into_any_element()
    }

    /// One video: artwork, title and its five controls.
    fn video(&mut self, index: usize, video: usize, cx: &mut Context<'_, Self>) -> AnyElement {
        let Screen::Home(home) = &self.session.screen else {
            return div().into_any_element();
        };
        let Some(item) = home.feed().videos.get(video).cloned() else {
            return div().into_any_element();
        };
        let title = home.title(&item).to_owned();
        let candidates = home.artwork(&item).map(|url| url.map(str::to_owned));
        let known = home.known(&item.id);
        let rating = home.rating(&item.id);
        let saved = home.saved(&item.id);
        let expanded = home.thread.is_some();
        let checking = !matches!(known, Some(Known::Confirmed { .. } | Known::Failed));
        let artwork = self.artwork(candidates, cx);
        let parts = Part::ALL.map(|part| {
            let (label, name, toggled) = match part {
                Part::Play => (
                    Message::YouTubePlay,
                    Message::YouTubePlayVideo { title: &title },
                    None,
                ),
                Part::Like => (
                    Message::YouTubeLike,
                    Message::YouTubeLikeVideo { title: &title },
                    Some(rating == Some(Rating::Like)),
                ),
                Part::Dislike => (
                    Message::YouTubeDislike,
                    Message::YouTubeDislikeVideo { title: &title },
                    Some(rating == Some(Rating::Dislike)),
                ),
                Part::WatchLater => (
                    Message::YouTubeWatchLater,
                    Message::YouTubeWatchLaterVideo { title: &title },
                    Some(saved == Some(true)),
                ),
                Part::Comments => (
                    Message::YouTubeComments,
                    Message::YouTubeCommentsVideo { title: &title },
                    None,
                ),
            };
            (part, label, name, toggled)
        });
        let mut controls = Vec::with_capacity(parts.len());
        for (column, (part, label, name, toggled)) in parts.into_iter().enumerate() {
            let face = Face {
                label: self.text(&label),
                name: self.text(&name),
                role: Role::Button,
                selected: None,
                toggled,
                expanded: (part == Part::Comments).then_some(expanded),
                disabled: toggled.is_some() && checking,
            };
            let id = (
                "youtube-control",
                video.saturating_mul(Part::ALL.len()).saturating_add(column),
            );
            controls.push(self.positioned(
                id,
                face,
                Position {
                    line: index,
                    column,
                },
                cx,
            ));
        }
        self.video_row(video, title, artwork, controls)
    }

    /// Keep the artwork's footprint stable while the thumbnail loads.
    fn video_row(
        &self,
        video: usize,
        title: String,
        artwork: Option<Arc<Image>>,
        controls: Vec<AnyElement>,
    ) -> AnyElement {
        div()
            .id(("youtube-video", video))
            .control(Role::Group)
            .aria_label(SharedString::from(title.clone()))
            .flex()
            .w_full()
            .items_center()
            .gap_4()
            .h(gpui::rems(9.))
            .child(
                div()
                    .flex_none()
                    .w(gpui::rems(14.))
                    .h(gpui::rems(7.875))
                    .rounded(self.appearance.metrics.artwork)
                    .overflow_hidden()
                    .bg(self.appearance.panel)
                    .children(
                        artwork.map(|image| {
                            img(image).size_full().object_fit(gpui::ObjectFit::Contain)
                        }),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .truncate()
                            .text_size(self.appearance.metrics.body.size)
                            .child(title),
                    )
                    .child(div().flex().gap_2().children(controls)),
            )
            .into_any_element()
    }

    /// Collection tabs and service toggles.
    fn header(&mut self, cx: &mut Context<'_, Self>) -> Vec<AnyElement> {
        let Screen::Home(home) = &self.session.screen else {
            return Vec::new();
        };
        let active = home.active;
        let toggles = [home.dearrow, home.sponsor_block];
        let mut tabs = Vec::with_capacity(YouTubeCollection::ALL.len());
        for (column, collection) in YouTubeCollection::ALL.into_iter().enumerate() {
            let label = self.text(&Message::YouTubeCollection {
                collection: collection_key(collection),
            });
            let face = Face {
                name: label.clone(),
                label,
                role: Role::Tab,
                selected: Some(collection == active),
                toggled: None,
                expanded: None,
                disabled: false,
            };
            tabs.push(self.positioned(
                ("youtube-tab", column),
                face,
                Position { line: 0, column },
                cx,
            ));
        }
        let mut switches = Vec::with_capacity(toggles.len());
        for (column, (service, on)) in [Service::DeArrow, Service::SponsorBlock]
            .into_iter()
            .zip(toggles)
            .enumerate()
        {
            let label = self.text(&Message::YouTubeService {
                service: match service {
                    Service::DeArrow => "dearrow",
                    Service::SponsorBlock => "sponsor-block",
                },
                state: if on { "on" } else { "off" },
            });
            let face = Face {
                name: label.clone(),
                label,
                role: Role::Switch,
                selected: None,
                toggled: Some(on),
                expanded: None,
                disabled: false,
            };
            switches.push(self.positioned(
                ("youtube-service", column),
                face,
                Position { line: 1, column },
                cx,
            ));
        }
        let label = self.text(&Message::YouTubeSignOut);
        switches.push(self.positioned(
            ("youtube-sign-out", 0),
            Face {
                name: label.clone(),
                label,
                role: Role::Button,
                selected: None,
                toggled: None,
                expanded: None,
                disabled: false,
            },
            Position {
                line: 1,
                column: toggles.len(),
            },
            cx,
        ));
        let collections = self.text(&Message::YouTubeCollections);
        let services = self.text(&Message::YouTubeServices);
        vec![
            div()
                .id("youtube-collections")
                .control(Role::TabList)
                .aria_label(collections)
                .flex()
                .gap_2()
                .flex_wrap()
                .children(tabs)
                .into_any_element(),
            div()
                .id("youtube-services")
                .control(Role::Group)
                .aria_label(services)
                .flex()
                .gap_2()
                .flex_wrap()
                .children(switches)
                .into_any_element(),
        ]
    }

    /// The single sign-in control.
    fn sign_in(&mut self, cx: &mut Context<'_, Self>) -> Option<AnyElement> {
        let Screen::Library(model) = &self.session.screen else {
            return None;
        };
        if !model.actionable() {
            return None;
        }
        let message = match model.status {
            Status::Code(..) => Message::YouTubeOpenVerification,
            Status::Failed | Status::Expired | Status::Denied => Message::YouTubeRetry,
            Status::SignedOut | Status::Working | Status::Configuration => Message::YouTubeSignIn,
        };
        let label = self.text(&message);
        let face = Face {
            name: label.clone(),
            label,
            role: Role::Button,
            selected: None,
            toggled: None,
            expanded: None,
            disabled: false,
        };
        Some(self.control(
            ("youtube-sign-in", 0),
            face,
            None,
            |this, window, cx| {
                let effects = this.session.activate();
                this.apply(effects, window, cx);
            },
            cx,
        ))
    }
    /// Project either the comment thread or the virtualised video collection.
    fn body(&mut self, lines: usize, thread: bool, cx: &mut Context<'_, Self>) -> AnyElement {
        let owner = cx.entity();
        if thread {
            let rows: Vec<AnyElement> = (0..lines).map(|index| self.line(index, cx)).collect();
            div()
                .id("youtube-comments")
                .control(Role::List)
                .flex()
                .flex_col()
                .gap_2()
                .flex_1()
                .overflow_y_scroll()
                .track_scroll(&self.comments_scroll)
                .children(rows)
                .into_any_element()
        } else {
            uniform_list(
                "youtube-videos",
                lines.saturating_sub(FIXED_LINES),
                move |range, _, cx| {
                    owner.update(cx, |this, cx| {
                        range
                            .map(|index| this.line(index.saturating_add(FIXED_LINES), cx))
                            .collect()
                    })
                },
            )
            .track_scroll(&self.scroll)
            .flex_1()
            .into_any_element()
        }
    }
}

impl Render for YouTube {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let paint = self.appearance.paint("", Item::default());
        let window_title = self.text(&match self.session.screen {
            Screen::Library(_) => Message::YouTubeTitle,
            Screen::Home(_) => Message::YouTubeHomeTitle,
        });
        if self.window_title != window_title.as_ref() {
            window.set_window_title(&window_title);
            self.window_title = window_title.to_string();
        }
        if self.playing() {
            return self.playback_view(window, cx);
        }
        let (heading, lines, thread) = match &self.session.screen {
            Screen::Library(_) => (window_title.clone(), 0, false),
            Screen::Home(home) => {
                let heading = match &home.thread {
                    Some(thread) => Message::YouTubeCommentsVideo {
                        title: &thread.title,
                    }
                    .render(self.locale, &mut self.formats)
                    .unwrap_or_default()
                    .into(),
                    None => Message::YouTubeCollectionTitle {
                        collection: collection_key(home.active),
                    }
                    .render(self.locale, &mut self.formats)
                    .unwrap_or_default()
                    .into(),
                };
                (heading, home.lines().len(), home.thread.is_some())
            }
        };
        let header = if thread { Vec::new() } else { self.header(cx) };
        let sign_in = self.sign_in(cx);
        let body =
            matches!(self.session.screen, Screen::Home(_)).then(|| self.body(lines, thread, cx));
        div()
            .id("youtube")
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .flex_col()
            .px(px(f32::from(window.viewport_size().width) * 0.05))
            .py(px(f32::from(window.viewport_size().height) * 0.05))
            .gap_3()
            .when(matches!(self.session.screen, Screen::Library(_)), |root| {
                root.justify_center().items_start()
            })
            .bg(self.appearance.canvas)
            .text_color(paint.text)
            .on_key_down(cx.listener(|this, key: &gpui::KeyDownEvent, window, cx| {
                if let Some(key) = crate::view::remote(&key.keystroke.key) {
                    this.key(key, window, cx);
                }
            }))
            .children(header)
            .child(
                div()
                    .id("youtube-heading")
                    .control(Role::Heading)
                    .aria_level(1)
                    .text_size(self.appearance.metrics.heading.size)
                    .font_weight(self.appearance.metrics.heading.weight)
                    .child(heading),
            )
            .children(self.status().map(|status| {
                div()
                    .id("youtube-status")
                    .control(Role::Status)
                    .text_color(self.appearance.secondary)
                    .child(status)
            }))
            .children(sign_in)
            .children(body)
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

/// Deliver worker results to the owning window until it closes.
fn subscribe_replies(
    replies: async_channel::Receiver<(Ticket, YouTubeReply)>,
    window: &mut Window,
    cx: &mut Context<'_, YouTube>,
) {
    cx.spawn_in(window, async move |owner, cx| {
        while let Ok((ticket, reply)) = replies.recv().await {
            if owner
                .update_in(cx, |this: &mut YouTube, window, cx| {
                    this.receive(ticket, reply, window, cx);
                })
                .is_err()
            {
                break;
            }
        }
    })
    .detach();
}

/// Bind the bounded native picture stream to its owning window and discard stale activations.
fn subscribe_frames(
    playback: &YouTubePlayback,
    window: &mut Window,
    cx: &mut Context<'_, YouTube>,
) {
    let samples = playback.samples.clone();
    cx.spawn(async move |owner, cx| {
        while let Ok((generation, state)) = samples.recv().await {
            if owner
                .update(cx, |this, cx| {
                    if this.playing()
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
    cx.spawn_in(window, async move |owner, cx| {
        while let Ok(picture) = frames.recv().await {
            if owner
                .update_in(cx, |this: &mut YouTube, window, cx| {
                    if this.playing()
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

/// Select argument naming a collection in messages.
fn collection_key(collection: YouTubeCollection) -> &'static str {
    match collection {
        YouTubeCollection::Home => "home",
        YouTubeCollection::History => "history",
        YouTubeCollection::Trending => "trending",
        YouTubeCollection::WatchLater => "watch-later",
    }
}

/// Status line for sign-in; restoring a saved session announces Home loading.
fn library_status(model: &Model) -> Option<Message<'_>> {
    Some(match &model.status {
        Status::Code(url, code) => Message::YouTubeCode { url, code },
        Status::Working if model.request == YouTubeRequest::Restore => {
            Message::YouTubeLoading { collection: "home" }
        }
        Status::Working => Message::YouTubeAuthorizing,
        Status::Failed => Message::YouTubeFailed,
        Status::Expired => Message::YouTubeExpired,
        Status::Denied => Message::YouTubeDenied,
        Status::Configuration => Message::YouTubeConfiguration,
        Status::SignedOut => return None,
    })
}

/// Status line for Home: playback, then the latest outcome, then the request on display.
fn home_status(home: &Home) -> Option<Message<'static>> {
    if home.playing {
        return Some(Message::YouTubePlaying);
    }
    match home.notice {
        Some(Notice::PlaybackFailed) => return Some(Message::YouTubePlaybackFailed),
        Some(Notice::WriteFailed) => return Some(Message::YouTubeWriteFailed),
        None => {}
    }
    if let Some(thread) = &home.thread {
        return match thread.load {
            Load::Loading if thread.comments.is_empty() => Some(Message::YouTubeCommentsLoading),
            Load::Ready if thread.comments.is_empty() => Some(Message::YouTubeCommentsEmpty),
            Load::Disabled => Some(Message::YouTubeCommentsDisabled),
            Load::Failed => Some(Message::YouTubeFailed),
            Load::Idle | Load::Loading | Load::Ready => None,
        };
    }
    let feed = home.feed();
    let collection = collection_key(home.active);
    match feed.load {
        Load::Loading => return Some(Message::YouTubeLoading { collection }),
        Load::Ready if feed.videos.is_empty() => return Some(Message::YouTubeEmpty { collection }),
        Load::Failed => return Some(Message::YouTubeFailed),
        Load::Idle | Load::Ready | Load::Disabled => {}
    }
    match home.focused() {
        Some(Control::Video(index, _)) => feed
            .videos
            .get(index)
            .filter(|video| home.known(&video.id) == Some(Known::Failed))
            .map(|_| Message::YouTubeAccountFailed),
        Some(
            Control::Tab(_)
            | Control::Toggle(_)
            | Control::SignOut
            | Control::More
            | Control::Retry
            | Control::Comment(_),
        )
        | None => None,
    }
}

/// Open the `YouTube` proof of concept and process session requests on one background worker.
///
/// The worker owns credentials and every provider call; it answers each request with exactly one reply.
///
/// # Errors
/// Returns a worker startup or native window creation failure.
pub fn run_youtube(
    mode: Mode,
    playback: YouTubePlayback,
    worker: impl FnMut(YouTubeRequest, &AtomicBool) -> YouTubeReply + Send + 'static,
    thumbnail: impl Fn(&str) -> Option<Vec<u8>> + Send + Sync + 'static,
) -> Result<(), Box<dyn Error>> {
    let (requests, inbox) = async_channel::bounded::<Envelope>(QUEUE);
    let (outbox, replies) = async_channel::bounded::<(Ticket, YouTubeReply)>(QUEUE);
    let cancelled = Arc::new(AtomicBool::new(false));
    let playback_cancelled = Arc::new(AtomicBool::new(false));
    let epoch = Arc::new(AtomicU64::new(0));
    let worker_cancelled = Arc::clone(&cancelled);
    let worker_playback_cancelled = Arc::clone(&playback_cancelled);
    let worker_epoch = Arc::clone(&epoch);
    let mut worker = worker;
    let thread = std::thread::Builder::new()
        .name("youtube-session".into())
        .spawn(move || {
            while let Ok(envelope) = inbox.recv_blocking() {
                if worker_cancelled.load(Ordering::Acquire) {
                    break;
                }
                // NOTE: work queued by an earlier session is dropped unanswered; its screen state is gone.
                if envelope.epoch != worker_epoch.load(Ordering::Acquire) {
                    continue;
                }
                let cancellation = if matches!(envelope.request, YouTubeRequest::Play { .. }) {
                    &worker_playback_cancelled
                } else {
                    &worker_cancelled
                };
                let reply = worker(envelope.request, cancellation);
                if outbox.send_blocking((envelope.ticket, reply)).is_err() {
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
                size(px(1280.), px(720.)),
                cx,
            ))),
            ..WindowOptions::default()
        };
        if let Err(error) = cx.open_window(options, move |window, cx| {
            cx.new(|cx| {
                let focus = cx.focus_handle();
                window.focus(&focus, cx);
                subscribe_replies(replies, window, cx);
                subscribe_frames(&playback, window, cx);
                let mut youtube = YouTube {
                    session: Session::default(),
                    requests,
                    epoch,
                    playback_cancelled,
                    playback,
                    picture: None,
                    overlay: overlay::Overlay::default(),
                    hide_controls: None,
                    locale: Locale::En,
                    formats: Formatters::new(),
                    focus,
                    scroll: UniformListScrollHandle::new(),
                    comments_scroll: ScrollHandle::new(),
                    images: HashMap::new(),
                    thumbnail: Arc::new(thumbnail),
                    appearance: Appearance::new(mode),
                    window_title: String::new(),
                };
                let effects = youtube.session.restore();
                youtube.apply(effects, window, cx);
                youtube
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
    requests: async_channel::Sender<Envelope>,
    /// Closing the outbox releases a worker whose last reply was not consumed.
    replies: async_channel::Receiver<(Ticket, YouTubeReply)>,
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
    //! Worker teardown, picture fitting and the Home status projection.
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
        let (requests, inbox) = async_channel::bounded::<Envelope>(1);
        let (_outbox, replies) = async_channel::bounded::<(Ticket, YouTubeReply)>(1);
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

    /// Home announces loading per collection, then an empty collection, in every declared locale.
    #[test]
    fn home_status_distinguishes_loading_and_empty() {
        let mut tickets = protocol::Tickets::default();
        let (mut home, effects) = Home::open(&mut tickets);
        assert_eq!(
            home_status(&home),
            Some(Message::YouTubeLoading { collection: "home" })
        );
        let Some(Effect::Send(ticket, _)) = effects.first() else {
            panic!("expected a page request");
        };
        let _ = home.receive(
            *ticket,
            YouTubeReply::Page {
                videos: Vec::new(),
                next: None,
            },
            &mut tickets,
        );
        let status = home_status(&home);
        assert_eq!(status, Some(Message::YouTubeEmpty { collection: "home" }));
        let mut formats = Formatters::new();
        for locale in Locale::ALL {
            let text = status.and_then(|message| message.render(locale, &mut formats).ok());
            assert!(text.is_some_and(|text| !text.is_empty()));
        }
    }
}
