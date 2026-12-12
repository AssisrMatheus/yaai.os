//! Vision's raw values. Only semantic declarations in this crate reference them.
//! spec: docs/specs/token-machinery.spec.md#tiers
use crate::{Key, Vision};
use token_kit::{
    kind::{Colour, Length, Opacity, Px, RelativeLength, Srgb, Typography},
    tier::Primitive,
};

/// The key every Vision primitive is declared with.
const KEY: Key = Key(());

/// Deepest blue.
pub(crate) const SLATE_950: Primitive<Vision, Colour> = Primitive::new(KEY, Srgb::new(9, 13, 20));
/// Dark blue.
pub(crate) const SLATE_900: Primitive<Vision, Colour> = Primitive::new(KEY, Srgb::new(25, 35, 46));
/// Raised blue.
pub(crate) const SLATE_800: Primitive<Vision, Colour> = Primitive::new(KEY, Srgb::new(37, 52, 65));
/// Middle blue.
pub(crate) const SLATE_500: Primitive<Vision, Colour> =
    Primitive::new(KEY, Srgb::new(108, 128, 145));
/// Light blue.
pub(crate) const SLATE_200: Primitive<Vision, Colour> =
    Primitive::new(KEY, Srgb::new(194, 206, 215));
/// Warm white.
pub(crate) const IVORY_50: Primitive<Vision, Colour> =
    Primitive::new(KEY, Srgb::new(250, 248, 242));
/// Pale green.
pub(crate) const MINT_200: Primitive<Vision, Colour> =
    Primitive::new(KEY, Srgb::new(139, 228, 207));
/// Radius of eight logical pixels.
pub(crate) const RADIUS_8: Primitive<Vision, Length> = Primitive::new(KEY, Px::new(8));
/// Radius of 24 logical pixels.
pub(crate) const RADIUS_24: Primitive<Vision, Length> = Primitive::new(KEY, Px::new(24));
/// Radius of 12 logical pixels.
pub(crate) const RADIUS_12: Primitive<Vision, Length> = Primitive::new(KEY, Px::new(12));

/// Raw type 20 regular.
pub(crate) const TYPE_20_REGULAR: Primitive<Vision, Typography> = Primitive::new(
    KEY,
    Typography {
        rems: 1.25,
        weight: 400,
    },
);
/// Raw type 30 bold.
pub(crate) const TYPE_30_BOLD: Primitive<Vision, Typography> = Primitive::new(
    KEY,
    Typography {
        rems: 1.875,
        weight: 700,
    },
);
/// Raw line 1.
pub(crate) const LINE_1: Primitive<Vision, Length> = Primitive::new(KEY, Px::new(1));
/// Raw line 2.
pub(crate) const LINE_2: Primitive<Vision, Length> = Primitive::new(KEY, Px::new(2));
/// Raw mark half rem.
pub(crate) const MARK_HALF_REM: Primitive<Vision, RelativeLength> = Primitive::new(KEY, 0.5);
/// Raw radius full.
pub(crate) const RADIUS_FULL: Primitive<Vision, Length> = Primitive::new(KEY, Px::new(9999));
/// Raw alpha 60.
pub(crate) const ALPHA_60: Primitive<Vision, Opacity> = Primitive::new(KEY, 0.6);

/// Translucent backing.
pub(crate) const ALPHA_86: Primitive<Vision, Opacity> = Primitive::new(KEY, 0.86);
/// Solid backing.
pub(crate) const ALPHA_100: Primitive<Vision, Opacity> = Primitive::new(KEY, 1.0);

/// Every colour primitive, for the test that modes use only declared values.
#[cfg(test)]
pub(crate) const COLOURS: [Primitive<Vision, Colour>; 7] = [
    SLATE_950, SLATE_900, SLATE_800, SLATE_500, SLATE_200, IVORY_50, MINT_200,
];
