//! Native `YouTube` transport strip.
//! screen: docs/screens/youtube-playback-controls.screen.md

use super::{YouTube, YouTubePlaybackControl, YouTubeTransportState};
use crate::{appearance::Item, control::NativeControl as _};
use gpui::{
    Context, CursorStyle, MouseButton, MouseDownEvent, MouseUpEvent, Pixels, Role, Window, div,
    prelude::*, relative,
};
use std::time::{Duration, Instant};
use yaai_i18n::Message;

/// The button announces the same confirmed resolution as its visible caption.
fn quality_label(
    active: Option<u32>,
    locale: yaai_i18n::Locale,
    formats: &mut yaai_i18n::Formatters,
    label: &str,
) -> String {
    active
        .and_then(|size| {
            Message::YouTubeQualityValue {
                resolution: &size.to_string(),
            }
            .render(locale, formats)
            .ok()
        })
        .unwrap_or_else(|| label.to_owned())
}

/// Pointer state belongs to a single video.
#[derive(Default)]
pub(super) struct Overlay {
    /// Latest native sample.
    pub(super) state: YouTubeTransportState,
    /// Highlighted resolution while the quality picker is open.
    quality: Option<u32>,
    /// Controls currently shown.
    pub(super) visible: bool,
    /// Fraction of the track previewed until release.
    seeking: Option<f32>,
    /// Committed seek retained across queued samples from before the click.
    pending: Option<(f32, Instant)>,
}

impl Overlay {
    /// Sample transport independently while holding the optimistic timeline position.
    pub(super) fn sample(&mut self, state: YouTubeTransportState, now: Instant) {
        if let Some((target, issued)) = self.pending {
            let distance = (state.elapsed - f64::from(target) * state.duration).abs();
            if (state.duration > 0. && distance <= 0.25)
                || now.saturating_duration_since(issued) >= Duration::from_secs(5)
            {
                self.pending = None;
            }
        }
        self.state = state;
    }

    /// A new drag supersedes a committed seek until the native timeline catches up.
    fn preview(&self) -> Option<f32> {
        self.seeking
            .or_else(|| self.pending.map(|(target, _)| target))
    }
}

/// The seek track spans the viewport, including both endpoints.
fn fraction(x: Pixels, width: Pixels) -> f32 {
    (f32::from(x) / f32::from(width)).clamp(0., 1.)
}

/// Media timestamp for the transport strip.
fn timestamp(seconds: f64) -> String {
    let seconds = Duration::try_from_secs_f64(seconds)
        .unwrap_or_default()
        .as_secs();
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

impl YouTube {
    /// Replace the inactivity timer after pointer or remote input.
    pub(super) fn reveal_controls(&mut self, cx: &mut Context<'_, Self>) {
        self.overlay.visible = true;
        self.hide_controls = None;
        if self.overlay.seeking.is_none() && self.overlay.quality.is_none() {
            let timer = cx.background_executor().timer(Duration::from_secs(3));
            self.hide_controls = Some(cx.spawn(async move |owner, cx| {
                timer.await;
                let _ = owner.update(cx, |this, cx| {
                    this.overlay.visible = false;
                    cx.notify();
                });
            }));
        }
        cx.notify();
    }

    /// Keep the preview aligned with the pointer throughout a drag.
    pub(super) fn move_pointer(&mut self, x: Pixels, window: &Window, cx: &mut Context<'_, Self>) {
        if self.overlay.seeking.is_some() {
            self.overlay.seeking = Some(fraction(x, window.viewport_size().width));
        }
        self.reveal_controls(cx);
    }

    /// Commit a seek once, even when the pointer releases outside the track.
    pub(super) fn finish_seek(
        &mut self,
        event: &MouseUpEvent,
        window: &mut Window,
        cx: &mut Context<'_, Self>,
    ) {
        if self.overlay.seeking.take().is_some() {
            let position = fraction(event.position.x, window.viewport_size().width);
            if self
                .playback
                .send(YouTubePlaybackControl::SeekFraction(position))
            {
                self.overlay.pending = Some((position, super::now_at_boundary()));
            }
            self.reveal_controls(cx);
            cx.stop_propagation();
        }
    }

    /// Render one transport action in the app's current palette.
    fn transport_button(
        &mut self,
        id: &'static str,
        message: Message<'_>,
        control: YouTubePlaybackControl,
        cx: &mut Context<'_, Self>,
    ) -> gpui::AnyElement {
        let label = message
            .render(self.locale, &mut self.formats)
            .unwrap_or_default();
        div()
            .id(id)
            .px_2()
            .aria_label(label.clone())
            .child(label)
            .activate(
                Role::Button,
                true,
                cx.listener(move |this, _, _, cx| {
                    let _ = this.playback.send(control); // A closing or saturated worker drops input.
                    this.reveal_controls(cx);
                    cx.stop_propagation();
                }),
            )
            .into_any_element()
    }

    /// Toggle the picker at the active resolution.
    pub(super) fn toggle_quality(&mut self, cx: &mut Context<'_, Self>) {
        let state = &self.overlay.state;
        self.overlay.quality = if self.overlay.quality.is_some() {
            None
        } else {
            state
                .qualities
                .iter()
                .find(|(id, _)| Some(*id) == state.selected_track)
                .or_else(|| state.qualities.first())
                .map(|&(_, size)| size)
        };
        self.reveal_controls(cx);
    }

    /// Apply a resolution in the current session, keeping the current variant when possible.
    fn choose_quality(&mut self, size: u32, cx: &mut Context<'_, Self>) {
        let state = &self.overlay.state;
        let mut matches = state
            .qualities
            .iter()
            .filter(|(_, resolution)| *resolution == size);
        if let Some(&(id, _)) = matches
            .clone()
            .find(|(id, _)| Some(*id) == state.selected_track)
            .or_else(|| matches.next())
            && self.playback.send(YouTubePlaybackControl::Quality(id))
        {
            self.overlay.quality = None;
        }
        self.reveal_controls(cx);
    }

    /// Route remote navigation to the open picker.
    pub(super) fn quality_key(&mut self, key: super::Key, cx: &mut Context<'_, Self>) -> bool {
        let Some(size) = self.overlay.quality else {
            return false;
        };
        let tracks = &self.overlay.state.qualities;
        match key {
            super::Key::Back => self.overlay.quality = None,
            super::Key::Ok => self.choose_quality(size, cx),
            super::Key::Right | super::Key::Down => {
                self.overlay.quality = Some(
                    tracks
                        .iter()
                        .find(|(_, h)| *h > size)
                        .map_or(size, |(_, h)| *h),
                );
            }
            super::Key::Left | super::Key::Up => {
                self.overlay.quality = Some(
                    tracks
                        .iter()
                        .rev()
                        .find(|(_, h)| *h < size)
                        .map_or(size, |(_, h)| *h),
                );
            }
        }
        self.reveal_controls(cx);
        true
    }

    /// Project the player's available resolutions and confirmed selection.
    fn quality_picker(&mut self, cx: &mut Context<'_, Self>) -> gpui::AnyElement {
        let label = Message::YouTubeQuality
            .render(self.locale, &mut self.formats)
            .unwrap_or_default();
        let state = &self.overlay.state;
        let active = state
            .qualities
            .iter()
            .find(|(id, _)| Some(*id) == state.selected_track)
            .map(|(_, h)| *h);
        let quality = quality_label(active, self.locale, &mut self.formats, &label);
        let button = div()
            .id("quality")
            .px_2()
            .aria_label(quality.clone())
            .aria_expanded(self.overlay.quality.is_some())
            .child(quality)
            .activate(
                Role::Button,
                !state.qualities.is_empty(),
                cx.listener(|this, _, _, cx| {
                    this.toggle_quality(cx);
                    cx.stop_propagation();
                }),
            );
        let mut row = div().flex().flex_wrap().child(button);
        if let Some(highlight) = self.overlay.quality {
            let focus = self.appearance.paint(
                "",
                Item {
                    interaction: crate::appearance::Interaction::Focused,
                    ..Item::default()
                },
            );
            let mut options = div()
                .id("quality-options")
                .control(Role::ListBox)
                .aria_label(label)
                .flex()
                .flex_wrap();
            let check = Message::YouTubeResolutionCheck
                .render(self.locale, &mut self.formats)
                .unwrap_or_default();
            let mut previous = None;
            for &(_, size) in state.qualities.iter() {
                if previous == Some(size) {
                    continue;
                }
                previous = Some(size);
                let selected = active == Some(size);
                let resolution = Message::YouTubeResolution {
                    resolution: &size.to_string(),
                }
                .render(self.locale, &mut self.formats)
                .unwrap_or_default();
                options = options.child(
                    div()
                        .id(("quality-resolution", u64::from(size)))
                        .px_2()
                        .aria_label(resolution.clone())
                        .aria_selected(selected)
                        .border(self.appearance.metrics.control)
                        .flex()
                        .items_center()
                        .gap_1()
                        .when(size == highlight, |option| {
                            option
                                .border_color(focus.edge)
                                .rounded(gpui::px(focus.radius))
                                .bg(focus.surface)
                                .text_color(focus.text)
                                .aria_active_descendant()
                        })
                        .child(div().w_5().flex_none().when(selected, |mark| {
                            mark.text_color(if size == highlight {
                                focus.mark
                            } else {
                                self.appearance.accent
                            })
                            .child(check.clone())
                        }))
                        .child(resolution)
                        .activate(
                            Role::ListBoxOption,
                            true,
                            cx.listener(move |this, _, _, cx| {
                                this.choose_quality(size, cx);
                                cx.stop_propagation();
                            }),
                        ),
                );
            }
            row = row.child(options);
        }
        row.into_any_element()
    }

    /// Render the full-width seek target, the buffered span behind it and its pointer preview.
    #[expect(
        clippy::cast_possible_truncation,
        reason = "GPUI lengths use f32 and the seek fraction is clamped to the unit interval."
    )]
    fn seek_bar(
        &mut self,
        progress: f64,
        buffered: f64,
        cx: &mut Context<'_, Self>,
    ) -> gpui::AnyElement {
        let paint = self.appearance.paint("", Item::default());
        let label = Message::YouTubeSeek
            .render(self.locale, &mut self.formats)
            .unwrap_or_default();
        let bar = div()
            .id("seek")
            .control(Role::Slider)
            .aria_label(label)
            .w_full()
            .h_4()
            .bg(paint.edge);
        if self.overlay.state.duration > 0. {
            bar.cursor(if self.overlay.seeking.is_some() {
                CursorStyle::ClosedHand
            } else {
                CursorStyle::PointingHand
            })
            .a11y_synthetic_children(move |tree| {
                tree.parent_node().set_numeric_value(progress * 100.);
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, cx| {
                    this.overlay.seeking =
                        Some(fraction(event.position.x, window.viewport_size().width));
                    this.reveal_controls(cx);
                    cx.stop_propagation();
                }),
            )
            .relative()
            .child(
                div()
                    .absolute()
                    .left_0()
                    .h_full()
                    .w(relative(buffered as f32))
                    .bg(paint.text)
                    // BP-TOKEN-004: the theme's muted opacity, so the buffered span reads behind the elapsed fill.
                    .opacity(self.appearance.metrics.disabled_opacity),
            )
            .child(
                div()
                    .relative()
                    .h_full()
                    .w(relative(progress as f32))
                    .bg(self.appearance.accent)
                    .child(div().absolute().right_0().h_full().w_1().bg(paint.surface)),
            )
        } else {
            bar.unavailable()
        }
        .into_any_element()
    }

    /// Project native state into the progress bar and button row.
    pub(super) fn controls(&mut self, cx: &mut Context<'_, Self>) -> gpui::AnyElement {
        let paint = self.appearance.paint("", Item::default());
        let state = &self.overlay.state;
        let paused = state.paused;
        let progress = self
            .overlay
            .preview()
            .map_or_else(|| (state.elapsed / state.duration).clamp(0., 1.), f64::from);
        let buffered = (state.buffered / state.duration).clamp(0., 1.);
        let elapsed = self
            .overlay
            .preview()
            .map_or(state.elapsed, |_| progress * state.duration);
        let duration = if state.duration > 0. {
            timestamp(state.duration)
        } else {
            "—".into()
        };
        let timeline = Message::YouTubeTimeline {
            elapsed: &timestamp(elapsed),
            duration: &duration,
        }
        .render(self.locale, &mut self.formats)
        .unwrap_or_default();
        let volume = Message::YouTubeVolumeValue {
            value: &format!("{:.0}", state.volume),
        }
        .render(self.locale, &mut self.formats)
        .unwrap_or_default();
        let quality = self.quality_picker(cx);
        let bar = self.seek_bar(progress, buffered, cx);
        div()
            .id("transport-strip")
            .absolute()
            .bottom_0()
            .w_full()
            .bg(self.appearance.panel)
            .text_color(paint.text)
            .block_mouse_except_scroll()
            .on_mouse_move(
                cx.listener(|this, event: &gpui::MouseMoveEvent, window, cx| {
                    this.move_pointer(event.position.x, window, cx);
                    cx.stop_propagation();
                }),
            )
            .child(bar)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .child(self.transport_button(
                        "pause",
                        if paused {
                            Message::YouTubePlay
                        } else {
                            Message::YouTubePause
                        },
                        YouTubePlaybackControl::Pause,
                        cx,
                    ))
                    .child(timeline)
                    .child(quality)
                    .child(self.transport_button(
                        "quieter",
                        Message::YouTubeVolumeDown,
                        YouTubePlaybackControl::Quieter,
                        cx,
                    ))
                    .child(volume)
                    .child(self.transport_button(
                        "louder",
                        Message::YouTubeVolumeUp,
                        YouTubePlaybackControl::Louder,
                        cx,
                    )),
            )
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A paused video can deliver several identical old samples after click or drag release.
    #[test]
    fn released_seek_holds_its_position_until_native_confirmation() {
        let now = super::super::now_at_boundary();
        let mut overlay = Overlay {
            pending: Some((0.75, now)),
            ..Overlay::default()
        };
        let mut state = YouTubeTransportState {
            duration: 100.,
            elapsed: 10.,
            paused: true,
            volume: 75.,
            ..Default::default()
        };
        overlay.sample(state.clone(), now);
        assert_eq!(overlay.preview(), Some(0.75));
        overlay.seeking = Some(0.25);
        assert_eq!(overlay.preview(), Some(0.25));
        overlay.seeking = None;
        state.elapsed = 75.;
        overlay.sample(state, now);
        assert_eq!(overlay.preview(), None);
    }
}
