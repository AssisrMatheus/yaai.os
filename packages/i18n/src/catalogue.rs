//! The generated catalogue: the `Locale` list, the `Bundle`s and their owners, the typed `Message` keys and each
//! message's checked nodes.
//! spec: docs/specs/message-catalogue.spec.md#generation

use icu_datetime::fieldsets::YMD;
use icu_plurals::PluralCategory;

use crate::formatters::Formatters;
use crate::node::{Node, PluralKind};
use crate::render::{RenderError, Value, render};

/// Who contributes a bundle's keys; each bundle has exactly one owner.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Owner {
    /// The host application: strings every theme and plugin shares.
    Host,
    /// One theme: its name, modes and chrome.
    Theme,
    /// One plugin, whose bundle is named by its plugin id.
    Plugin,
}

include!(concat!(env!("OUT_DIR"), "/catalogue.rs"));

impl Locale {
    /// This locale's own name (`Français (Canada)`) as a message, the value a language setting shows.
    #[must_use]
    pub const fn name_message(self) -> Message<'static> {
        Message::CoreLanguageName {
            locale: self.selector(),
        }
    }
}
