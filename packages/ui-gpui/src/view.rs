//! Project the theme's menu, sample library, and gallery into a native window.
//! screen: docs/screens/sample-library.screen.md

use crate::{
    WindowView,
    appearance::{Appearance, Interaction, Item},
    control::NativeControl,
    host::Event,
    labels::{Page, locale},
    trace::Boundary,
    translations,
};
use gpui::{Context, Render, Role, SharedString, Window, div, prelude::*, px};
use ui_primitives::Position;
use vision_components::{self as vision, Example, Mode, Selection, Variant};
use yaai_i18n::Locale;
use yaai_sample_library::{Key, Region, Task};

/// Each gallery example repeats once for each catalogue locale.
const LOCALES: usize = Locale::ALL.len();

/// Map native key names to the remote vocabulary at the boundary.
pub(super) fn remote(key: &str) -> Option<Key> {
    match key {
        "up" => Some(Key::Up),
        "down" => Some(Key::Down),
        "left" => Some(Key::Left),
        "right" => Some(Key::Right),
        "enter" | "return" => Some(Key::Ok),
        "escape" | "backspace" => Some(Key::Back),
        _ => None,
    }
}

/// A clickable and accessible neighbour, also reached by the six-button remote.
fn action(
    name: SharedString,
    event: Event,
    focused: bool,
    id: &'static str,
    appearance: Appearance,
    cx: &Context<'_, WindowView>,
) -> impl IntoElement {
    let paint = appearance.paint(
        &name,
        Item {
            interaction: if focused {
                Interaction::Focused
            } else {
                Interaction::Enabled
            },
            ..Item::default()
        },
    );
    div()
        .id(id)
        .aria_label(name.clone())
        .rounded(px(paint.radius))
        .border(appearance.metrics.control)
        .border_color(paint.edge)
        .bg(paint.surface)
        .text_color(paint.text)
        .py_2()
        .px_4()
        .when(focused, StatefulInteractiveElement::aria_active_descendant)
        .child(name)
        .activate(
            Role::Button,
            true,
            cx.listener(move |this, _, window, cx| this.dispatch(event, window, cx)),
        )
}

impl Render for WindowView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let view = self.host.screen.view();
        let case = self.host.gallery_example();
        let (active_locale, title_key) = self.host.title_context();
        let strings = translations(&self.strings, active_locale);
        let compare = case.is_some_and(|example| example.mode == Mode::Opaque);
        let appearance = if compare {
            Appearance::new(self.host.mode.toggled())
        } else {
            self.collection.read(cx).appearance
        };
        let base = appearance.paint("", Item::default());
        let title = strings.titles(title_key).page.clone();
        let root = div()
            .size_full()
            .flex()
            .flex_col()
            .px(px(f32::from(window.viewport_size().width) * 0.05))
            .py(px(f32::from(window.viewport_size().height) * 0.05))
            .gap_3()
            .overflow_hidden()
            .bg(appearance.canvas)
            .text_color(base.text)
            .text_size(appearance.metrics.body.size)
            .font_weight(appearance.metrics.body.weight)
            .child(heading(title, appearance));
        if let Some(case) = case {
            let mode = if compare {
                self.host.mode.toggled()
            } else {
                self.host.mode
            };
            let sample = gallery_sample(case, appearance, strings.gallery_long_name.clone());
            self.trace
                .built(Boundary::Root { library: false }, 13, window, cx);
            return root
                .child(gallery_panel(strings.vision.mode(mode), appearance, sample))
                .child(action(
                    strings.back.clone(),
                    Event::Remote(Key::Back),
                    false,
                    "back",
                    appearance,
                    cx,
                ));
        }
        if !self.host.route.collection() {
            let rail = menu(&self.host, strings, appearance, cx);
            self.trace.built(
                Boundary::Root { library: false },
                7usize.saturating_add(self.host.menu_items().len().saturating_mul(2)),
                window,
                cx,
            );
            return root.child(rail).child(action(
                strings.back.clone(),
                Event::Remote(Key::Back),
                false,
                "back",
                appearance,
                cx,
            ));
        }
        let settings = settings(view, strings, appearance, cx);
        self.trace.built(
            Boundary::Root { library: true },
            10usize
                .saturating_add(usize::from(view.task != Task::Idle).saturating_mul(2))
                .saturating_add(
                    usize::from(matches!(view.task, Task::Failed | Task::Pending))
                        .saturating_mul(2),
                ),
            window,
            cx,
        );
        if super::stacked(window.viewport_size()) {
            return root.child(
                settings
                    .absolute()
                    .left(gpui::relative(0.05))
                    .right(gpui::relative(0.05))
                    .bottom(gpui::relative(0.05)),
            );
        }
        root.child(
            div().flex().justify_end().child(
                settings
                    .w(gpui::relative(0.36))
                    .p_3()
                    .rounded(appearance.metrics.panel)
                    .bg(appearance.panel),
            ),
        )
    }
}

/// Give each route a single visible and spoken heading.
fn heading(title: SharedString, appearance: Appearance) -> impl IntoElement {
    div()
        .id("heading")
        .control(Role::Heading)
        .aria_level(1)
        .aria_label(title.clone())
        .text_size(appearance.metrics.heading.size)
        .font_weight(appearance.metrics.heading.weight)
        .child(title)
}

/// Keep the active material visible while comparing the same long label.
fn gallery_panel(
    mode: SharedString,
    appearance: Appearance,
    sample: impl IntoElement,
) -> gpui::Div {
    div()
        .bg(appearance.panel)
        .rounded(appearance.metrics.panel)
        .p_3()
        .flex()
        .flex_col()
        .gap_3()
        .child(div().text_color(appearance.secondary).child(mode))
        .child(sample)
}

/// Project one theme gallery case.
fn gallery_sample(case: Example, appearance: Appearance, name: SharedString) -> impl IntoElement {
    let item = Item {
        index: 0,
        count: 1,
        variant: case.variant,
        interaction: case.state,
        selected: case.selection == Selection::Selected,
    };

    let paint = appearance.paint(&name, item);
    div()
        .id("gallery-example")
        .option_preview()
        .aria_label(name.clone())
        .aria_selected(item.selected)
        .rounded(px(paint.radius))
        .bg(paint.surface)
        .text_color(paint.text)
        .border_color(paint.edge)
        .when(item.interaction == Interaction::Focused, |el| {
            el.border(appearance.metrics.control)
                .aria_active_descendant()
        })
        .when(item.interaction != Interaction::Focused, |el| {
            el.border(appearance.metrics.rest)
        })
        .when(item.interaction == Interaction::Unavailable, |el| {
            el.opacity(appearance.metrics.disabled_opacity)
                .unavailable()
        })
        .when(item.variant == Variant::Compact, Styled::p_2)
        .when(item.variant == Variant::Standard, Styled::p_4)
        .flex()
        .items_center()
        .gap_2()
        .child(appearance.metrics.selection_mark(item.selected, paint.mark))
        .child(div().flex_1().min_w_0().child(name))
}

/// Theme-owned category and environment controls.
fn menu(
    host: &crate::host::Host,
    strings: &crate::labels::Strings,
    appearance: Appearance,
    cx: &Context<'_, WindowView>,
) -> gpui::Div {
    div()
        .flex()
        .flex_wrap()
        .rounded(appearance.metrics.panel)
        .bg(appearance.panel)
        .p_3()
        .gap_2()
        .children(host.menu_items().iter().enumerate().map(|(index, item)| {
            let (id, label) = match item {
                crate::host::MenuItem::Category => {
                    ("category", strings.titles(Page::Library).page.clone())
                }
                crate::host::MenuItem::Mode => ("mode", strings.vision.mode(host.mode)),
            };
            let position = Position(index);
            action(
                label,
                Event::Menu(position),
                host.stop() == Some(position),
                id,
                appearance,
                cx,
            )
        }))
}

/// Active library settings and task actions.
fn settings(
    view: yaai_sample_library::View,
    strings: &crate::labels::Strings,
    appearance: Appearance,
    cx: &Context<'_, WindowView>,
) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(action(
            strings.language_setting.clone(),
            Event::Action(Region::Language),
            view.region == Region::Language,
            "language",
            appearance,
            cx,
        ))
        .when(view.task != Task::Idle, |el| {
            el.child(
                div()
                    .id("task-status")
                    .text_color(appearance.secondary)
                    .control(Role::Status)
                    .aria_label(strings.status(view.task).clone())
                    .child(strings.status(view.task).clone()),
            )
        })
        .when(matches!(view.task, Task::Failed | Task::Pending), |el| {
            el.child(action(
                if view.task == Task::Failed {
                    strings.retry.clone()
                } else {
                    strings.cancel.clone()
                },
                Event::Action(Region::Task),
                view.region == Region::Task,
                "task",
                appearance,
                cx,
            ))
        })
        .child(action(
            strings.back.clone(),
            Event::Remote(Key::Back),
            false,
            "back",
            appearance,
            cx,
        ))
}

impl crate::host::Host {
    /// Use the registry's order with locale as the fastest-changing axis.
    pub(super) fn gallery_example(&self) -> Option<Example> {
        if !self.gallery {
            return None;
        }
        let index = self.case / LOCALES % vision::EXAMPLE_COUNT;
        vision::examples(Mode::ALL, Variant::ALL, vision::State::ALL, Selection::ALL).nth(index)
    }

    /// Resolve the locale and title for the retained native route.
    pub(super) fn title_context(&self) -> (Locale, Page) {
        if self.gallery {
            let language = Locale::ALL
                .get(self.case % LOCALES)
                .copied()
                .unwrap_or(Locale::DEFAULT);
            (language, Page::Gallery)
        } else {
            let title = if self.route.collection() {
                Page::Library
            } else {
                Page::Home
            };
            (locale(self.screen.view().locale), title)
        }
    }
}
