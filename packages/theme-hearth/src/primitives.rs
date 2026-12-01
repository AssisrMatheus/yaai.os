//! Hearth's raw values. Only semantic declarations in this crate reference them.
//! spec: docs/specs/token-machinery.spec.md#tiers
use crate::{Hearth, Key};
use token_kit::{
    kind::{Colour, Length, Opacity, Px, RelativeLength, Srgb, Typography},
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

/// Raw type 20 regular.
pub(crate) const TYPE_20_REGULAR: Primitive<Hearth, Typography> = Primitive::new(
    KEY,
    Typography {
        rems: 1.25,
        weight: 400,
    },
);
/// Raw type 30 bold.
pub(crate) const TYPE_30_BOLD: Primitive<Hearth, Typography> = Primitive::new(
    KEY,
    Typography {
        rems: 1.875,
        weight: 700,
    },
);
/// Raw line 1.
pub(crate) const LINE_1: Primitive<Hearth, Length> = Primitive::new(KEY, Px::new(1));
/// Raw line 2.
pub(crate) const LINE_2: Primitive<Hearth, Length> = Primitive::new(KEY, Px::new(2));
/// Raw mark half rem.
pub(crate) const MARK_HALF_REM: Primitive<Hearth, RelativeLength> = Primitive::new(KEY, 0.5);
/// Raw radius full.
pub(crate) const RADIUS_FULL: Primitive<Hearth, Length> = Primitive::new(KEY, Px::new(9999));
/// Raw alpha 60.
pub(crate) const ALPHA_60: Primitive<Hearth, Opacity> = Primitive::new(KEY, 0.6);

/// Every colour primitive, for the test that modes use only declared values.
#[cfg(test)]
pub(crate) const COLOURS: [Primitive<Hearth, Colour>; 7] = [
    UMBER_900, UMBER_500, UMBER_400, LINEN_50, LINEN_100, EMBER_400, EMBER_500,
];
