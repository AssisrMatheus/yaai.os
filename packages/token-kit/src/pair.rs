//! A surface and the foreground drawn on it, which a mode overrides together.
//! spec: docs/specs/token-machinery.spec.md#pairs-and-modes
use crate::{
    contrast::{self, Ratio},
    kind::Colour,
    tier::{Semantic, Theme},
};

/// A surface and its foreground. Neither half can be set alone.
///
/// ```
/// # use token_kit::{contrast::TEXT, kind::{Colour, Srgb}, pair::Pair, tier::{Primitive, Semantic, Theme}};
/// # #[derive(Debug, Clone, Copy)]
/// # struct Dusk;
/// # impl Theme for Dusk { type Key = (); }
/// struct Set { content: Pair<Dusk>, raised: Pair<Dusk> }
/// let surface = Semantic::<Dusk, Colour>::alias(Primitive::new((), Srgb::new(24, 22, 20)));
/// let text = Semantic::<Dusk, Colour>::alias(Primitive::new((), Srgb::new(240, 234, 224)));
/// let base = Set { content: Pair::new(surface, text), raised: Pair::new(surface, text) };
/// let evening = Set { content: Pair::new(text, surface), ..base };
/// assert!(evening.content.contrast().meets(TEXT));
/// ```
///
/// A mode that replaces a surface without its foreground fails to compile:
///
/// ```compile_fail,E0308
/// # use token_kit::{contrast::TEXT, kind::{Colour, Srgb}, pair::Pair, tier::{Primitive, Semantic, Theme}};
/// # #[derive(Debug, Clone, Copy)]
/// # struct Dusk;
/// # impl Theme for Dusk { type Key = (); }
/// struct Set { content: Pair<Dusk>, raised: Pair<Dusk> }
/// let surface = Semantic::<Dusk, Colour>::alias(Primitive::new((), Srgb::new(24, 22, 20)));
/// let text = Semantic::<Dusk, Colour>::alias(Primitive::new((), Srgb::new(240, 234, 224)));
/// let base = Set { content: Pair::new(surface, text), raised: Pair::new(surface, text) };
/// let evening = Set { content: text, ..base };
/// ```
///
/// A pair needs both halves:
///
/// ```compile_fail,E0061
/// # use token_kit::{kind::{Colour, Srgb}, pair::Pair, tier::{Primitive, Semantic, Theme}};
/// # #[derive(Debug, Clone, Copy)]
/// # struct Dusk;
/// # impl Theme for Dusk { type Key = (); }
/// let surface = Semantic::<Dusk, Colour>::alias(Primitive::new((), Srgb::new(24, 22, 20)));
/// let content: Pair<Dusk> = Pair::new(surface);
/// ```
///
/// Both halves belong to one theme:
///
/// ```compile_fail,E0308
/// # use token_kit::{kind::{Colour, Srgb}, pair::Pair, tier::{Primitive, Semantic, Theme}};
/// # #[derive(Debug, Clone, Copy)]
/// # struct Dusk;
/// # impl Theme for Dusk { type Key = (); }
/// # #[derive(Debug, Clone, Copy)]
/// # struct Dawn;
/// # impl Theme for Dawn { type Key = (); }
/// let surface = Semantic::<Dusk, Colour>::alias(Primitive::new((), Srgb::new(24, 22, 20)));
/// let text = Semantic::<Dawn, Colour>::alias(Primitive::new((), Srgb::new(240, 234, 224)));
/// let content: Pair<Dusk> = Pair::new(surface, text);
/// ```
#[derive(Debug, Clone, Copy)]
pub struct Pair<T: Theme> {
    /// The surface.
    surface: Semantic<T, Colour>,
    /// The foreground drawn on the surface.
    foreground: Semantic<T, Colour>,
}

impl<T: Theme> Pair<T> {
    /// Pairs a surface with the foreground drawn on it.
    #[must_use]
    pub const fn new(surface: Semantic<T, Colour>, foreground: Semantic<T, Colour>) -> Self {
        Self {
            surface,
            foreground,
        }
    }

    /// Returns the surface.
    #[must_use]
    pub const fn surface(self) -> Semantic<T, Colour> {
        self.surface
    }

    /// Returns the foreground drawn on the surface.
    #[must_use]
    pub const fn foreground(self) -> Semantic<T, Colour> {
        self.foreground
    }

    /// Returns the contrast of the foreground on its surface.
    #[must_use]
    pub fn contrast(self) -> Ratio {
        contrast::ratio(self.foreground.resolve(), self.surface.resolve())
    }
}
