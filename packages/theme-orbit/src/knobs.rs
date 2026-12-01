//! Orbit's component knobs, each backed by a semantic purpose.
//! spec: docs/specs/token-machinery.spec.md#component-knobs
//!
//! ```
//! use theme_orbit::{knobs::station_halo, semantics::{Mode, semantics}};
//! let set = semantics(Mode::Night);
//! let _signal = station_halo(set).retune(set.colour_rail().foreground());
//! ```
//!
//! The halo knob takes a colour purpose, never a length:
//!
//! ```compile_fail,E0308
//! use theme_orbit::{knobs::station_halo, semantics::{Mode, semantics}};
//! let set = semantics(Mode::Night);
//! let _signal = station_halo(set).retune(set.radius_station());
//! ```
use crate::{Orbit, semantics::Semantics};
use token_kit::{
    kind::Colour,
    tier::{ComponentId, Knob},
};

/// Orbit Station, documented in `docs/components/orbit-station.component.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Station;

impl ComponentId for Station {}

/// Returns the halo knob of Orbit Station, at the focus halo by default.
#[must_use]
pub const fn station_halo(set: Semantics) -> Knob<Orbit, Colour, Station> {
    Knob::new(set.colour_halo_focused())
}
