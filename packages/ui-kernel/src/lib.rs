//! Plain model values and change proposals for renderer-free controls.
//! spec: docs/specs/ui-kernel.spec.md#rules
#![no_std]

/// Position in the logical item order, including items outside the viewport.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Position(pub usize);

/// A request to change one model field, carrying its cause.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Change<T, R> {
    /// Proposed value. The host decides whether to accept it.
    pub value: T,
    /// Cause of the proposal.
    pub reason: R,
}

/// The owner supplies a value, or supplies the default used at initialization.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Controlled<T> {
    /// Value from the owning model.
    Value(T),
    /// Initial value for a model that owns its own updates.
    Default(T),
}

impl<T> Controlled<T> {
    /// Takes the value with which the owner initializes its model.
    pub fn initial(self) -> T {
        match self {
            Self::Value(value) | Self::Default(value) => value,
        }
    }
}

/// Pairs a control's model with its interaction API.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Primitive<S, A> {
    /// State owned by the hosting model.
    pub state: S,
    /// Pure operations on the model.
    pub api: A,
}

/// Defines a primitive from state and its interaction API.
#[must_use]
pub const fn define_primitive<S, A>(state: S, api: A) -> Primitive<S, A> {
    Primitive { state, api }
}
