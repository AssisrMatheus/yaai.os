//! Standalone, event-driven GPUI shader inspector.
//! screen: docs/screens/dusk.screen.md
#[path = "../../src/environment.rs"]
mod environment;
mod gpu;
#[cfg(target_os = "macos")]
mod metal;
mod model;

use gpui::{
    Bounds, Context, FocusHandle, Hsla, MouseButton, RenderImage, SharedString, Window,
    WindowBounds, WindowOptions, div, img, prelude::*, px, relative, rgb, size,
};
use model::{Edit, Model};
use std::sync::Arc;
use theme_vision::semantics::{Mode, semantics};
use yaai_i18n::{Formatters, Locale, Message};

/// Distance from the right edge to the end of every track.
const INSET: f32 = 56.;
/// Shared pointer and layout width.
const TRACK: f32 = 162.;

/// Render the inspector catalogue once at launch.
fn labels() -> Result<Vec<SharedString>, yaai_i18n::RenderError> {
    let mut formatters = Formatters::new();
    [
        Message::CoreDuskDusk,
        Message::CoreDuskRegenerate,
        Message::CoreDuskPalette,
        Message::CoreDuskShape,
        Message::CoreDuskLight,
        Message::CoreDuskFinish,
        Message::CoreDuskBend,
        Message::CoreDuskWhirl,
        Message::CoreDuskLensDistortion,
        Message::CoreDuskRotation,
        Message::CoreDuskZoom,
        Message::CoreDuskFlow,
        Message::CoreDuskDunes,
        Message::CoreDuskSphere,
        Message::CoreDuskRibbon,
        Message::CoreDuskBloom,
        Message::CoreDuskScatter,
        Message::CoreDuskFresnel,
        Message::CoreDuskStars,
        Message::CoreDuskFlares,
        Message::CoreDuskDust,
        Message::CoreDuskEclipse,
        Message::CoreDuskFilmGrain,
        Message::CoreDuskGrainSize,
        Message::CoreDuskAberration,
        Message::CoreDuskContrast,
        Message::CoreDuskWarmth,
        Message::CoreDuskSaturation,
        Message::CoreDuskExposure,
        Message::CoreDuskVignette,
        Message::CoreDuskRenderFailed,
        Message::CoreDuskRed,
        Message::CoreDuskGreen,
        Message::CoreDuskBlue,
        Message::CoreDuskOrbit,
        Message::CoreDuskFacets,
        Message::CoreDuskMotion,
        Message::CoreDuskBlackPoint,
        Message::CoreDuskCamera,
        Message::CoreDuskSpeed,
        Message::CoreDuskSwirl,
        Message::CoreDuskRevolution,
        Message::CoreDuskPan,
        Message::CoreDuskZoomRate,
        Message::CoreDuskRoll,
        Message::CoreDuskBending,
        Message::CoreDuskCurrent,
        Message::CoreDuskIllumination,
        Message::CoreDuskNebula,
        Message::CoreDuskCloudScale,
        Message::CoreDuskFilaments,
    ]
    .iter()
    .map(|m| m.render(Locale::En, &mut formatters).map(Into::into))
    .collect()
}

/// Convert resolved theme channels to native paint.
macro_rules! paint {
    ($token:expr) => {{
        let c = $token.resolve();
        Hsla::from(rgb(u32::from_be_bytes([0, c.red(), c.green(), c.blue()])))
    }};
}

/// Window-local renderer bindings.
struct Lab {
    /// Editable state.
    model: Model,
    /// Keyboard target.
    focus: FocusHandle,
    /// Pointer capture until release.
    drag: Option<usize>,
    /// Last requested GPU data.
    inputs: Vec<f32>,
    /// Integrated clock, independent of frame count.
    phase: [f64; 8],
    /// Exactly one display callback chain.
    scheduled: bool,
    /// Previous display sample.
    tick: std::time::Instant,
    /// Submission counter for measured throughput.
    meter: (std::time::Instant, u32, u32),
    /// Coalescing mailbox.
    jobs: async_channel::Sender<gpu::Job>,
    /// Backing size of the preview, excluding the inspector.
    extent: gpu::Extent,
    /// Native child layer stays on GPUI's main thread.
    #[cfg(target_os = "macos")]
    preview: Option<metal::Preview>,
    /// Last complete frame.
    image: Option<Arc<RenderImage>>,
    /// GPU worker stopped.
    failed: bool,
    /// Resolved menu strings.
    labels: Vec<SharedString>,
}

impl Lab {
    /// Read a preformatted label.
    fn label(&self, i: usize) -> SharedString {
        self.labels.get(i).cloned().unwrap_or_default()
    }

    /// Submit only effective shader changes.
    fn edit(&mut self, edit: Edit, cx: &mut Context<'_, Self>) {
        if matches!(edit, Edit::Generate | Edit::Previous) {
            self.phase = [0.; 8];
        }
        self.model.update(edit);
        let next = self.model.inputs();
        if next != self.inputs {
            self.inputs = next;
            self.submit();
        }
        cx.notify();
    }

    /// Pass only the clock and inspector inputs. Motion curves live in WGSL.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "phase wraps at one turn before conversion to the shader scalar"
    )]
    fn submit(&mut self) {
        let mut request = self.inputs.clone();
        for (clock, phase) in request.iter_mut().skip(26).zip(self.phase) {
            *clock = phase as f32;
        }
        self.failed = self.jobs.force_send((self.extent, request)).is_err();
    }

    /// Follow display cadence without accumulating a backlog of stale frames.
    fn animate(&mut self, w: &mut Window, cx: &mut Context<'_, Self>) {
        let rates = self.model.rates();
        if self.failed {
            return;
        }
        if rates.iter().all(|rate| *rate == 0.) {
            self.scheduled = false;
            self.meter.2 = 0;
            cx.notify();
            return;
        }
        let now = cx.background_executor().now();
        let elapsed = now.duration_since(self.tick).as_secs_f64().min(0.1);
        self.tick = now;
        for (phase, rate) in self.phase.iter_mut().zip(rates) {
            *phase = (*phase + elapsed * rate).rem_euclid(std::f64::consts::TAU);
        }
        self.submit();
        cx.on_next_frame(w, Self::animate);
    }

    /// Count matching submissions and replace the image on image-backed platforms.
    fn accept(
        &mut self,
        (size, data): gpu::Job,
        picture: Option<Arc<RenderImage>>,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        let mut identity = data;
        if let Some(clocks) = identity.get_mut(26..34) {
            clocks.fill(0.);
        }
        if self.extent == size && self.inputs == identity {
            let previous = self.meter.2;
            self.record_frame(cx.background_executor().now());
            if let Some(picture) = picture {
                if let Some(old) = self.image.replace(picture) {
                    let _ = window.drop_image(old);
                }
                cx.notify();
            } else if previous != self.meter.2 {
                cx.notify();
            }
        }
    }

    /// Report submitted frames over a wall-clock second.
    fn record_frame(&mut self, now: std::time::Instant) {
        let (start, count, fps) = &mut self.meter;
        *count = count.saturating_add(1);
        let ms = now.duration_since(*start).as_millis();
        if ms >= 1000 {
            *fps = u32::try_from(
                u128::from(*count)
                    .saturating_mul(1000)
                    .checked_div(ms)
                    .unwrap_or_default(),
            )
            .unwrap_or_default();
            *start = now;
            *count = 0;
        }
    }

    /// Quantise a physical drag to the visible track scale.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to the channel byte range before rounding"
    )]
    fn slide(&mut self, row: usize, x: gpui::Pixels, window: &Window, cx: &mut Context<'_, Self>) {
        let position =
            1. + (f32::from(x) - f32::from(window.viewport_size().width) + INSET) / TRACK;
        let max = if row < 7 { 255. } else { 100. };
        self.edit(
            Edit::Set(row, (position.clamp(0., 1.) * max).round() as u8),
            cx,
        );
    }

    /// Clickable inspector action with persistent focus indication.
    fn button(&self, row: usize, edit: Edit, active: bool, cx: &Context<'_, Self>) -> gpui::Div {
        let theme = semantics(Mode::Opaque);
        let accent = paint!(theme.colour_accent());
        let blocked = matches!(edit, Edit::Remove) && self.model.colors.len() == 1;
        div()
            .flex()
            .items_center()
            .justify_center()
            .h(px(30.))
            .rounded_md()
            .px_2()
            .border_1()
            .border_color(if self.model.row == row {
                accent
            } else {
                paint!(theme.colour_content().surface())
            })
            .bg(if active {
                accent
            } else {
                paint!(theme.colour_content().surface())
            })
            .when(active, |el| {
                el.text_color(paint!(theme.colour_canvas().surface()))
            })
            .when(blocked, |el| {
                el.opacity(0.35)
                    .cursor(gpui::CursorStyle::OperationNotAllowed)
            })
            .when(!blocked, |el| {
                el.cursor_pointer()
                    .hover(|el| el.border_color(accent))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, _, cx| {
                            this.model.update(Edit::Focus(row));
                            this.edit(edit, cx);
                        }),
                    )
            })
    }

    /// RGB and effect rows share a track. Clicking an effect name bypasses it.
    fn slider(
        &self,
        row: usize,
        name: SharedString,
        value: u8,
        enabled: bool,
        cx: &Context<'_, Self>,
    ) -> gpui::Div {
        let theme = semantics(Mode::Opaque);
        let accent = paint!(theme.colour_accent());
        let base = paint!(theme.colour_content().surface());
        let proportion = f32::from(value) / if row < 7 { 255. } else { 100. };
        let mut label = div().flex_1().flex().items_center().gap_2();
        if row >= 8 {
            let i = self.model.index(row);
            label = label
                .cursor_pointer()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |this, _, _, cx| {
                        this.model.update(Edit::Focus(row));
                        this.edit(Edit::Toggle(i), cx);
                    }),
                )
                .child(
                    div()
                        .size(px(12.))
                        .rounded_sm()
                        .border_1()
                        .border_color(accent)
                        .when(enabled, |el| el.bg(accent)),
                );
        }
        div()
            .flex()
            .items_center()
            .h(px(30.))
            .when(self.model.row == row, |el| {
                el.text_color(accent).border_l_2().border_color(accent)
            })
            .child(label.child(name))
            .child(
                div()
                    .w(px(TRACK))
                    .h(px(26.))
                    .flex()
                    .items_center()
                    .cursor(gpui::CursorStyle::ResizeLeftRight)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, e: &gpui::MouseDownEvent, w, cx| {
                            this.drag = Some(row);
                            this.slide(row, e.position.x, w, cx);
                        }),
                    )
                    .child(
                        div().w_full().h(px(7.)).rounded_full().bg(base).child(
                            div()
                                .h_full()
                                .rounded_full()
                                .w(relative(proportion))
                                .bg(accent)
                                .when(!enabled, |el| el.opacity(0.25)),
                        ),
                    ),
            )
            .child(div().w(px(40.)).text_right().child(value.to_string()))
    }

    /// Keep the selected swatch visible even in a long palette.
    fn swatches(&self, cx: &Context<'_, Self>) -> gpui::Div {
        let model = &self.model;
        let start = model
            .selected
            .saturating_sub(4)
            .min(model.colors.len().saturating_sub(9));
        let mut swatches = div().flex().gap_1().items_center();
        for (i, &[r, g, b]) in model.colors.iter().enumerate().skip(start).take(9) {
            swatches = swatches.child(
                self.button(1, Edit::Select(i), false, cx)
                    .w(px(29.))
                    .bg(rgb(u32::from_be_bytes([0, r, g, b])))
                    .when(i == model.selected, |el| {
                        el.border_2().border_color(paint!(
                            semantics(Mode::Opaque).colour_canvas().foreground()
                        ))
                    }),
            );
        }
        swatches
    }

    /// Palette paging and nonempty-list actions.
    fn palette_actions(&self, cx: &Context<'_, Self>) -> gpui::Div {
        let model = &self.model;
        div()
            .flex()
            .gap_2()
            .items_center()
            .child(self.label(2))
            .child(format!(
                "{} / {}",
                model.selected.saturating_add(1),
                model.colors.len()
            ))
            .child(div().flex_1())
            .child(
                self.button(
                    1,
                    Edit::Select(
                        model
                            .selected
                            .checked_sub(1)
                            .unwrap_or_else(|| model.colors.len().saturating_sub(1)),
                    ),
                    false,
                    cx,
                )
                .child("‹"),
            )
            .child(
                self.button(1, Edit::Select(model.selected.saturating_add(1)), false, cx)
                    .child("›"),
            )
            .child(self.button(2, Edit::Remove, false, cx).child("−"))
            .child(self.button(3, Edit::Add, false, cx).child("+"))
    }

    /// Project the current group and editable RGB values.
    fn inspector(&self, cx: &Context<'_, Self>) -> gpui::Div {
        let model = &self.model;
        let mut controls = div()
            .flex()
            .flex_col()
            .w(px(PANEL))
            .flex_shrink_0()
            .px(px(16.))
            .py_3()
            .gap_1()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xl()
                            .font_weight(gpui::FontWeight::BOLD)
                            .child(self.label(0)),
                    )
                    .child(format!("#{:04}   {} fps", model.seed, self.meter.2))
                    .child(
                        self.button(0, Edit::Generate, true, cx)
                            .child(self.label(1)),
                    ),
            )
            .child(div().flex().gap_1().my_2().children(
                [11, 34, 12, 35, 48].into_iter().enumerate().map(|(i, n)| {
                    self.button(16, Edit::Style(i), model.style == i, cx)
                        .px_1()
                        .flex_1()
                        .child(self.label(n))
                }),
            ))
            .child(self.palette_actions(cx))
            .child(self.swatches(cx).my_1());
        if let Some(color) = model.colors.get(model.selected) {
            for (i, v) in color.iter().enumerate() {
                controls = controls.child(self.slider(
                    i.saturating_add(4),
                    self.label(i.saturating_add(31)),
                    *v,
                    true,
                    cx,
                ));
            }
        }
        controls = controls.child(div().flex().gap_1().my_2().children((0usize..4).map(|i| {
            self.button(7, Edit::Group(i), i == model.group, cx)
                .flex_1()
                .child(self.label(if i == 3 { 39 } else { i.saturating_add(3) }))
        })));
        for (i, e) in model
            .effects
            .iter()
            .chain(&model.rates)
            .enumerate()
            .skip(model.group.saturating_mul(8))
            .take(8)
        {
            controls = controls.child(self.slider(
                (i % 8).saturating_add(8),
                self.label(i.saturating_add(if i >= 24 { 16 } else { 6 })),
                e.amount,
                e.enabled,
                cx,
            ));
        }
        self.model
            .playback
            .iter()
            .enumerate()
            .fold(controls, |panel, (i, e)| {
                panel.child(self.slider(
                    i.saturating_add(17),
                    self.label(i.saturating_add(if i < 3 { 36 } else { 45 })),
                    e.amount,
                    e.enabled,
                    cx,
                ))
            })
    }
}

/// Logical inspector width, excluded before applying the display scale.
const PANEL: f32 = 362.;
/// Convert the view rectangle to backing pixels, including a move between displays.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "rounded window dimensions clamped to positive u16 pixels"
)]
fn extent(window: &Window) -> gpu::Extent {
    let size = window.viewport_size();
    [f32::from(size.width) - PANEL, f32::from(size.height)].map(|n| {
        (n * window.scale_factor())
            .round()
            .clamp(1., f32::from(u16::MAX)) as u16
    })
}

impl Render for Lab {
    fn render(&mut self, window: &mut Window, cx: &mut Context<'_, Self>) -> impl IntoElement {
        #[cfg(target_os = "macos")]
        if let Some(layer) = &self.preview {
            layer.layout(window, self.failed);
        }
        let size = extent(window);
        if size != self.extent {
            self.extent = size;
            self.submit();
        }
        let rates = self.model.rates();
        if !self.scheduled && rates.iter().any(|rate| *rate > 0.) {
            self.tick = cx.background_executor().now();
            self.scheduled = true;
            cx.on_next_frame(window, Self::animate);
        }
        let theme = semantics(Mode::Opaque);
        div()
            .size_full()
            .flex()
            .bg(paint!(theme.colour_canvas().surface()))
            .text_color(paint!(theme.colour_canvas().foreground()))
            .text_sm()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, e: &gpui::KeyDownEvent, w, cx| {
                let key = e.keystroke.key.as_str();
                if key == "escape" {
                    w.remove_window();
                } else if let Some(edit) = this.model.key(key) {
                    this.edit(edit, cx);
                }
            }))
            .on_mouse_move(cx.listener(|this, e: &gpui::MouseMoveEvent, w, cx| {
                if e.pressed_button != Some(MouseButton::Left) {
                    this.drag = None;
                }
                if let Some(row) = this.drag {
                    this.slide(row, e.position.x, w, cx);
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| {
                    this.drag = None;
                    cx.notify();
                }),
            )
            .when(self.drag.is_some(), |el| {
                el.cursor(gpui::CursorStyle::ResizeLeftRight)
            })
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .overflow_hidden()
                    .flex()
                    .items_center()
                    .justify_center()
                    .when_some(self.image.clone(), |el, image| {
                        el.child(img(image).size_full().object_fit(gpui::ObjectFit::Cover))
                    })
                    .when(self.failed, |el| el.child(self.label(30))),
            )
            .child(
                self.inspector(cx)
                    .id("controls")
                    .h_full()
                    .overflow_y_scroll(),
            )
    }
}

/// Launch the isolated example without app routes or services.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    environment::load()?;
    let labels = labels()?;
    let (jobs, requests) = async_channel::bounded(1);
    let (frames, results) = async_channel::bounded(1);
    let shutdown = jobs.clone();
    let output = results.clone();
    let failure = std::rc::Rc::new(std::cell::Cell::new(None));
    let window_failure = failure.clone();
    let (attach, attached) = std::sync::mpsc::channel();
    let worker = std::thread::Builder::new()
        .name("dusk".into())
        .spawn(move || {
            if let Ok(target) = attached.recv() {
                let _ = gpu::run(target, &requests, &frames);
            }
        })?;
    let mut model = Model::default();
    model.update(Edit::Style(4));
    model.update(Edit::Group(3));
    let inputs = model.inputs();

    platform::application().run(move |cx| {
        cx.on_window_closed(|cx, _| cx.quit()).detach();
        let bounds = Bounds::centered(None, size(px(1260.), px(764.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            window_min_size: Some(size(px(520.), px(360.))),
            ..WindowOptions::default()
        };
        if let Err(error) = cx.open_window(options, move |window, cx| {
            window.activate_window();
            cx.new(|cx| {
                #[cfg(target_os = "macos")]
                let preview = metal::Preview::attach(window).map(|(layer, target)| {
                    let _ = attach.send(target);
                    layer
                });
                #[cfg(not(target_os = "macos"))]
                let _ = attach.send(());
                let focus = cx.focus_handle();
                focus.focus(window, cx);
                cx.on_next_frame(window, Lab::animate);
                cx.spawn_in(window, async move |owner, cx| {
                    while let Ok(((size, data), picture)) = results.recv().await {
                        if owner
                            .update_in(cx, |this: &mut Lab, window, cx| {
                                this.accept((size, data), picture, window, cx);
                            })
                            .is_err()
                        {
                            return;
                        }
                    }
                    let _ = owner.update(cx, |this, cx| {
                        this.failed = true;
                        cx.notify();
                    });
                })
                .detach();
                Lab {
                    #[cfg(target_os = "macos")]
                    preview,
                    extent: [0, 0],
                    phase: [0.; 8],
                    scheduled: true,
                    tick: cx.background_executor().now(),
                    meter: (cx.background_executor().now(), 0, 0),
                    model,
                    focus,
                    drag: None,
                    inputs,
                    jobs,
                    image: None,
                    failed: false,
                    labels,
                }
            })
        }) {
            window_failure.set(Some(std::io::Error::other(error)));
            cx.quit();
        }
        cx.activate(true);
    });
    let _ = shutdown.close();
    let _ = output.close();
    worker
        .join()
        .map_err(|_| std::io::Error::other("GPU worker failed"))?;
    if let Some(error) = failure.take() {
        return Err(error.into());
    }
    Ok(())
}
