//! Convert resolved theme components to GPUI paint values at the last boundary.
//! spec: docs/specs/gpui-adapter.spec.md

use crate::launch::Theme;
use gpui::{Hsla, rgb};
use hearth_components as hearth;
use orbit_components as orbit;
use token_kit::kind::Srgb;
use ui_primitives::Position;

/// Active theme and mode.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Appearance(pub(super) Theme, pub(super) bool);

/// Platform paint values after resolving a single component.
#[derive(Clone, Copy)]
pub(super) struct Paint {
    /// Paired background.
    pub(super) surface: Hsla,
    /// Paired text.
    pub(super) text: Hsla,
    /// Focus or resting outline.
    pub(super) edge: Hsla,
    /// Semantic corner size.
    pub(super) radius: f32,
}

/// Mutually exclusive option interaction states.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Interaction {
    /// Available and unfocused.
    #[default]
    Ready,
    /// Receives remote activation.
    Focused,
    /// Excluded from activation.
    Disabled,
}
/// Option availability, focus and selection in renderer-neutral form.
#[derive(Clone, Copy, Default)]
pub(super) struct Item {
    /// Position within the logical list.
    pub(super) index: usize,
    /// Total option count.
    pub(super) count: usize,
    /// Independently focused.
    pub(super) interaction: Interaction,
    /// Independently selected.
    pub(super) selected: bool,
    /// Theme's second variant.
    pub(super) variant: bool,
}

/// Convert the theme's opaque sRGB token without reinterpreting colour space.
fn colour(value: Srgb) -> Hsla {
    rgb(u32::from_be_bytes([
        0,
        value.red(),
        value.green(),
        value.blue(),
    ]))
    .into()
}

impl Appearance {
    /// Ask the owning component to resolve its own variant, mode and semantics.
    pub(super) fn paint(self, name: &str, item: Item) -> Paint {
        match self.0 {
            Theme::Hearth => {
                let part = hearth::OptionPart {
                    name,
                    position: Position(item.index),
                    count: item.count,
                    state: if item.interaction == Interaction::Disabled {
                        hearth::State::Unavailable
                    } else if item.interaction == Interaction::Focused {
                        hearth::State::Focused
                    } else {
                        hearth::State::Enabled
                    },
                    selection: if item.selected {
                        hearth::Selection::Selected
                    } else {
                        hearth::Selection::Unselected
                    },
                };
                let row = hearth::describe(
                    if item.variant {
                        hearth::Variant::Compact
                    } else {
                        hearth::Variant::Standard
                    },
                    part,
                    hearth::semantics(if self.1 {
                        hearth::Mode::Daylight
                    } else {
                        hearth::Mode::Evening
                    }),
                );
                Paint {
                    surface: colour(row.colours.surface().resolve()),
                    text: colour(row.colours.foreground().resolve()),
                    edge: colour(row.edge.resolve()),
                    radius: f32::from(row.radius.resolve().get()),
                }
            }
            Theme::Orbit => {
                let part = orbit::OptionPart {
                    name,
                    position: Position(item.index),
                    count: item.count,
                    state: if item.interaction == Interaction::Disabled {
                        orbit::State::Unavailable
                    } else if item.interaction == Interaction::Focused {
                        orbit::State::Focused
                    } else {
                        orbit::State::Enabled
                    },
                    selection: if item.selected {
                        orbit::Selection::Selected
                    } else {
                        orbit::Selection::Unselected
                    },
                };
                let station = orbit::describe(
                    if item.variant {
                        orbit::Variant::Destination
                    } else {
                        orbit::Variant::Station
                    },
                    part,
                    orbit::semantics(if self.1 {
                        orbit::Mode::Dawn
                    } else {
                        orbit::Mode::Night
                    }),
                );
                Paint {
                    surface: colour(station.colours.surface().resolve()),
                    text: colour(station.colours.foreground().resolve()),
                    edge: colour(station.halo.resolve()),
                    radius: f32::from(station.radius.resolve().get()),
                }
            }
        }
    }
}
