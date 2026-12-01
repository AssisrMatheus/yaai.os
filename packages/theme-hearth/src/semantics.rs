//! Hearth's purposes and the immutable set each mode selects.
//! spec: docs/specs/token-machinery.spec.md#pairs-and-modes
use crate::{Hearth, primitives as p};
use token_kit::{
    kind::{Colour, Length, Opacity, RelativeLength, Typography},
    pair::Pair,
    tier::Semantic,
};

/// Hearth's modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    /// Dark, warm surfaces.
    Evening,
    /// Light linen surfaces.
    Daylight,
}

impl Mode {
    /// Every mode, for galleries and tests.
    pub const ALL: [Self; 2] = [Self::Evening, Self::Daylight];
}

/// Hearth's semantic set for one mode. Only [`semantics`] builds it.
///
/// A mode replaces whole pairs, so a pair's surface and foreground always change together.
#[derive(Debug, Clone, Copy)]
pub struct Semantics {
    /// Text on the content surface.
    content: Pair<Hearth>,
    /// Text on the fill of a selected option.
    selected: Pair<Hearth>,
    /// Edge of the focused option.
    edge_focused: Semantic<Hearth, Colour>,
    /// Edge of an option at rest.
    edge_rest: Semantic<Hearth, Colour>,
    /// Corner radius of an option.
    radius_option: Semantic<Hearth, Length>,
}

impl Semantics {
    /// The Hearth type choice purpose.
    #[must_use]
    pub const fn type_choice(self) -> Semantic<Hearth, Typography> {
        Semantic::alias(p::TYPE_20_REGULAR)
    }
    /// The Hearth type heading purpose.
    #[must_use]
    pub const fn type_heading(self) -> Semantic<Hearth, Typography> {
        Semantic::alias(p::TYPE_30_BOLD)
    }
    /// The Hearth width option purpose.
    #[must_use]
    pub const fn width_option(self) -> Semantic<Hearth, Length> {
        Semantic::alias(p::LINE_1)
    }
    /// The Hearth width action purpose.
    #[must_use]
    pub const fn width_action(self) -> Semantic<Hearth, Length> {
        Semantic::alias(p::LINE_2)
    }
    /// The Hearth size choice mark purpose.
    #[must_use]
    pub const fn size_choice_mark(self) -> Semantic<Hearth, RelativeLength> {
        Semantic::alias(p::MARK_HALF_REM)
    }
    /// The Hearth radius choice mark purpose.
    #[must_use]
    pub const fn radius_choice_mark(self) -> Semantic<Hearth, Length> {
        Semantic::alias(p::RADIUS_FULL)
    }
    /// The Hearth opacity unavailable purpose.
    #[must_use]
    pub const fn opacity_unavailable(self) -> Semantic<Hearth, Opacity> {
        Semantic::alias(p::ALPHA_60)
    }

    /// Returns the content surface and its foreground.
    #[must_use]
    pub const fn colour_content(self) -> Pair<Hearth> {
        self.content
    }

    /// Returns the selected fill and its foreground.
    #[must_use]
    pub const fn colour_selected(self) -> Pair<Hearth> {
        self.selected
    }

    /// Returns the focused edge colour, which contrasts with both the content surface and the selected fill.
    #[must_use]
    pub const fn colour_edge_focused(self) -> Semantic<Hearth, Colour> {
        self.edge_focused
    }

    /// Returns the edge colour of an option at rest.
    #[must_use]
    pub const fn colour_edge_rest(self) -> Semantic<Hearth, Colour> {
        self.edge_rest
    }

    /// Returns the corner radius of an option.
    #[must_use]
    pub const fn radius_option(self) -> Semantic<Hearth, Length> {
        self.radius_option
    }
}

/// Returns the semantic set the mode selects.
#[must_use]
pub const fn semantics(mode: Mode) -> Semantics {
    let radius_option = Semantic::alias(p::RADIUS_12);
    match mode {
        Mode::Evening => Semantics {
            content: Pair::new(Semantic::alias(p::UMBER_900), Semantic::alias(p::LINEN_100)),
            selected: Pair::new(Semantic::alias(p::EMBER_500), Semantic::alias(p::UMBER_900)),
            edge_focused: Semantic::alias(p::LINEN_100),
            edge_rest: Semantic::alias(p::UMBER_400),
            radius_option,
        },
        Mode::Daylight => Semantics {
            content: Pair::new(Semantic::alias(p::LINEN_50), Semantic::alias(p::UMBER_900)),
            selected: Pair::new(Semantic::alias(p::EMBER_400), Semantic::alias(p::UMBER_900)),
            edge_focused: Semantic::alias(p::UMBER_900),
            edge_rest: Semantic::alias(p::UMBER_500),
            radius_option,
        },
    }
}

#[cfg(test)]
mod tests {
    //! Every mode resolves only to declared primitives and meets contrast against every colour it borders.
    use super::{Mode, semantics};
    use crate::{knobs::option_edge, primitives::COLOURS};
    use token_kit::contrast::{NON_TEXT, TEXT, ratio};

    /// No mode introduces a raw colour of its own.
    #[test]
    fn modes_use_declared_primitives() {
        for mode in Mode::ALL {
            let set = semantics(mode);
            for colour in [
                set.colour_content().surface(),
                set.colour_content().foreground(),
                set.colour_selected().surface(),
                set.colour_selected().foreground(),
                set.colour_edge_focused(),
                set.colour_edge_rest(),
            ] {
                assert!(
                    COLOURS.iter().any(|p| token_kit::tier::Semantic::alias(*p).resolve() == colour.resolve()),
                    "{mode:?} resolves to an undeclared colour"
                );
            }
        }
    }

    /// BP-TOKEN-011: Text, the selected fill and the option edge knob at rest and focused meet their thresholds in every mode.
    #[test]
    fn contrast() {
        for mode in Mode::ALL {
            let set = semantics(mode);
            let (content, selected) = (set.colour_content(), set.colour_selected());
            let surface = content.surface().resolve();
            let fill = selected.surface().resolve();
            let edge = option_edge(set);
            let focused = edge.retune(set.colour_edge_focused()).resolve();
            assert!(content.contrast().meets(TEXT), "{mode:?} text");
            assert!(selected.contrast().meets(TEXT), "{mode:?} selected text");
            assert!(ratio(fill, surface).meets(NON_TEXT), "{mode:?} fill");
            assert!(
                ratio(edge.resolve(), surface).meets(NON_TEXT),
                "{mode:?} rest edge"
            );
            assert!(
                ratio(focused, surface).meets(NON_TEXT),
                "{mode:?} focus on surface"
            );
            assert!(
                ratio(focused, fill).meets(NON_TEXT),
                "{mode:?} focus on fill"
            );
        }
    }
}
