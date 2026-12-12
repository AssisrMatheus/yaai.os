//! Convert resolved theme components to GPUI paint values at the last boundary.
//! spec: docs/specs/gpui-adapter.spec.md#vision-presentation

use gpui::{
    Background, FontWeight, Hsla, Pixels, Rems, div, linear_color_stop, linear_gradient,
    prelude::*, px, rems, rgb,
};
use token_kit::kind::{Srgb, Typography};
use ui_primitives::Position;
use vision_components as vision;

/// Active visual program with its semantic values resolved for the current mode.
#[derive(Clone, Copy)]
pub(super) struct Appearance {
    /// Active theme's component contract.
    set: vision::Semantics,
    /// Background behind all controls.
    pub(super) canvas: Hsla,
    /// Supporting copy on the canvas.
    pub(super) secondary: Hsla,
    /// Playback progress and persistent selection.
    pub(super) accent: Hsla,
    /// Panel backing, kept separate from its opaque children.
    pub(super) panel: Background,
    /// Native values shared by the shell and its component projections.
    pub(super) metrics: Metrics,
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
    /// Artwork clip.
    pub(super) artwork: Pixels,
    /// Floating group corners.
    pub(super) panel: Pixels,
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
    /// Leading indicator colour.
    pub(super) mark: Hsla,
    /// Focus or resting outline.
    pub(super) edge: Hsla,
    /// Semantic corner size.
    pub(super) radius: f32,
}

pub(super) use vision::State as Interaction;

impl Metrics {
    /// Reserve the same space for a persistent selection in every state.
    pub(super) fn selection_mark(self, selected: bool, colour: Hsla) -> impl IntoElement {
        div()
            .size(self.marker)
            .rounded(self.marker_radius)
            .flex_none()
            .when(selected, |mark| mark.bg(colour))
    }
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
    /// Presentation density.
    pub(super) variant: vision::Variant,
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
    /// Resolve panel material and native metrics together on a mode change.
    pub(super) fn new(mode: vision::Mode) -> Self {
        let set = vision::semantics(mode);
        let surface = colour(set.colour_content().surface().resolve());
        let alpha = set.opacity_panel().resolve();
        Self {
            set,
            canvas: colour(set.colour_canvas().surface().resolve()),
            secondary: colour(set.colour_secondary().resolve()),
            accent: colour(set.colour_accent().resolve()),
            panel: linear_gradient(
                180.,
                linear_color_stop(colour(set.colour_panel_top().surface().resolve()), 0.),
                linear_color_stop(surface.opacity(alpha), 1.),
            ),
            metrics: Metrics {
                body: set.type_choice().resolve().into(),
                heading: set.type_heading().resolve().into(),
                rest: px(f32::from(set.width_option().resolve().get())),
                control: px(f32::from(set.width_action().resolve().get())),
                marker: rems(set.size_choice_mark().resolve()),
                marker_radius: px(f32::from(set.radius_choice_mark().resolve().get())),
                disabled_opacity: set.opacity_unavailable().resolve(),
                panel: px(f32::from(set.radius_panel().resolve().get())),
                artwork: px(f32::from(set.radius_artwork().resolve().get())),
            },
        }
    }

    /// Resolve appearance through the same component projection as the gallery.
    pub(super) fn paint(self, name: &str, item: Item) -> Paint {
        let part = vision::OptionPart {
            name,
            position: Position(item.index),
            count: item.count,
            state: item.interaction,
            selection: if item.selected {
                vision::Selection::Selected
            } else {
                vision::Selection::Unselected
            },
        };
        let row = vision::describe(item.variant, part, self.set);
        Paint {
            surface: colour(row.colours.surface().resolve()),
            text: colour(row.colours.foreground().resolve()),
            edge: colour(row.edge.resolve()),
            mark: colour(row.mark.resolve()),
            radius: f32::from(row.radius.resolve().get()),
        }
    }
}
