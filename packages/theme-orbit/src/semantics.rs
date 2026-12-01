//! Orbit's purposes and the immutable set each mode selects.
//! spec: docs/specs/token-machinery.spec.md#pairs-and-modes
use crate::{Orbit, primitives as p};
use token_kit::{
    kind::{Colour, Length, Opacity, RelativeLength, Typography},
    pair::Pair,
    tier::Semantic,
};

/// Orbit's modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mode {
    /// Dark void fields.
    Night,
    /// Light starlight fields.
    Dawn,
}

impl Mode {
    /// Every mode, for galleries and tests.
    pub const ALL: [Self; 2] = [Self::Night, Self::Dawn];
}

/// Orbit's semantic set for one mode. Only [`semantics`] builds it.
///
/// A mode replaces whole pairs, so a field and its signal always change together.
#[derive(Debug, Clone, Copy)]
pub struct Semantics {
    /// Signal on the rail's field.
    rail: Pair<Orbit>,
    /// Signal on the field of a selected station.
    station_selected: Pair<Orbit>,
    /// Halo around the focused station.
    halo_focused: Semantic<Orbit, Colour>,
    /// Corner radius of a station.
    radius_station: Semantic<Orbit, Length>,
}

impl Semantics {
    /// The Orbit type signal purpose.
    #[must_use]
    pub const fn type_signal(self) -> Semantic<Orbit, Typography> {
        Semantic::alias(p::TYPE_20_REGULAR)
    }
    /// The Orbit type rail title purpose.
    #[must_use]
    pub const fn type_rail_title(self) -> Semantic<Orbit, Typography> {
        Semantic::alias(p::TYPE_30_BOLD)
    }
    /// The Orbit width station purpose.
    #[must_use]
    pub const fn width_station(self) -> Semantic<Orbit, Length> {
        Semantic::alias(p::LINE_1)
    }
    /// The Orbit width halo purpose.
    #[must_use]
    pub const fn width_halo(self) -> Semantic<Orbit, Length> {
        Semantic::alias(p::LINE_2)
    }
    /// The Orbit size signal mark purpose.
    #[must_use]
    pub const fn size_signal_mark(self) -> Semantic<Orbit, RelativeLength> {
        Semantic::alias(p::MARK_HALF_REM)
    }
    /// The Orbit radius signal mark purpose.
    #[must_use]
    pub const fn radius_signal_mark(self) -> Semantic<Orbit, Length> {
        Semantic::alias(p::RADIUS_FULL)
    }
    /// The Orbit opacity offline purpose.
    #[must_use]
    pub const fn opacity_offline(self) -> Semantic<Orbit, Opacity> {
        Semantic::alias(p::ALPHA_60)
    }

    /// Returns the rail's field (surface) and signal (foreground).
    #[must_use]
    pub const fn colour_rail(self) -> Pair<Orbit> {
        self.rail
    }

    /// Returns the selected station's field and signal.
    #[must_use]
    pub const fn colour_station_selected(self) -> Pair<Orbit> {
        self.station_selected
    }

    /// Returns the focus halo colour, which contrasts with both the rail field and the selected station field.
    #[must_use]
    pub const fn colour_halo_focused(self) -> Semantic<Orbit, Colour> {
        self.halo_focused
    }

    /// Returns the corner radius of a station.
    #[must_use]
    pub const fn radius_station(self) -> Semantic<Orbit, Length> {
        self.radius_station
    }
}

/// Returns the semantic set the mode selects.
#[must_use]
pub const fn semantics(mode: Mode) -> Semantics {
    let radius_station = Semantic::alias(p::RADIUS_24);
    match mode {
        Mode::Night => Semantics {
            rail: Pair::new(
                Semantic::alias(p::VOID_950),
                Semantic::alias(p::STARLIGHT_100),
            ),
            station_selected: Pair::new(
                Semantic::alias(p::NEBULA_600),
                Semantic::alias(p::STARLIGHT_100),
            ),
            halo_focused: Semantic::alias(p::COMET_300),
            radius_station,
        },
        Mode::Dawn => Semantics {
            rail: Pair::new(
                Semantic::alias(p::STARLIGHT_50),
                Semantic::alias(p::VOID_950),
            ),
            station_selected: Pair::new(
                Semantic::alias(p::NEBULA_400),
                Semantic::alias(p::VOID_950),
            ),
            halo_focused: Semantic::alias(p::COMET_900),
            radius_station,
        },
    }
}

#[cfg(test)]
mod tests {
    //! Every mode resolves only to declared primitives and meets contrast against every colour it borders.
    use super::{Mode, semantics};
    use crate::{knobs::station_halo, primitives::COLOURS};
    use token_kit::contrast::{NON_TEXT, TEXT, ratio};

    /// No mode introduces a raw colour of its own.
    #[test]
    fn modes_use_declared_primitives() {
        for mode in Mode::ALL {
            let set = semantics(mode);
            for colour in [
                set.colour_rail().surface(),
                set.colour_rail().foreground(),
                set.colour_station_selected().surface(),
                set.colour_station_selected().foreground(),
                set.colour_halo_focused(),
            ] {
                assert!(
                    COLOURS.iter().any(|p| token_kit::tier::Semantic::alias(*p).resolve() == colour.resolve()),
                    "{mode:?} resolves to an undeclared colour"
                );
            }
        }
    }

    /// BP-TOKEN-011: Signals, the selected field and the station halo knob meet their thresholds in every mode.
    #[test]
    fn contrast() {
        for mode in Mode::ALL {
            let set = semantics(mode);
            let (rail, selected) = (set.colour_rail(), set.colour_station_selected());
            let field = rail.surface().resolve();
            let selected_field = selected.surface().resolve();
            let halo = station_halo(set).resolve();
            assert!(rail.contrast().meets(TEXT), "{mode:?} signal");
            assert!(selected.contrast().meets(TEXT), "{mode:?} selected signal");
            assert!(
                ratio(selected_field, field).meets(NON_TEXT),
                "{mode:?} selected field"
            );
            assert!(ratio(halo, field).meets(NON_TEXT), "{mode:?} halo on field");
            assert!(
                ratio(halo, selected_field).meets(NON_TEXT),
                "{mode:?} halo on selected"
            );
        }
    }
}
