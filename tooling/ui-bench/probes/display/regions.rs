//! Render two independently invalidated regions on a synthetic Wayland output.
//! spec: docs/research/rendering-performance.md#linux-method
mod model;

use gpui::{
    Bounds, Context, Entity, FocusHandle, KeyDownEvent, Render, StyleRefinement, Window,
    WindowBounds, WindowDecorations, WindowOptions, div, prelude::*, px, rgb, size,
};
use model::{Column, Model, Move, ROWS};
use std::io::Write as _;

/// GPUI projection of the virtual collection.
struct Collection {
    /// Diagnostic count of renderer invocations.
    renders: usize,
    /// Index of the first visible logical item.
    start: usize,
    /// Number of coloured cells to produce per visible row.
    cells: usize,
}

impl Render for Collection {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        self.renders = self.renders.saturating_add(1);
        div()
            .size_full()
            .children((self.start..self.start.saturating_add(ROWS)).map(|row| {
                div()
                    .flex()
                    .w_full()
                    .h(px(25.))
                    .children((0..self.cells).map(move |cell| {
                        let fill = if (row ^ cell).is_multiple_of(2) {
                            0x0033_5577
                        } else {
                            0x00aa_ccee
                        };
                        div().w(px(8.)).h(px(25.)).bg(rgb(fill))
                    }))
            }))
    }
}

/// Movable focus indicator in a cached entity separate from the collection.
struct Indicator {
    /// Diagnostic count of renderer invocations.
    renders: usize,
    /// Projection of the focus column.
    column: Column,
}

impl Render for Indicator {
    fn render(&mut self, _: &mut Window, _: &mut Context<'_, Self>) -> impl IntoElement {
        self.renders = self.renders.saturating_add(1);
        let offset = match self.column {
            Column::Right => 60.,
            Column::Left => 0.,
        };
        div()
            .w_full()
            .h(px(40.))
            .child(div().ml(px(offset)).size(px(40.)).bg(rgb(0x0000_ee22)))
    }
}

/// Runtime handles and their plain model.
struct Regions {
    /// State consumed by the pure update.
    model: Model,
    /// Cached collection.
    collection: Entity<Collection>,
    /// Cached focus indicator.
    indicator: Entity<Indicator>,
    /// Destination for the compositor's input.
    focus: FocusHandle,
}

impl Regions {
    /// Dispatch a physical input and invalidate only the changed projection.
    fn dispatch(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<'_, Self>) {
        if event.keystroke.key == "enter" {
            // The research meter requests counters outside measured input intervals.
            let collection = self.collection.read(cx).renders;
            let indicator = self.indicator.read(cx).renders;
            cx.background_executor()
                .spawn(async move {
                    let _ = writeln!(std::io::stdout().lock(), "counts {collection} {indicator}");
                })
                .detach();
            return;
        }
        let Some(action) = Move::from_key(&event.keystroke.key) else {
            return;
        };
        let next = self.model.update(action);
        if next.column != self.model.column {
            self.indicator.update(cx, |indicator, cx| {
                indicator.column = next.column;
                cx.notify();
            });
        }
        if next.start != self.model.start {
            self.collection.update(cx, |collection, cx| {
                collection.start = next.start;
                cx.notify();
            });
        }
        self.model = next;
    }
}

impl Render for Regions {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let indicator = self
            .indicator
            .clone()
            .cached(StyleRefinement::default().w_full().h(px(40.)));
        let collection = self
            .collection
            .clone()
            .cached(StyleRefinement::default().w_full().h(px(400.)));
        div()
            .size_full()
            .flex()
            .flex_col()
            .id("regions")
            .track_focus(&self.focus)
            .bg(rgb(0x0011_2233))
            .on_key_down(cx.listener(Self::dispatch))
            .child(indicator)
            .child(collection)
    }
}

/// Open the fixture on the compositor supplied by the meter.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cells = std::env::args()
        .nth(1)
        .ok_or("expected cells per visible row")?
        .parse()?;
    platform::application().run(move |cx| {
        let bounds = Bounds::centered(None, size(px(800.), px(480.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: None,
            window_decorations: Some(WindowDecorations::Server),
            ..Default::default()
        };
        if let Err(error) = cx.open_window(options, |window, cx| {
            cx.new(|cx| {
                let focus = cx.focus_handle();
                window.focus(&focus, cx);
                Regions {
                    model: Model::INITIAL,
                    collection: cx.new(|_| Collection {
                        renders: 0,
                        start: 0,
                        cells,
                    }),
                    indicator: cx.new(|_| Indicator {
                        renders: 0,
                        column: Column::Left,
                    }),
                    focus,
                }
            })
        }) {
            let _ = writeln!(
                std::io::stderr().lock(),
                "failed to open renderer fixture: {error}"
            );
            cx.quit();
        }
    });
    Ok(())
}
