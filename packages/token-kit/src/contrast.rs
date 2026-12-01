//! Contrast validation for resolved colours, following WCAG 2.2.
//! spec: docs/specs/token-machinery.spec.md#contrast
use crate::kind::Srgb;

/// Minimum contrast of body text on its surface.
pub const TEXT: Ratio = Ratio(4.5);
/// Minimum contrast of large text on its surface.
pub const LARGE_TEXT: Ratio = Ratio(3.0);
/// Minimum contrast of control edges, focus rings and state fills against adjacent colours.
pub const NON_TEXT: Ratio = Ratio(3.0);

/// Newton steps for the fifth root; every channel in range settles well before this count.
const ROOT_STEPS: u8 = 40;

/// A contrast ratio between two colours, from 1 to 21.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd)]
pub struct Ratio(f64);

impl Ratio {
    /// Returns the ratio as a number.
    #[must_use]
    pub const fn get(self) -> f64 {
        self.0
    }

    /// Whether this ratio reaches `minimum`.
    #[must_use]
    pub fn meets(self, minimum: Self) -> bool {
        self.0 >= minimum.0
    }
}

/// Returns the contrast between two colours, independent of their order.
#[must_use]
pub fn ratio(first: Srgb, second: Srgb) -> Ratio {
    let (a, b) = (luminance(first), luminance(second));
    let (light, dark) = if a >= b { (a, b) } else { (b, a) };
    Ratio((light + 0.05) / (dark + 0.05))
}

/// Returns the relative luminance of a colour.
fn luminance(colour: Srgb) -> f64 {
    0.2126 * linear(colour.red()) + 0.7152 * linear(colour.green()) + 0.0722 * linear(colour.blue())
}

/// Linearises one 8-bit sRGB channel.
fn linear(channel: u8) -> f64 {
    let value = f64::from(channel) / 255.0;
    if value <= 0.04045 {
        value / 12.92
    } else {
        pow_2_4((value + 0.055) / 1.055)
    }
}

/// Raises `base` in `(0, 1]` to the power 2.4.
fn pow_2_4(base: f64) -> f64 {
    // `core` has no `powf`. As 2.4 = 2 + 2/5, take the fifth root of base² by Newton's method from 1, which
    // decreases monotonically to the root for any square in (0, 1].
    let square = base * base;
    let mut root = 1.0_f64;
    for _ in 0..ROOT_STEPS {
        let fourth = root * root * root * root;
        root = (4.0 * root + square / fourth) / 5.0;
    }
    square * root
}

#[cfg(test)]
mod tests {
    //! Check the hand-rolled power against the standard library and known WCAG values.
    extern crate std;
    use super::{TEXT, linear, ratio};
    use crate::kind::Srgb;

    /// Every channel matches the standard formula.
    #[test]
    fn linear_matches_standard_power() {
        for channel in 0..=u8::MAX {
            let value = f64::from(channel) / 255.0;
            let expected = if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            };
            assert!(
                (linear(channel) - expected).abs() < 1e-12,
                "channel {channel}"
            );
        }
    }

    /// Black on white is 21, a colour on itself is 1, and order does not matter.
    #[test]
    fn known_ratios() {
        let (black, white) = (Srgb::new(0, 0, 0), Srgb::new(255, 255, 255));
        assert!((ratio(black, white).get() - 21.0).abs() < 1e-9);
        assert!((ratio(white, white).get() - 1.0).abs() < 1e-9);
        assert_eq!(ratio(black, white), ratio(white, black));
        assert!(!ratio(Srgb::new(119, 119, 119), white).meets(TEXT));
        assert!(ratio(Srgb::new(118, 118, 118), white).meets(TEXT));
    }
}
