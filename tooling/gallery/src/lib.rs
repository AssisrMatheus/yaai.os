//! Canonical, renderer-independent examples for the component gallery.
//! spec: docs/tooling/gallery.tool.md#commands
use vision_components as vision;
use yaai_i18n::{Formatters, Locale, Message, RenderError};

/// One legal example using the same state axes as the product.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Case {
    /// The same appearance and interaction state as the native viewer.
    pub example: vision::Example,
    /// Locale for both the visible and spoken name.
    pub locale: Locale,
}

impl Case {
    /// Project a standalone, single-option example.
    #[must_use]
    pub fn project(self, name: &str) -> vision::Row<'_> {
        vision::describe(
            self.example.variant,
            vision::OptionPart {
                name,
                position: vision::Position(0),
                count: 1,
                state: self.example.state,
                selection: self.example.selection,
            },
            vision::semantics(self.example.mode),
        )
    }

    /// Component document registered by this rendered example.
    #[must_use]
    pub const fn document(self) -> &'static str {
        "vision-choice.component.md"
    }

    /// Render the long accessible name from the UI catalogue.
    ///
    /// # Errors
    /// Returns the catalogue's formatter error when rendering fails.
    pub fn name(self, formatters: &mut Formatters) -> Result<String, RenderError> {
        Message::SampleGalleryLongName.render(self.locale, formatters)
    }
}

/// Iterates every documented combination without building a collection.
pub fn cases() -> impl Iterator<Item = Case> {
    vision::examples(
        vision::Mode::ALL,
        vision::Variant::ALL,
        vision::State::ALL,
        vision::Selection::ALL,
    )
    .flat_map(|example| {
        Locale::ALL
            .into_iter()
            .map(move |locale| Case { example, locale })
    })
}

#[cfg(test)]
mod tests {
    //! Verify the independent state axes and localisation of every rendered example.
    use super::*;
    use std::collections::HashSet;

    /// spec: docs/tooling/gallery.tool.md#commands
    #[test]
    fn every_case_projects_once_with_a_localised_name() {
        let mut formatters = Formatters::new();
        let mut seen = HashSet::new();
        let mut names = HashSet::new();
        for case in cases() {
            assert!(seen.insert(case), "duplicate gallery case {case:?}");
            let rendered = case.name(&mut formatters);
            assert!(rendered.is_ok(), "{case:?}: {rendered:?}");
            let name = rendered.unwrap_or_default();
            assert_ne!(name, "");
            let row = case.project(&name);
            assert_eq!(row.option.name, name);
            assert_eq!(row.option.state, case.example.state);
            assert_eq!(row.option.selection, case.example.selection);
            assert_eq!(row.variant, case.example.variant);
            assert_eq!(
                row.option.activate().is_none(),
                case.example.state == vision::State::Unavailable
            );
            let set = vision::semantics(case.example.mode);
            let focused = case.example.state == vision::State::Focused;
            let pair = if focused {
                set.colour_focused()
            } else {
                set.colour_content()
            };
            assert_eq!(row.colours.surface().resolve(), pair.surface().resolve());
            assert_eq!(
                row.colours.foreground().resolve(),
                pair.foreground().resolve()
            );
            assert_eq!(
                row.mark.resolve(),
                if focused {
                    pair.foreground().resolve()
                } else {
                    set.colour_accent().resolve()
                }
            );
            let _inserted = names.insert(name);
        }
        assert_eq!(seen.len(), vision::EXAMPLE_COUNT * Locale::ALL.len());
        assert_eq!(seen.len(), 72);
        assert_eq!(names.len(), 3);
    }
}
