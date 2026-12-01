//! Value kinds. A token aliases only a token of its own kind.
//! spec: docs/specs/token-machinery.spec.md#kinds
use core::fmt::Debug;

/// A kind of appearance value. Every tier keeps the kind of the token it aliases.
pub trait Kind: Copy + Debug + 'static {
    /// The raw value that only a primitive token stores.
    type Raw: Copy + Debug + PartialEq;
}

/// Colour values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Colour {}

impl Kind for Colour {
    type Raw = Srgb;
}

/// Lengths in logical pixels, such as the radius of a surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Length {}

impl Kind for Length {
    type Raw = Px;
}

/// An opaque colour with 8-bit sRGB channels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Srgb {
    /// Red channel.
    red: u8,
    /// Green channel.
    green: u8,
    /// Blue channel.
    blue: u8,
}

impl Srgb {
    /// Creates a colour from its red, green and blue channels.
    #[must_use]
    pub const fn new(red: u8, green: u8, blue: u8) -> Self {
        Self { red, green, blue }
    }

    /// Returns the red channel.
    #[must_use]
    pub const fn red(self) -> u8 {
        self.red
    }

    /// Returns the green channel.
    #[must_use]
    pub const fn green(self) -> u8 {
        self.green
    }

    /// Returns the blue channel.
    #[must_use]
    pub const fn blue(self) -> u8 {
        self.blue
    }
}

/// A length in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Px(u16);

impl Px {
    /// Creates a length of `value` logical pixels.
    #[must_use]
    pub const fn new(value: u16) -> Self {
        Self(value)
    }

    /// Returns the length in logical pixels.
    #[must_use]
    pub const fn get(self) -> u16 {
        self.0
    }
}
