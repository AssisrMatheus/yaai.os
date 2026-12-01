//! Hearth's raw values. Only semantic declarations in this crate reference them.
//! spec: docs/specs/token-machinery.spec.md#tiers
use crate::{Hearth, Key};
use token_kit::{
    kind::{Colour, Length, Px, Srgb},
    tier::Primitive,
};

/// The key every Hearth primitive is declared with.
const KEY: Key = Key(());

/// Darkest umber.
pub(crate) const UMBER_900: Primitive<Hearth, Colour> = Primitive::new(KEY, Srgb::new(31, 26, 22));
/// Mid umber.
pub(crate) const UMBER_500: Primitive<Hearth, Colour> =
    Primitive::new(KEY, Srgb::new(124, 109, 95));
/// Light mid umber.
pub(crate) const UMBER_400: Primitive<Hearth, Colour> =
    Primitive::new(KEY, Srgb::new(140, 123, 107));
/// Lightest linen.
pub(crate) const LINEN_50: Primitive<Hearth, Colour> =
    Primitive::new(KEY, Srgb::new(251, 246, 239));
/// Light linen.
pub(crate) const LINEN_100: Primitive<Hearth, Colour> =
    Primitive::new(KEY, Srgb::new(242, 233, 222));
/// Soft ember.
pub(crate) const EMBER_400: Primitive<Hearth, Colour> =
    Primitive::new(KEY, Srgb::new(195, 117, 62));
/// Deep ember.
pub(crate) const EMBER_500: Primitive<Hearth, Colour> =
    Primitive::new(KEY, Srgb::new(210, 101, 34));
/// Radius of 12 logical pixels.
pub(crate) const RADIUS_12: Primitive<Hearth, Length> = Primitive::new(KEY, Px::new(12));

/// Every colour primitive, for the test that modes use only declared values.
#[cfg(test)]
pub(crate) const COLOURS: [Primitive<Hearth, Colour>; 7] = [
    UMBER_900, UMBER_500, UMBER_400, LINEN_50, LINEN_100, EMBER_400, EMBER_500,
];
