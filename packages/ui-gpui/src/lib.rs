//! Desktop GPUI host for a renderer-independent sample library.
//! spec: docs/specs/gpui-adapter.spec.md
//! screen: docs/screens/sample-library.screen.md

mod appearance;
mod control;
mod host;
mod labels;
mod launch;
mod regions;
mod trace;
mod view;
mod youtube;
pub use youtube::{
    Branding, PageToken, Rating, VideoId, YouTubeCollection, YouTubeComment, YouTubePlayback,
    YouTubePlaybackControl, YouTubePlaybackGeneration, YouTubePlayer, YouTubeReply, YouTubeRequest,
    YouTubeTransportState, YouTubeVideo, run_youtube,
};

use appearance::{Appearance, Interaction, Item};
use control::NativeControl;
use gpui::{
    Bounds, Context, Entity, FocusHandle, Render, StyleRefinement, Window, WindowBounds,
    WindowOptions, div, prelude::*, px, size,
};
use host::{Command, Event, Host};
use labels::{Strings, locale};
pub use launch::Launch;
use regions::{Collection, Indicator, ROW, Row};
use std::{cell::RefCell, error::Error, num::NonZeroUsize, rc::Rc};
use trace::Trace;
use yaai_command_runner::{Cancellation, Outcome, Owner, Runner, TaskId};
use yaai_i18n::{Formatters, Locale, Message};
pub use yaai_sample_library::ResultKind as SaveResult;
use yaai_sample_library::{Effect, Language, Model, Msg, View};

/// The one retained instance's task owner.
const OWNER: Owner = Owner(1);

/// Compact portrait windows stack the list and settings in the same safe column.
fn stacked(bounds: gpui::Size<gpui::Pixels>) -> bool {
    bounds.width < bounds.height && bounds.width < px(672.)
}

/// Derive viewing density from available logical dimensions. The base font,
/// header, row hitboxes and focus rail all scale together on TV-sized outputs.
fn viewport(bounds: gpui::Size<gpui::Pixels>) -> (u16, NonZeroUsize) {
    let rem = (16u16..=64)
        .rev()
        .find(|rem| {
            bounds.height >= px(f32::from(rem.saturating_mul(45)))
                && bounds.width >= px(f32::from(rem.saturating_mul(72)))
        })
        .unwrap_or(16);
    let safe_height = gpui::relative(0.90).to_pixels(
        gpui::AbsoluteLength::Pixels(bounds.height),
        px(f32::from(rem)),
    );
    // Include room for the wrapped selector, live task status, task action and Back.
    let heading = rem.saturating_mul(7) / 2;
    let settings = if stacked(bounds) {
        rem.saturating_mul(16)
    } else {
        0
    };
    let reserve = heading.saturating_add(settings);
    let rows = (1u16..=256)
        .take_while(|n| {
            px(f32::from(
                n.saturating_mul(ROW)
                    .saturating_mul(rem)
                    .saturating_add(reserve),
            )) <= safe_height
        })
        .count();
    (rem, NonZeroUsize::new(rows).unwrap_or(NonZeroUsize::MIN))
}

/// Apply the viewport scale and deliver its visible capacity to the screen.
fn capacity(window: &mut Window) -> NonZeroUsize {
    let (rem, rows) = viewport(window.viewport_size());
    window.set_rem_size(px(f32::from(rem)));
    rows
}

/// Build translated option projections only for the model's visible range.
fn materialise(
    view: View,
    formats: &mut Formatters,
    strings: &Strings,
    previous: &[Row],
) -> Vec<Row> {
    view.materialised()
        .map(|index| {
            if let Some(row) = index
                .checked_sub(previous.first().map_or(0, |r| r.index))
                .and_then(|i| previous.get(i))
            {
                return row.clone();
            }
            Row {
                index,
                title: Message::SampleItemName {
                    number: i64::try_from(index.saturating_add(1)).unwrap_or(i64::MAX),
                }
                .render(strings.locale, formats)
                .map_or_else(|_| strings.item_title.clone(), Into::into),
            }
        })
        .collect()
}

/// Window runtime containing handles and the pure shell.
struct WindowView {
    /// Sole authoritative UI state.
    host: Host,
    /// Reusable locale formatters.
    formats: Formatters,
    /// Static shell strings for all supported locales.
    strings: [Strings; 3],
    /// Cached list of titles.
    collection: Entity<Collection>,
    /// Separately invalidated overlay.
    indicator: Entity<Indicator>,
    /// Native keyboard listener.
    focus: FocusHandle,
    /// Off-thread service adapter.
    runner: Runner<usize, SaveResult>,
    /// Window-local instrumentation.
    trace: Trace,
}

/// A window root that GPUI may request each frame. Cache the screen inside it.
struct Surface(Entity<WindowView>);

impl Render for Surface {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let owner = self.0.clone();
        let view = owner.read(cx);
        let language = view.host.title_context().0.tag();
        let root = div()
            .relative()
            .size_full()
            .id("library-window")
            .control(gpui::Role::Group)
            .a11y_synthetic_children(move |tree| tree.parent_node().set_language(language))
            .track_focus(&view.focus)
            .on_key_down(cx.listener(|this, key: &gpui::KeyDownEvent, window, cx| {
                if let Some(key) = view::remote(&key.keystroke.key) {
                    this.0.update(cx, |owner, cx| {
                        owner.dispatch(Event::Remote(key), window, cx);
                    });
                }
            }))
            .child(owner.clone().cached(StyleRefinement::default().size_full()));
        if view.host.gallery || !view.host.route.collection() {
            return root;
        }
        let data = view.host.screen.view();
        let rows = u16::try_from(data.end.saturating_sub(data.first)).unwrap_or(u16::MAX);
        let bounds = StyleRefinement::default()
            .absolute()
            .left(gpui::relative(0.05))
            .top(px(f32::from(window.viewport_size().height).mul_add(
                0.05,
                f32::from(gpui::rems(3.5).to_pixels(window.rem_size())),
            )))
            .w(gpui::relative(if stacked(window.viewport_size()) {
                0.90
            } else {
                0.54
            }))
            .h(gpui::rems(f32::from(rows.saturating_mul(ROW))));
        root.child(view.collection.clone().cached(bounds.clone()))
            .child(view.indicator.clone().cached(bounds))
    }
}

impl WindowView {
    /// Initialise all frame regions and subscribe to service completions.
    fn new(
        host: Host,
        runner: Runner<usize, SaveResult>,
        wakes: async_channel::Receiver<()>,
        catalogues: (Formatters, [Strings; 3], Trace),
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        window.focus(&focus, cx);
        let view = host.screen.view();
        let (mut formats, strings, trace) = catalogues;
        update_title(&host, &strings, window);
        let appearance = Appearance::new(host.mode);
        let rows = materialise(view, &mut formats, &strings[0], &[]);
        let owner = cx.weak_entity();
        let collection = cx.new(|_| Collection {
            appearance,
            rows,
            view,
            owner,
            trace: trace.clone(),
        });
        let indicator = cx.new(|_| Indicator {
            collection: collection.clone(),
            offset: Indicator::offset(view),
            paint: appearance.paint(
                "",
                Item {
                    interaction: Interaction::Focused,
                    ..Item::default()
                },
            ),
            trace: trace.clone(),
        });
        cx.observe_window_bounds(window, |this, window, cx| {
            let rows = capacity(window);
            this.dispatch(Event::Screen(Msg::Resize(rows)), window, cx);
            cx.notify();
        })
        .detach();
        cx.spawn_in(window, async move |owner, cx| {
            while wakes.recv().await.is_ok() {
                if owner
                    .update_in(cx, |this, window, cx| {
                        if let Some(result) = this.runner.try_take() {
                            let outcome = match result.outcome {
                                Outcome::Returned(status) => status,
                                Outcome::Cancelled => SaveResult::Cancelled,
                                Outcome::Panicked => SaveResult::Failed,
                            };
                            this.dispatch(
                                Event::Screen(Msg::Finished {
                                    request: result.id.request,
                                    outcome,
                                }),
                                window,
                                cx,
                            );
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        Self {
            host,
            formats,
            strings,
            collection,
            indicator,
            focus,
            runner,
            trace,
        }
    }

    /// Resolve each input and invalidate regions according to their changed projections.
    fn dispatch(&mut self, event: Event, window: &mut Window, cx: &mut Context<'_, Self>) {
        let previous = self.host.screen.view();
        let shell = (
            self.host.route,
            self.host.mode,
            self.host.stop(),
            self.host.gallery,
            self.host.case,
        );
        let title = self.host.title_context();
        let command = self.host.update(event);
        if self.host.title_context() != title {
            update_title(&self.host, &self.strings, window);
        }
        let current = self.host.screen.view();
        let next_shell = (
            self.host.route,
            self.host.mode,
            self.host.stop(),
            self.host.gallery,
            self.host.case,
        );
        let appearance_changed = shell.1 != next_shell.1;
        let appearance = if appearance_changed {
            Appearance::new(self.host.mode)
        } else {
            self.collection.read(cx).appearance
        };
        if appearance_changed
            || current.task.items_available() != previous.task.items_available()
            || (
                previous.first,
                previous.end,
                previous.selected,
                previous.locale,
            ) != (current.first, current.end, current.selected, current.locale)
        {
            let strings = translations(&self.strings, locale(current.locale));
            self.collection.update(cx, |list, cx| {
                if (list.view.first, list.view.end, list.view.locale)
                    != (current.first, current.end, current.locale)
                {
                    let old = if current.locale == list.view.locale {
                        list.rows.as_slice()
                    } else {
                        &[]
                    };
                    list.rows = materialise(current, &mut self.formats, strings, old);
                }
                list.view = current;
                list.appearance = appearance;
                cx.notify();
            });
        }
        if appearance_changed
            || current.selected != previous.selected
            || current.first != previous.first
            || current.locale != previous.locale
            || Indicator::offset(current) != Indicator::offset(previous)
            || (window.is_a11y_active() && current != previous)
        {
            self.indicator.update(cx, |focus, cx| {
                focus.offset = Indicator::offset(current);
                focus.paint = appearance.paint(
                    "",
                    Item {
                        interaction: Interaction::Focused,
                        ..Item::default()
                    },
                );
                cx.notify();
            });
        }
        if shell != next_shell
            || (current.region, current.task, current.locale)
                != (previous.region, previous.task, previous.locale)
        {
            cx.notify();
        }
        self.interpret(command, window, cx);
    }

    /// Perform the shell effect after publishing its model projections.
    fn interpret(
        &mut self,
        command: Option<Command>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        match command {
            Some(Command::Screen(Effect::Save { request, item })) => {
                if self
                    .runner
                    .submit(
                        TaskId {
                            owner: OWNER,
                            request,
                        },
                        item,
                    )
                    .is_err()
                {
                    self.dispatch(
                        Event::Screen(Msg::Finished {
                            request,
                            outcome: SaveResult::Failed,
                        }),
                        window,
                        cx,
                    );
                }
            }
            Some(Command::Screen(Effect::Cancel { request })) => {
                let _ = self.runner.cancel(TaskId {
                    owner: OWNER,
                    request,
                });
            }
            Some(Command::Close) => window.remove_window(),
            Some(Command::Screen(Effect::Return | Effect::SetLanguage(_))) | None => {}
        }
    }
}

/// Run the native application and route saves through a bounded worker.
///
/// # Errors
///
/// Returns the worker startup or window creation error.
pub fn run(
    launch: Launch,
    count: usize,
    available: bool,
    save: impl FnMut(usize, &Cancellation) -> SaveResult + Send + 'static,
) -> Result<(), Box<dyn Error>> {
    let mut formats = Formatters::new();
    let strings = [
        Strings::new(Locale::En, &mut formats)?,
        Strings::new(Locale::FrCa, &mut formats)?,
        Strings::new(Locale::PtBr, &mut formats)?,
    ];
    let (wake, wakes) = async_channel::bounded(1);
    let runner = Runner::start_with_wake(NonZeroUsize::MIN, save, move || {
        let _ = wake.try_send(());
    })?;
    let (trace, writer) = Trace::start(count)?;
    let window_trace = trace.clone();
    let failure = Rc::new(RefCell::new(None));
    let window_failure = Rc::clone(&failure);
    platform::application().run(move |cx| {
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(960.), px(640.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..WindowOptions::default()
        };
        if let Err(error) = cx.open_window(options, |window, cx| {
            let model = Model::new(count, capacity(window), Language::English);
            let view = cx.new(|cx| {
                WindowView::new(
                    Host::new(launch, model, available),
                    runner,
                    wakes,
                    (formats, strings, window_trace),
                    window,
                    cx,
                )
            });
            cx.new(|_| Surface(view))
        }) {
            *window_failure.borrow_mut() = Some(std::io::Error::other(error));
            cx.quit();
        }
    });
    trace.finish(writer);
    if let Some(error) = failure.take() {
        return Err(error.into());
    }
    Ok(())
}

/// Apply translated window metadata on entry or when the title context changes.
fn update_title(host: &Host, strings: &[Strings; 3], window: &mut Window) {
    let (locale, key) = host.title_context();
    let strings = translations(strings, locale);
    window.set_window_title(&strings.titles(key).window);
}

/// Select the matching prewarmed catalogue.
fn translations(strings: &[Strings; 3], locale: Locale) -> &Strings {
    let [en, fr, pt] = strings;
    match locale {
        Locale::En => en,
        Locale::FrCa => fr,
        Locale::PtBr => pt,
    }
}

#[cfg(test)]
mod tests;
