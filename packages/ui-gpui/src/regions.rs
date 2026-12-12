//! Cache the visible options separately from the single moving focus target.
//! screen: docs/screens/sample-library.screen.md

use crate::{
    WindowView,
    appearance::{Appearance, Item, Paint},
    control::NativeControl,
    host::Event,
    trace::{Boundary, Trace},
};
use gpui::{Context, Entity, Render, Role, SharedString, WeakEntity, Window, div, prelude::*, px};
use yaai_sample_library::{Msg, Region, View};

/// Height of one title in rems, including its focus target.
pub(super) const ROW: u16 = 3;

/// One materialised title retained across overlapping viewports.
#[derive(Clone)]
pub(super) struct Row {
    /// Stable logical position.
    pub(super) index: usize,
    /// Resolved catalogue text.
    pub(super) title: SharedString,
}

/// Visible options retained independently of the logical stop.
pub(super) struct Collection {
    /// Theme and mode.
    pub(super) appearance: Appearance,
    /// Current listbox projection.
    pub(super) view: View,
    /// Materialised visible range only.
    pub(super) rows: Vec<Row>,
    /// Screen dispatcher.
    pub(super) owner: WeakEntity<WindowView>,
    /// Frame instrumentation.
    pub(super) trace: Trace,
}

impl Render for Collection {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let count = self.view.end.saturating_sub(self.view.first);
        let visible = self.view.first..self.view.end;
        let accessible = window.is_a11y_active();
        self.trace.built(
            Boundary::Collection(count),
            1usize.saturating_add(count.saturating_mul(3)),
            window,
            cx,
        );
        div()
            .flex()
            .flex_col()
            .size_full()
            .text_size(self.appearance.metrics.body.size)
            .font_weight(self.appearance.metrics.body.weight)
            .id("titles")
            .bg(self.appearance.panel)
            .rounded(self.appearance.metrics.panel)
            .children(
                self.rows
                    .iter()
                    .filter(|row| visible.contains(&row.index))
                    .map(|row| {
                        let index = row.index;
                        let selected = self.view.selected == Some(index);
                        let paint = self.appearance.paint(
                            &row.title,
                            Item {
                                index,
                                count: self.view.count,
                                selected,
                                ..Item::default()
                            },
                        );
                        let owner = self.owner.clone();
                        div()
                            .id(("title", index))
                            .flex()
                            .items_center()
                            .gap_2()
                            .h(gpui::rems(f32::from(ROW)))
                            .flex_shrink_0()
                            .px_4()
                            .text_color(paint.text)
                            .border(self.appearance.metrics.control)
                            .child(self.appearance.metrics.selection_mark(selected, paint.mark))
                            .child(row.title.clone())
                            .when(!accessible, |row| {
                                row.activate(
                                    Role::ListBoxOption,
                                    self.view.task.items_available(),
                                    move |_, window, cx| {
                                        let _ = owner.update(cx, |this, cx| {
                                            this.dispatch(
                                                Event::Screen(Msg::ActivateItem(index)),
                                                window,
                                                cx,
                                            );
                                        });
                                    },
                                )
                            })
                    }),
            )
    }
}

/// Filled focus target over the currently visible stop.
pub(super) struct Indicator {
    /// Materialised labels shared with the visual list.
    pub(super) collection: Entity<Collection>,
    /// Visible row offset or no decoration.
    pub(super) offset: Option<u16>,
    /// Resolved component focus edge and radius.
    pub(super) paint: Paint,
    /// Frame instrumentation.
    pub(super) trace: Trace,
}

impl Indicator {
    /// Translate logical position to the bounded viewport.
    pub(super) fn offset(view: View) -> Option<u16> {
        (view.region == Region::Items)
            .then_some(view.focused)
            .flatten()
            .and_then(|i| i.checked_sub(view.first))
            .and_then(|i| u16::try_from(i).ok())
    }
}

impl Render for Indicator {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let mut accessible_rows = 0;
        let mut root = div()
            .size_full()
            .flex()
            .flex_col()
            .id("option-input")
            .control(Role::ListBox);
        if window.is_a11y_active() {
            let list = self.collection.read(cx);
            let visible = list.view.first..list.view.end;
            accessible_rows = visible.len();
            root = root.children(
                list.rows
                    .iter()
                    .filter(|row| visible.contains(&row.index))
                    .map(|row| {
                        let index = row.index;
                        let focused = self.offset.is_some_and(|offset| {
                            list.view.first.saturating_add(usize::from(offset)) == index
                        });
                        let owner = list.owner.clone();
                        div()
                            .id(("option", index))
                            .aria_label(row.title.clone())
                            .aria_position_in_set(index.saturating_add(1))
                            .aria_size_of_set(list.view.count)
                            .aria_selected(list.view.selected == Some(index))
                            .when(focused, StatefulInteractiveElement::aria_active_descendant)
                            .w_full()
                            .h(gpui::rems(f32::from(ROW)))
                            .flex_shrink_0()
                            .activate(
                                Role::ListBoxOption,
                                list.view.task.items_available(),
                                move |_, window, cx| {
                                    let _ = owner.update(cx, |this, cx| {
                                        this.dispatch(
                                            Event::Screen(Msg::ActivateItem(index)),
                                            window,
                                            cx,
                                        );
                                    });
                                },
                            )
                    }),
            );
        }
        let list = self.collection.read(cx);
        let focused = self.offset.and_then(|offset| {
            let index = list.view.first.checked_add(usize::from(offset))?;
            let start = list.rows.first()?.index;
            Some((offset, list.rows.get(index.checked_sub(start)?)?))
        });
        let selected = focused.is_some_and(|(_, row)| list.view.selected == Some(row.index));
        let metrics = list.appearance.metrics;
        let focused = focused.map(|(i, row)| (i, row.title.clone()));
        self.trace.built(
            Boundary::Focus,
            1usize
                .saturating_add(usize::from(focused.is_some()).saturating_mul(3))
                .saturating_add(accessible_rows),
            window,
            cx,
        );
        root.when_some(focused, |el, (i, title)| {
            el.child(
                div()
                    .absolute()
                    .top(gpui::rems(f32::from(i.saturating_mul(ROW))))
                    .w_full()
                    .h(gpui::rems(f32::from(ROW)))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_4()
                    .text_size(metrics.body.size)
                    .font_weight(metrics.body.weight)
                    .rounded(px(self.paint.radius))
                    .border(metrics.control)
                    .border_color(self.paint.edge)
                    .bg(self.paint.surface)
                    .text_color(self.paint.text)
                    .child(metrics.selection_mark(selected, self.paint.mark))
                    .child(title),
            )
        })
    }
}
