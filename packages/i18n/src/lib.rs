//! The interface message catalogue: typed keys, declared locales and native ICU4X formatting.
//!
//! Messages are ICU `MessageFormat` in `messages/<bundle>/<locale>.json`, one bundle per owner. The build parses
//! them with the `FormatJS` Rust parser, refuses a key missing from any declared locale, and generates [`Message`],
//! one variant per key with typed arguments. Rendering walks the generated tree with `ICU4X` plural rules, number
//! and date formatters, held per locale in [`Formatters`].
//!
//! ```
//! use yaai_i18n::{Formatters, Locale, Message};
//!
//! let mut formatters = Formatters::new();
//! let text = Message::SampleTaskCount { count: 2 }.render(Locale::PtBr, &mut formatters);
//! assert_eq!(text.ok().as_deref(), Some("2 tarefas"));
//! ```
//! spec: docs/specs/message-catalogue.spec.md#rules

mod catalogue;
mod formatters;
mod negotiate;
mod node;
mod render;

pub use catalogue::{Bundle, Locale, Message, Owner};
pub use formatters::Formatters;
pub use negotiate::{InvalidLocaleTag, Negotiation, negotiate};
pub use render::RenderError;
