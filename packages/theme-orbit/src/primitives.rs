//! Orbit's raw values. Only semantic declarations in this crate reference them.
//! spec: docs/specs/token-machinery.spec.md#tiers
use crate::{Key, Orbit};
use token_kit::{
    kind::{Colour, Length, Px, Srgb},
    tier::Primitive,
};

/// The key every Orbit primitive is declared with.
const KEY: Key = Key(());

/// Near-black void.
pub(crate) const VOID_950: Primitive<Orbit, Colour> = Primitive::new(KEY, Srgb::new(11, 14, 26));
/// Lightest starlight.
pub(crate) const STARLIGHT_50: Primitive<Orbit, Colour> =
    Primitive::new(KEY, Srgb::new(245, 247, 255));
/// Light starlight.
pub(crate) const STARLIGHT_100: Primitive<Orbit, Colour> =
    Primitive::new(KEY, Srgb::new(230, 236, 255));
/// Bright nebula.
pub(crate) const NEBULA_400: Primitive<Orbit, Colour> =
    Primitive::new(KEY, Srgb::new(108, 128, 230));
/// Deep nebula.
pub(crate) const NEBULA_600: Primitive<Orbit, Colour> = Primitive::new(KEY, Srgb::new(82, 95, 173));
/// Bright comet.
pub(crate) const COMET_300: Primitive<Orbit, Colour> =
    Primitive::new(KEY, Srgb::new(111, 227, 208));
/// Darkest comet.
pub(crate) const COMET_900: Primitive<Orbit, Colour> = Primitive::new(KEY, Srgb::new(8, 52, 46));
/// Radius of 24 logical pixels.
pub(crate) const RADIUS_24: Primitive<Orbit, Length> = Primitive::new(KEY, Px::new(24));

/// Every colour primitive, for the test that modes use only declared values.
#[cfg(test)]
pub(crate) const COLOURS: [Primitive<Orbit, Colour>; 7] = [
    VOID_950,
    STARLIGHT_50,
    STARLIGHT_100,
    NEBULA_400,
    NEBULA_600,
    COMET_300,
    COMET_900,
];
