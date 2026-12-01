//! Convert resolved theme components to GPUI paint values at the last boundary.
//! spec: docs/specs/gpui-adapter.spec.md

use crate::launch::Theme;
use gpui::{FontWeight, Hsla, Pixels, Rems, px, rems, rgb};
use hearth_components as hearth;
use orbit_components as orbit;
use token_kit::kind::{Srgb, Typography};
use ui_primitives::Position;

/// Active visual program with its semantic values resolved for the current mode.
#[derive(Clone, Copy)]
pub(super) struct Appearance {
    /// Active theme's component contract.
    set: Set,
    /// Native values shared by the shell and its component projections.
    pub(super) metrics: Metrics,
}

/// Only one theme's token types can populate its component props.
#[derive(Clone, Copy)]
enum Set {
    /// Hearth's selected mode.
    Hearth(hearth::Semantics),
    /// Orbit's selected mode.
    Orbit(orbit::Semantics),
}

/// A theme-owned type scale entry expressed in GPUI units.
#[derive(Clone, Copy)]
pub(super) struct TypeStyle {
    /// Size relative to the current window rem.
    pub(super) size: Rems,
    /// Weight supported by the font.
    pub(super) weight: FontWeight,
}

impl From<Typography> for TypeStyle {
    fn from(value: Typography) -> Self {
        Self {
            size: rems(value.rems),
            weight: FontWeight(f32::from(value.weight)),
        }
    }
}

/// Native units resolved from the active theme before a component renders.
#[derive(Clone, Copy)]
pub(super) struct Metrics {
    /// Default interface text.
    pub(super) body: TypeStyle,
    /// Main route heading.
    pub(super) heading: TypeStyle,
    /// Outline of an unfocused option.
    pub(super) rest: Pixels,
    /// Focus indicator or action control outline.
    pub(super) control: Pixels,
    /// Selection marker's diameter.
    pub(super) marker: Rems,
    /// Selection marker's corner radius.
    pub(super) marker_radius: Pixels,
    /// Disabled option opacity.
    pub(super) disabled_opacity: f32,
}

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
    /// Resolve a mode once, keeping the two theme namespaces separate.
    pub(super) fn new(theme: Theme, alternate: bool) -> Self {
        let (set, metrics) = match theme {
            Theme::Hearth => {
                let set = hearth::semantics(if alternate {
                    hearth::Mode::Daylight
                } else {
                    hearth::Mode::Evening
                });
                (
                    Set::Hearth(set),
                    Metrics {
                        body: set.type_choice().resolve().into(),
                        heading: set.type_heading().resolve().into(),
                        rest: px(f32::from(set.width_option().resolve().get())),
                        control: px(f32::from(set.width_action().resolve().get())),
                        marker: rems(set.size_choice_mark().resolve()),
                        marker_radius: px(f32::from(set.radius_choice_mark().resolve().get())),
                        disabled_opacity: set.opacity_unavailable().resolve(),
                    },
                )
            }
            Theme::Orbit => {
                let set = orbit::semantics(if alternate {
                    orbit::Mode::Dawn
                } else {
                    orbit::Mode::Night
                });
                (
                    Set::Orbit(set),
                    Metrics {
                        body: set.type_signal().resolve().into(),
                        heading: set.type_rail_title().resolve().into(),
                        rest: px(f32::from(set.width_station().resolve().get())),
                        control: px(f32::from(set.width_halo().resolve().get())),
                        marker: rems(set.size_signal_mark().resolve()),
                        marker_radius: px(f32::from(set.radius_signal_mark().resolve().get())),
                        disabled_opacity: set.opacity_offline().resolve(),
                    },
                )
            }
        };
        Self { set, metrics }
    }

    /// Theme owning the current presentation.
    pub(super) const fn theme(self) -> Theme {
        match self.set {
            Set::Hearth(_) => Theme::Hearth,
            Set::Orbit(_) => Theme::Orbit,
        }
    }
    /// Ask the owning component to resolve its own variant, mode and semantics.
    pub(super) fn paint(self, name: &str, item: Item) -> Paint {
        match self.set {
            Set::Hearth(set) => {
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
                    set,
                );
                Paint {
                    surface: colour(row.colours.surface().resolve()),
                    text: colour(row.colours.foreground().resolve()),
                    edge: colour(row.edge.resolve()),
                    radius: f32::from(row.radius.resolve().get()),
                }
            }
            Set::Orbit(set) => {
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
                    set,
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
