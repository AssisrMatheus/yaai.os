//! Tier machinery that every theme shares: primitive, semantic and component tokens, surface and foreground
//! pairs, and contrast validation. It holds no token names or values; each theme declares its own.
//! spec: docs/specs/token-machinery.spec.md#rules
#![no_std]

pub mod contrast;
pub mod kind;
pub mod pair;
pub mod tier;
