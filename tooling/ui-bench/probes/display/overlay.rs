//! Verify that a transparent GPUI control receives input over native video.
//! spec: docs/research/platform-spikes.md#linux-video-and-controls
use gpui::{
    Bounds, Context, FocusHandle, KeyDownEvent, Render, Window, WindowBackgroundAppearance,
    WindowBounds, WindowDecorations, WindowOptions, div, prelude::*, px, rgb, size,
};

use std::io::Write as _;

/// Selected state of the test control.
#[derive(Clone, Copy)]
struct Model {
    /// Whether the control is activated.
    active: bool,
}

/// Apply a remote key to the control.
fn update(mut model: Model, key: &str) -> Model {
    match key {
        "enter" | "right" | "down" => model.active = true,
        "escape" | "left" | "up" => model.active = false,
        _ => {}
    }
    model
}

/// Test control and the window handle that accepts input.
struct Overlay {
    /// Current control state.
    model: Model,
    /// Runtime focus handle.
    focus: FocusHandle,
}
impl Render for Overlay {
    fn render(&mut self, _: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        let color = if self.model.active {
            rgb(0x0000_00ff)
        } else {
            rgb(0x0000_ff00)
        };
        div()
            .size_full()
            .id("overlay")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, key: &KeyDownEvent, _, cx| {
                this.model = update(this.model, &key.keystroke.key);
                cx.notify();
            }))
            .child(div().size(px(96.)).bg(color))
    }
}
/// Show the fixture without taking initial desktop focus.
fn main() {
    platform::application().run(|cx| {
        let bounds = Bounds::centered(None, size(px(640.), px(360.)), cx);
        let opts = WindowOptions {
            focus: false,
            show: true,
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_background: WindowBackgroundAppearance::Transparent,
            titlebar: None,
            window_decorations: Some(WindowDecorations::Server),
            ..Default::default()
        };
        if let Err(error) = cx.open_window(opts, |win, cx| {
            cx.new(|cx| {
                let focus = cx.focus_handle();
                win.focus(&focus, cx);
                Overlay {
                    model: Model { active: false },
                    focus,
                }
            })
        }) {
            let _ = writeln!(std::io::stderr().lock(), "failed to open overlay: {error}");
            cx.quit();
        }
    });
}

#[cfg(test)]
mod tests {
    use super::{Model, update};
    /// Back restores the original control colour after activation.
    #[test]
    fn back_after_activation() {
        let active = update(Model { active: false }, "enter");
        assert!(active.active);
        assert!(!update(active, "escape").active);
    }
}
