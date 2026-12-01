//! Canonical, renderer-independent examples for the component gallery.
//! spec: docs/tooling/gallery.tool.md#commands
use hearth_components as hearth;
use orbit_components as orbit;
use yaai_i18n::{Formatters, Locale, Message, RenderError};

/// One legal example, carrying only the owning theme's types.
///
/// ```
/// use hearth_components as hearth;
/// use orbit_components as orbit;
/// use gallery::Case;
/// use yaai_i18n::Locale;
/// let _ = Case::Hearth { mode: hearth::Mode::ALL[0], variant: hearth::Variant::Standard,
///     state: hearth::State::Focused, selection: hearth::Selection::Selected, locale: Locale::En };
/// ```
///
/// ```compile_fail,E0308
/// use hearth_components as hearth;
/// use orbit_components as orbit;
/// use gallery::Case;
/// use yaai_i18n::Locale;
/// let _ = Case::Hearth { mode: hearth::Mode::ALL[0], variant: orbit::Variant::Station,
///     state: hearth::State::Focused, selection: hearth::Selection::Selected, locale: Locale::En };
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Case {
    /// A choice example.
    Hearth {
        /// Theme-local variant.
        variant: hearth::Variant,
        /// Exclusive interaction state.
        state: hearth::State,
        /// Persistent selection.
        selection: hearth::Selection,
        /// Theme-local semantic mode.
        mode: hearth::Mode,
        /// Locale for both the visible and spoken name.
        locale: Locale,
    },
    /// A station example.
    Orbit {
        /// Theme-local variant.
        variant: orbit::Variant,
        /// Exclusive interaction state.
        state: orbit::State,
        /// Persistent selection.
        selection: orbit::Selection,
        /// Theme-local semantic mode.
        mode: orbit::Mode,
        /// Locale for both the visible and spoken name.
        locale: Locale,
    },
}

/// The same descriptor a theme produces on the sample screen.
#[derive(Debug, Clone, Copy)]
pub enum Example<'a> {
    /// Hearth's vertical choice row.
    Row(hearth::Row<'a>),
    /// Orbit's horizontal rail station.
    Station(orbit::Station<'a>),
}

impl Case {
    /// Projects this standalone, single-option example using its active theme's API.
    ///
    /// ```
    /// use hearth_components as hearth;
    /// use orbit_components as orbit;
    /// let option = hearth::OptionPart {
    ///     name: "A", position: hearth::Position(0), count: 1,
    ///     state: hearth::State::Enabled, selection: hearth::Selection::Selected,
    /// };
    /// let _row = hearth::describe(hearth::Variant::Standard, option, hearth::semantics(hearth::Mode::ALL[0]));
    /// ```
    ///
    /// A row accepts semantic tokens from its own theme.
    ///
    /// ```compile_fail,E0308
    /// use hearth_components as hearth;
    /// use orbit_components as orbit;
    /// let option = hearth::OptionPart {
    ///     name: "A", position: hearth::Position(0), count: 1,
    ///     state: hearth::State::Enabled, selection: hearth::Selection::Selected,
    /// };
    /// let _row = hearth::describe(hearth::Variant::Standard, option, orbit::semantics(orbit::Mode::ALL[0]));
    /// ```
    #[must_use]
    pub fn project(self, name: &str) -> Example<'_> {
        match self {
            Self::Hearth {
                variant,
                state,
                selection,
                mode,
                ..
            } => Example::Row(hearth::describe(
                variant,
                hearth::OptionPart {
                    name,
                    position: hearth::Position(0),
                    count: 1,
                    state,
                    selection,
                },
                hearth::semantics(mode),
            )),
            Self::Orbit {
                variant,
                state,
                selection,
                mode,
                ..
            } => Example::Station(orbit::describe(
                variant,
                orbit::OptionPart {
                    name,
                    position: orbit::Position(0),
                    count: 1,
                    state,
                    selection,
                },
                orbit::semantics(mode),
            )),
        }
    }

    /// Component document registered by this rendered example.
    #[must_use]
    pub const fn document(self) -> &'static str {
        match self {
            Self::Hearth { .. } => "hearth-choice.component.md",
            Self::Orbit { .. } => "orbit-station.component.md",
        }
    }

    /// Renders the example's long accessible name from the UI catalogue.
    ///
    /// # Errors
    /// Returns the catalogue's formatter error when rendering fails.
    pub fn name(self, formatters: &mut Formatters) -> Result<String, RenderError> {
        let (Self::Hearth { locale, .. } | Self::Orbit { locale, .. }) = self;
        Message::SampleGalleryLongName.render(locale, formatters)
    }
}

/// Iterates every documented combination without building a collection.
pub fn cases() -> impl Iterator<Item = Case> {
    let hearth = hearth::Mode::ALL.into_iter().flat_map(|mode| {
        hearth::Variant::ALL.into_iter().flat_map(move |variant| {
            hearth::State::ALL.into_iter().flat_map(move |state| {
                hearth::Selection::ALL
                    .into_iter()
                    .flat_map(move |selection| {
                        Locale::ALL.into_iter().map(move |locale| Case::Hearth {
                            mode,
                            variant,
                            state,
                            selection,
                            locale,
                        })
                    })
            })
        })
    });
    let orbit = orbit::Mode::ALL.into_iter().flat_map(|mode| {
        orbit::Variant::ALL.into_iter().flat_map(move |variant| {
            orbit::State::ALL.into_iter().flat_map(move |state| {
                orbit::Selection::ALL
                    .into_iter()
                    .flat_map(move |selection| {
                        Locale::ALL.into_iter().map(move |locale| Case::Orbit {
                            mode,
                            variant,
                            state,
                            selection,
                            locale,
                        })
                    })
            })
        })
    });
    hearth.chain(orbit)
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
            match case.project(&name) {
                Example::Row(row) => {
                    assert_eq!(row.option.name, name);
                    assert_eq!(
                        row.option.activate().is_none(),
                        row.option.state == hearth::State::Unavailable
                    );
                }
                Example::Station(station) => {
                    assert_eq!(station.option.name, name);
                    assert_eq!(
                        station.option.activate().is_none(),
                        station.option.state == orbit::State::Unavailable
                    );
                }
            }
            let _inserted = names.insert(name);
        }
        assert_eq!(seen.len(), 144);
        assert_eq!(names.len(), 3);
    }
}
