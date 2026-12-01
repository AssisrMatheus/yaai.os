//! The three token tiers, and the theme and component identities that keep token sets apart.
//! spec: docs/specs/token-machinery.spec.md#tiers
use crate::kind::Kind;
use core::{fmt::Debug, marker::PhantomData};

/// Names one theme. Tokens of two themes never alias each other.
///
/// A theme crate makes its key unconstructible elsewhere, so only that crate declares its primitives:
///
/// ```
/// mod theme {
///     use token_kit::{kind::{Colour, Srgb}, tier::{Primitive, Theme}};
///     #[derive(Debug, Clone, Copy)]
///     pub struct Dusk;
///     #[derive(Debug, Clone, Copy)]
///     pub struct Key(());
///     impl Theme for Dusk {
///         type Key = Key;
///     }
///     pub const INK: Primitive<Dusk, Colour> = Primitive::new(Key(()), Srgb::new(20, 20, 20));
/// }
/// let _declared_by_the_theme = theme::INK;
/// ```
///
/// Code outside the theme cannot forge the key, so it cannot declare a primitive:
///
/// ```compile_fail,E0603
/// mod theme {
///     use token_kit::{kind::{Colour, Srgb}, tier::{Primitive, Theme}};
///     #[derive(Debug, Clone, Copy)]
///     pub struct Dusk;
///     #[derive(Debug, Clone, Copy)]
///     pub struct Key(());
///     impl Theme for Dusk {
///         type Key = Key;
///     }
///     pub const INK: Primitive<Dusk, Colour> = Primitive::new(Key(()), Srgb::new(20, 20, 20));
/// }
/// use token_kit::{kind::{Colour, Srgb}, tier::Primitive};
/// let _forged = Primitive::<theme::Dusk, Colour>::new(theme::Key(()), Srgb::new(255, 0, 0));
/// ```
pub trait Theme: Copy + Debug + 'static {
    /// Proof of ownership that only the theme's own crate can construct.
    type Key: Copy;
}

/// Names the one component that consumes a knob.
pub trait ComponentId: Copy + Debug + 'static {}

/// A raw value declared by its theme. Only this tier stores a raw value.
#[derive(Debug, Clone, Copy)]
pub struct Primitive<T: Theme, K: Kind> {
    /// The value itself.
    raw: K::Raw,
    /// The owning theme and the value's kind.
    owner: PhantomData<(T, K)>,
}

impl<T: Theme, K: Kind> Primitive<T, K> {
    /// Declares a raw value for theme `T`. The key proves that the caller is the theme's own crate.
    #[must_use]
    pub const fn new(_key: T::Key, raw: K::Raw) -> Self {
        Self {
            raw,
            owner: PhantomData,
        }
    }
}

/// A purpose bound to a primitive of the same theme and kind. Components read this tier.
#[derive(Debug, Clone, Copy)]
pub struct Semantic<T: Theme, K: Kind> {
    /// The bound primitive. Never exposed, so a caller cannot depend on the palette.
    primitive: Primitive<T, K>,
}

impl<T: Theme, K: Kind> Semantic<T, K> {
    /// Binds a purpose to a primitive of the same theme and kind.
    ///
    /// ```
    /// # use token_kit::{kind::{Colour, Length, Px, Srgb}, tier::{Primitive, Semantic, Theme}};
    /// # #[derive(Debug, Clone, Copy)]
    /// # struct Dusk;
    /// # impl Theme for Dusk { type Key = (); }
    /// let ink: Primitive<Dusk, Colour> = Primitive::new((), Srgb::new(20, 20, 20));
    /// let text: Semantic<Dusk, Colour> = Semantic::alias(ink);
    /// assert_eq!(text.resolve(), Srgb::new(20, 20, 20));
    /// ```
    ///
    /// A semantic token never aliases another semantic token (wrong tier):
    ///
    /// ```compile_fail,E0308
    /// # use token_kit::{kind::{Colour, Length, Px, Srgb}, tier::{Primitive, Semantic, Theme}};
    /// # #[derive(Debug, Clone, Copy)]
    /// # struct Dusk;
    /// # impl Theme for Dusk { type Key = (); }
    /// let ink: Primitive<Dusk, Colour> = Primitive::new((), Srgb::new(20, 20, 20));
    /// let text: Semantic<Dusk, Colour> = Semantic::alias(ink);
    /// let alias_of_alias: Semantic<Dusk, Colour> = Semantic::alias(text);
    /// ```
    ///
    /// A semantic token never aliases a primitive of another kind:
    ///
    /// ```compile_fail,E0308
    /// # use token_kit::{kind::{Colour, Length, Px, Srgb}, tier::{Primitive, Semantic, Theme}};
    /// # #[derive(Debug, Clone, Copy)]
    /// # struct Dusk;
    /// # impl Theme for Dusk { type Key = (); }
    /// let corner: Primitive<Dusk, Length> = Primitive::new((), Px::new(8));
    /// let text: Semantic<Dusk, Colour> = Semantic::alias(corner);
    /// ```
    ///
    /// A semantic token never aliases another theme's primitive:
    ///
    /// ```compile_fail,E0308
    /// # use token_kit::{kind::{Colour, Length, Px, Srgb}, tier::{Primitive, Semantic, Theme}};
    /// # #[derive(Debug, Clone, Copy)]
    /// # struct Dusk;
    /// # impl Theme for Dusk { type Key = (); }
    /// # #[derive(Debug, Clone, Copy)]
    /// # struct Dawn;
    /// # impl Theme for Dawn { type Key = (); }
    /// let ink: Primitive<Dawn, Colour> = Primitive::new((), Srgb::new(20, 20, 20));
    /// let text: Semantic<Dusk, Colour> = Semantic::alias(ink);
    /// ```
    #[must_use]
    pub const fn alias(primitive: Primitive<T, K>) -> Self {
        Self { primitive }
    }

    /// Returns the bound raw value, for the renderer adapter that builds styles from resolved roles.
    #[must_use]
    pub const fn resolve(self) -> K::Raw {
        self.primitive.raw
    }
}

/// A component token: one component's retunable part, backed by a semantic token.
#[derive(Debug, Clone, Copy)]
pub struct Knob<T: Theme, K: Kind, C: ComponentId> {
    /// The purpose the knob resolves to.
    semantic: Semantic<T, K>,
    /// The one component that consumes the knob.
    component: PhantomData<C>,
}

impl<T: Theme, K: Kind, C: ComponentId> Knob<T, K, C> {
    /// Creates the knob with its default purpose.
    ///
    /// ```
    /// # use token_kit::{kind::{Colour, Length, Px, Srgb}, tier::{ComponentId, Knob, Primitive, Semantic, Theme}};
    /// # #[derive(Debug, Clone, Copy)]
    /// # struct Dusk;
    /// # impl Theme for Dusk { type Key = (); }
    /// # #[derive(Debug, Clone, Copy)]
    /// # struct Choice;
    /// # impl ComponentId for Choice {}
    /// let rest = Semantic::<Dusk, Colour>::alias(Primitive::new((), Srgb::new(90, 90, 90)));
    /// let edge: Knob<Dusk, Colour, Choice> = Knob::new(rest);
    /// assert_eq!(edge.resolve(), Srgb::new(90, 90, 90));
    /// ```
    ///
    /// A knob is backed by a semantic token, never a primitive (wrong tier):
    ///
    /// ```compile_fail,E0308
    /// # use token_kit::{kind::{Colour, Length, Px, Srgb}, tier::{ComponentId, Knob, Primitive, Semantic, Theme}};
    /// # #[derive(Debug, Clone, Copy)]
    /// # struct Dusk;
    /// # impl Theme for Dusk { type Key = (); }
    /// # #[derive(Debug, Clone, Copy)]
    /// # struct Choice;
    /// # impl ComponentId for Choice {}
    /// let rest: Primitive<Dusk, Colour> = Primitive::new((), Srgb::new(90, 90, 90));
    /// let edge: Knob<Dusk, Colour, Choice> = Knob::new(rest);
    /// ```
    ///
    /// One component's knob is not another component's knob:
    ///
    /// ```compile_fail,E0308
    /// # use token_kit::{kind::{Colour, Length, Px, Srgb}, tier::{ComponentId, Knob, Primitive, Semantic, Theme}};
    /// # #[derive(Debug, Clone, Copy)]
    /// # struct Dusk;
    /// # impl Theme for Dusk { type Key = (); }
    /// # #[derive(Debug, Clone, Copy)]
    /// # struct Choice;
    /// # impl ComponentId for Choice {}
    /// # #[derive(Debug, Clone, Copy)]
    /// # struct Station;
    /// # impl ComponentId for Station {}
    /// let rest = Semantic::<Dusk, Colour>::alias(Primitive::new((), Srgb::new(90, 90, 90)));
    /// let edge: Knob<Dusk, Colour, Choice> = Knob::new(rest);
    /// let halo: Knob<Dusk, Colour, Station> = edge;
    /// ```
    #[must_use]
    pub const fn new(default: Semantic<T, K>) -> Self {
        Self {
            semantic: default,
            component: PhantomData,
        }
    }

    /// Points the knob at another purpose of the same theme and kind.
    ///
    /// ```
    /// # use token_kit::{kind::{Colour, Length, Px, Srgb}, tier::{ComponentId, Knob, Primitive, Semantic, Theme}};
    /// # #[derive(Debug, Clone, Copy)]
    /// # struct Dusk;
    /// # impl Theme for Dusk { type Key = (); }
    /// # #[derive(Debug, Clone, Copy)]
    /// # struct Choice;
    /// # impl ComponentId for Choice {}
    /// let rest = Semantic::<Dusk, Colour>::alias(Primitive::new((), Srgb::new(90, 90, 90)));
    /// let focused = Semantic::<Dusk, Colour>::alias(Primitive::new((), Srgb::new(240, 240, 240)));
    /// let edge: Knob<Dusk, Colour, Choice> = Knob::new(rest);
    /// assert_eq!(edge.retune(focused).resolve(), Srgb::new(240, 240, 240));
    /// ```
    ///
    /// A knob cannot be retuned to a purpose of another kind:
    ///
    /// ```compile_fail,E0308
    /// # use token_kit::{kind::{Colour, Length, Px, Srgb}, tier::{ComponentId, Knob, Primitive, Semantic, Theme}};
    /// # #[derive(Debug, Clone, Copy)]
    /// # struct Dusk;
    /// # impl Theme for Dusk { type Key = (); }
    /// # #[derive(Debug, Clone, Copy)]
    /// # struct Choice;
    /// # impl ComponentId for Choice {}
    /// let rest = Semantic::<Dusk, Colour>::alias(Primitive::new((), Srgb::new(90, 90, 90)));
    /// let corner = Semantic::<Dusk, Length>::alias(Primitive::new((), Px::new(8)));
    /// let edge: Knob<Dusk, Colour, Choice> = Knob::new(rest);
    /// let _retuned = edge.retune(corner);
    /// ```
    ///
    /// A knob cannot be retuned to another theme's purpose (wrong theme):
    ///
    /// ```compile_fail,E0308
    /// # use token_kit::{kind::{Colour, Length, Px, Srgb}, tier::{ComponentId, Knob, Primitive, Semantic, Theme}};
    /// # #[derive(Debug, Clone, Copy)]
    /// # struct Dusk;
    /// # impl Theme for Dusk { type Key = (); }
    /// # #[derive(Debug, Clone, Copy)]
    /// # struct Dawn;
    /// # impl Theme for Dawn { type Key = (); }
    /// # #[derive(Debug, Clone, Copy)]
    /// # struct Choice;
    /// # impl ComponentId for Choice {}
    /// let rest = Semantic::<Dusk, Colour>::alias(Primitive::new((), Srgb::new(90, 90, 90)));
    /// let foreign = Semantic::<Dawn, Colour>::alias(Primitive::new((), Srgb::new(240, 240, 240)));
    /// let edge: Knob<Dusk, Colour, Choice> = Knob::new(rest);
    /// let _retuned = edge.retune(foreign);
    /// ```
    #[must_use]
    pub const fn retune(self, semantic: Semantic<T, K>) -> Self {
        Self {
            semantic,
            component: self.component,
        }
    }

    /// Returns the raw value of the purpose the knob currently resolves to.
    #[must_use]
    pub const fn resolve(self) -> K::Raw {
        self.semantic.resolve()
    }
}
