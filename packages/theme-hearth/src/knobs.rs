//! Hearth's component knobs, each backed by a semantic purpose.
//! spec: docs/specs/token-machinery.spec.md#component-knobs
//!
//! ```
//! use theme_hearth::{knobs::option_edge, semantics::{Mode, semantics}};
//! let set = semantics(Mode::Evening);
//! let _focused = option_edge(set).retune(set.colour_edge_focused());
//! ```
//!
//! The edge knob takes a colour purpose, never a length:
//!
//! ```compile_fail,E0308
//! use theme_hearth::{knobs::option_edge, semantics::{Mode, semantics}};
//! let set = semantics(Mode::Evening);
//! let _focused = option_edge(set).retune(set.radius_option());
//! ```
use crate::{Hearth, semantics::Semantics};
use token_kit::{
    kind::Colour,
    tier::{ComponentId, Knob},
};

/// Hearth Choice, documented in `docs/components/hearth-choice.component.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Choice;

impl ComponentId for Choice {}

/// Returns the option edge knob of Hearth Choice, at rest by default.
#[must_use]
pub const fn option_edge(set: Semantics) -> Knob<Hearth, Colour, Choice> {
    Knob::new(set.colour_edge_rest())
}
