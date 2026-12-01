//! Orbit's complete token set: private primitives, a semantic set per mode and component knobs.
//! spec: docs/specs/token-machinery.spec.md#theme-sets
//!
//! Primitives are private to this crate:
//!
//! ```
//! use theme_orbit::semantics::{Mode, semantics};
//! let _rail = semantics(Mode::Night).colour_rail();
//! ```
//!
//! ```compile_fail,E0603
//! use theme_orbit::primitives;
//! ```
//!
//! Another crate cannot forge Orbit's key to declare a primitive:
//!
//! ```compile_fail,E0423
//! use theme_orbit::{Key, Orbit};
//! use token_kit::{kind::{Colour, Srgb}, tier::Primitive};
//! let _forged = Primitive::<Orbit, Colour>::new(Key(()), Srgb::new(255, 0, 0));
//! ```
#![no_std]

mod manifest;
pub use manifest::manifest;

pub mod knobs;
mod primitives;
pub mod semantics;

/// The Orbit theme. Its tokens never mix with another theme's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Orbit;

/// Proof of ownership that only this crate constructs, so only Orbit declares Orbit primitives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key(());

impl token_kit::tier::Theme for Orbit {
    type Key = Key;
}
