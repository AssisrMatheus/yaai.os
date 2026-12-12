//! Vision's purposes and the immutable set each mode selects.
//! spec: docs/specs/token-machinery.spec.md#pairs-and-modes
use crate::{Vision, primitives as p};
use token_kit::{
    kind::{Colour, Length, Opacity, RelativeLength, Typography},
    pair::Pair,
    tier::Semantic,
};

/// Vision's modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    /// Tinted translucent panels.
    Glass,
    /// Solid panels.
    Opaque,
}

impl Mode {
    /// Compare the other material without changing the active screen.
    #[must_use]
    pub const fn toggled(self) -> Self {
        match self {
            Self::Glass => Self::Opaque,
            Self::Opaque => Self::Glass,
        }
    }

    /// Every mode, for galleries and tests.
    pub const ALL: [Self; 2] = [Self::Glass, Self::Opaque];
}

/// The immutable set for one mode. Only panel material varies by mode.
#[derive(Debug, Clone, Copy)]
pub struct Semantics {
    /// Lit edge and foreground.
    top: Pair<Vision>,
    /// Fraction of the panel backing retained above content.
    panel: Semantic<Vision, Opacity>,
}

impl Semantics {
    /// Background of the entire window and its main text.
    #[must_use]
    pub const fn colour_canvas(self) -> Pair<Vision> {
        Pair::new(Semantic::alias(p::SLATE_950), Semantic::alias(p::IVORY_50))
    }

    /// Unfocused control surface and primary text.
    #[must_use]
    pub const fn colour_content(self) -> Pair<Vision> {
        Pair::new(Semantic::alias(p::SLATE_900), Semantic::alias(p::IVORY_50))
    }

    /// Warm focus fill and the ink for both text and selection marks over it.
    #[must_use]
    pub const fn colour_focused(self) -> Pair<Vision> {
        Pair::new(Semantic::alias(p::IVORY_50), Semantic::alias(p::SLATE_950))
    }

    /// Supporting text on dark surfaces.
    #[must_use]
    pub const fn colour_secondary(self) -> Semantic<Vision, Colour> {
        Semantic::alias(p::SLATE_200)
    }

    /// Persistent selection on dark surfaces.
    #[must_use]
    pub const fn colour_accent(self) -> Semantic<Vision, Colour> {
        Semantic::alias(p::MINT_200)
    }

    /// Upper edge of the panel and its foreground.
    #[must_use]
    pub const fn colour_panel_top(self) -> Pair<Vision> {
        self.top
    }

    /// Backing only. Text and focus retain full contrast.
    #[must_use]
    pub const fn opacity_panel(self) -> Semantic<Vision, Opacity> {
        self.panel
    }

    /// Corners of thumbnail clips.
    #[must_use]
    pub const fn radius_artwork(self) -> Semantic<Vision, Length> {
        Semantic::alias(p::RADIUS_8)
    }

    /// Corners of floating control groups.
    #[must_use]
    pub const fn radius_panel(self) -> Semantic<Vision, Length> {
        Semantic::alias(p::RADIUS_24)
    }

    /// Text style for choices and actions.
    #[must_use]
    pub const fn type_choice(self) -> Semantic<Vision, Typography> {
        Semantic::alias(p::TYPE_20_REGULAR)
    }

    /// Text style for the current route heading.
    #[must_use]
    pub const fn type_heading(self) -> Semantic<Vision, Typography> {
        Semantic::alias(p::TYPE_30_BOLD)
    }

    /// Resting outline width.
    #[must_use]
    pub const fn width_option(self) -> Semantic<Vision, Length> {
        Semantic::alias(p::LINE_1)
    }

    /// Focus and action outline width.
    #[must_use]
    pub const fn width_action(self) -> Semantic<Vision, Length> {
        Semantic::alias(p::LINE_2)
    }

    /// Diameter of the selection mark in rems.
    #[must_use]
    pub const fn size_choice_mark(self) -> Semantic<Vision, RelativeLength> {
        Semantic::alias(p::MARK_HALF_REM)
    }

    /// Rounding for the selection mark.
    #[must_use]
    pub const fn radius_choice_mark(self) -> Semantic<Vision, Length> {
        Semantic::alias(p::RADIUS_FULL)
    }

    /// Opacity of disabled controls.
    #[must_use]
    pub const fn opacity_unavailable(self) -> Semantic<Vision, Opacity> {
        Semantic::alias(p::ALPHA_60)
    }

    /// Edge distinguishing the focus fill from surrounding surfaces.
    #[must_use]
    pub const fn colour_edge_focused(self) -> Semantic<Vision, Colour> {
        Semantic::alias(p::SLATE_500)
    }

    /// Low-emphasis outline on controls.
    #[must_use]
    pub const fn colour_edge_rest(self) -> Semantic<Vision, Colour> {
        Semantic::alias(p::SLATE_500)
    }

    /// Corners of buttons and options.
    #[must_use]
    pub const fn radius_option(self) -> Semantic<Vision, Length> {
        Semantic::alias(p::RADIUS_12)
    }
}

/// Resolve the material once for a complete tree.
/// spec: docs/specs/token-machinery.spec.md#vision-roles
#[must_use]
pub const fn semantics(mode: Mode) -> Semantics {
    let (surface, opacity) = match mode {
        Mode::Glass => (p::SLATE_800, p::ALPHA_86),
        Mode::Opaque => (p::SLATE_900, p::ALPHA_100),
    };
    Semantics {
        top: Pair::new(Semantic::alias(surface), Semantic::alias(p::IVORY_50)),
        panel: Semantic::alias(opacity),
    }
}

#[cfg(test)]
mod tests {
    //! Contrast, ownership and identical geometry across modes.
    use super::{Mode, semantics};
    use crate::{knobs::option_edge, primitives::COLOURS};
    use token_kit::contrast::{NON_TEXT, TEXT, ratio};

    /// spec: docs/specs/token-machinery.spec.md#contrast
    #[test]
    fn colours_are_declared_and_legible_in_every_mode() {
        for mode in Mode::ALL {
            let set = semantics(mode);
            let canvas = set.colour_canvas();
            let content = set.colour_content();
            let focus = set.colour_focused();
            let panel = set.colour_panel_top();
            let edge = option_edge(set);
            let ring = edge.retune(set.colour_edge_focused()).resolve();
            let accent = set.colour_accent().resolve();
            let secondary = set.colour_secondary().resolve();
            let declared = COLOURS.map(|p| token_kit::tier::Semantic::alias(p).resolve());
            for pair in [canvas, content, panel, focus] {
                assert!(pair.contrast().meets(TEXT), "{mode:?} {pair:?}");
                assert!(declared.contains(&pair.surface().resolve()));
                assert!(declared.contains(&pair.foreground().resolve()));
                assert!(ratio(ring, pair.surface().resolve()).meets(NON_TEXT));
            }
            for colour in [accent, secondary, ring, edge.resolve()] {
                assert!(declared.contains(&colour));
            }
            for surface in [
                canvas.surface().resolve(),
                content.surface().resolve(),
                panel.surface().resolve(),
            ] {
                assert!(ratio(secondary, surface).meets(TEXT));
                for mark in [accent, edge.resolve(), focus.surface().resolve()] {
                    assert!(ratio(mark, surface).meets(NON_TEXT));
                }
            }
        }
    }

    /// spec: docs/specs/token-machinery.spec.md#vision-roles
    #[test]
    fn material_does_not_resize_controls() {
        let glass = semantics(Mode::Glass).opacity_panel().resolve();
        assert!(glass > 0. && glass < 1.);
        assert_eq!(
            semantics(Mode::Opaque).opacity_panel().resolve().to_bits(),
            1.0_f32.to_bits()
        );
        for mode in Mode::ALL {
            let set = semantics(mode);
            assert_eq!(set.radius_option().resolve().get(), 12);
            assert_eq!(set.radius_artwork().resolve().get(), 8);
            assert_eq!(set.radius_panel().resolve().get(), 24);
        }
    }
}
