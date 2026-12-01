//! Headless message-loop runtime in the shape of The Elm Architecture (TEA).
//!
//! A [`Loop`] owns a model and folds [`Logic::Msg`] values into it with a pure
//! [`Logic::update`]. `update` never performs I/O; instead it returns a list of
//! [`Logic::Effect`] values that the caller's runtime fulfils, delivering each
//! outcome back as another message. This keeps the whole decision layer
//! deterministic and testable through one seam (BP-MOD-011, BP-DATA-008).
//!
//! Optimistic work is marked with a [`Token`]. [`Token::first`] starts a run
//! and [`Token::following`] advances it; a later token compares greater than
//! every earlier one, so a model can discard the result of a superseded request
//! instead of letting an out-of-order completion overwrite newer state
//! (BP-RUST-092).
//!
//! The runtime is synchronous and dependency-free on purpose: the caller
//! decides when and in what order effect outcomes are delivered, which lets a
//! headless test reproduce any race without a scheduler.
//!
//! spec: docs/specs/tea-runtime.spec.md

#![no_std]

extern crate alloc;

use alloc::vec::Vec;
use core::fmt;

/// Pure application logic a [`Loop`] drives.
///
/// Implementors fold one message into the model and return the effects to run.
/// `update` must be a pure function of `(model, msg)`: no I/O, clock or
/// randomness, so that the same input always yields the same model and effect
/// list (BP-MOD-011).
pub trait Logic {
    /// State the loop owns and mutates only through [`Logic::update`].
    type Model;
    /// Input event that advances the model.
    type Msg;
    /// Side-effect request the caller's runtime fulfils, reported back as a
    /// follow-up [`Logic::Msg`].
    type Effect;

    /// Fold `msg` into `model` and return the effects its handling requested.
    ///
    /// Returning an empty vector means the message changed state only. The
    /// order of the returned effects is the order the caller should start them.
    fn update(&self, model: &mut Self::Model, msg: Self::Msg) -> Vec<Self::Effect>;
}

/// Owns a model and advances it by dispatching messages through [`Logic`].
///
/// A `Loop` holds no effect runtime of its own: [`Loop::dispatch`] returns the
/// effects a message produced and the caller is responsible for running them
/// and feeding their outcomes back in as further messages.
pub struct Loop<L: Logic> {
    /// The pure logic that folds messages into the model.
    logic: L,
    /// The current application state.
    model: L::Model,
}

impl<L: Logic> Loop<L> {
    /// Create a loop over `logic` starting from `model`.
    pub fn new(logic: L, model: L::Model) -> Self {
        Self { logic, model }
    }

    /// Borrow the current model.
    pub fn model(&self) -> &L::Model {
        &self.model
    }

    /// Fold one message into the model and return the effects to run.
    ///
    /// The returned effects are in start order; running them is the caller's
    /// responsibility, as is delivering each outcome back as a later message.
    #[must_use = "an effect that is never run leaves optimistic state unconfirmed"]
    pub fn dispatch(&mut self, msg: L::Msg) -> Vec<L::Effect> {
        self.logic.update(&mut self.model, msg)
    }
}

impl<L: Logic> fmt::Debug for Loop<L> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Loop").finish_non_exhaustive()
    }
}

/// An opaque, ordered marker identifying one optimistic request.
///
/// A run starts at [`Token::first`]; each [`Token::following`] value compares
/// greater than the one it came from. A model keeps only the newest, so a
/// result tagged with a token other than the model's current one is stale and
/// discarded (BP-RUST-092).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Token(u64);

impl Token {
    /// The first token of a run; every later token comes from
    /// [`Token::following`].
    #[must_use]
    pub const fn first() -> Self {
        Self(1)
    }

    /// The next token after this one, which compares greater.
    ///
    /// The counter wraps after `u64::MAX` tokens; a media session never issues
    /// that many optimistic requests, so wrap-around is treated as unreachable
    /// rather than guarded.
    #[must_use]
    pub fn following(self) -> Self {
        Self(self.0.wrapping_add(1))
    }
}

#[cfg(test)]
mod tests {
    use super::{Logic, Loop, Token};
    use alloc::{vec, vec::Vec};

    /// A counter model: messages add to it and request a "persist" effect.
    struct Counter;

    /// The effect this test logic can request.
    #[derive(Debug, PartialEq, Eq)]
    enum Effect {
        /// Persist the current total.
        Persist(i64),
    }

    impl Logic for Counter {
        type Model = i64;
        type Msg = i64;
        type Effect = Effect;

        fn update(&self, model: &mut i64, msg: i64) -> Vec<Effect> {
            *model = model.saturating_add(msg);
            vec![Effect::Persist(*model)]
        }
    }

    #[test]
    fn dispatch_folds_and_returns_effects() {
        let mut program = Loop::new(Counter, 0);
        let effects = program.dispatch(3);
        assert_eq!(program.model(), &3);
        assert_eq!(effects, vec![Effect::Persist(3)]);
    }

    #[test]
    fn tokens_increase_and_discriminate_stale() {
        let first = Token::first();
        let second = first.following();
        assert!(second > first);
        assert_ne!(first, second);
    }
}
