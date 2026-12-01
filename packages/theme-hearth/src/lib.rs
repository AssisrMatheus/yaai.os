//! Hearth's complete token set: private primitives, a semantic set per mode and component knobs.
//! spec: docs/specs/token-machinery.spec.md#theme-sets
//!
//! Primitives are private to this crate:
//!
//! ```
//! use theme_hearth::semantics::{Mode, semantics};
//! let _content = semantics(Mode::Evening).colour_content();
//! ```
//!
//! ```compile_fail,E0603
//! use theme_hearth::primitives;
//! ```
//!
//! Another crate cannot forge Hearth's key to declare a primitive:
//!
//! ```compile_fail,E0423
//! use theme_hearth::{Hearth, Key};
//! use token_kit::{kind::{Colour, Srgb}, tier::Primitive};
//! let _forged = Primitive::<Hearth, Colour>::new(Key(()), Srgb::new(255, 0, 0));
//! ```
#![no_std]

mod manifest;
pub use manifest::manifest;

pub mod knobs;
mod primitives;
pub mod semantics;

/// The Hearth theme. Its tokens never mix with another theme's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Hearth;

/// Proof of ownership that only this crate constructs, so only Hearth declares Hearth primitives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key(());

impl token_kit::tier::Theme for Hearth {
    type Key = Key;
}
