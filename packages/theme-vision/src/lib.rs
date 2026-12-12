//! Vision's complete token set: private primitives, a semantic set per mode and component knobs.
//! spec: docs/specs/token-machinery.spec.md#theme-sets
//!
//! Primitives are private to this crate:
//!
//! ```
//! use theme_vision::semantics::{Mode, semantics};
//! let _content = semantics(Mode::Glass).colour_content();
//! ```
//!
//! ```compile_fail,E0603
//! use theme_vision::primitives;
//! ```
//!
//! Another crate cannot forge Vision's key to declare a primitive:
//!
//! ```compile_fail,E0423
//! use theme_vision::{Vision, Key};
//! use token_kit::{kind::{Colour, Srgb}, tier::Primitive};
//! let _forged = Primitive::<Vision, Colour>::new(Key(()), Srgb::new(255, 0, 0));
//! ```
#![no_std]

mod manifest;
pub use manifest::manifest;

pub mod knobs;
mod primitives;
pub mod semantics;

/// The Vision theme. Its tokens never mix with another theme's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Vision;

/// Proof of ownership that only this crate constructs, so only Vision declares Vision primitives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key(());

impl token_kit::tier::Theme for Vision {
    type Key = Key;
}
