//! Resolve startup options before showing the window.
//! spec: docs/specs/gpui-adapter.spec.md

use std::io::{Error, ErrorKind};

/// Theme requested for the first frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Theme {
    /// Start directly in the library.
    #[default]
    Hearth,
    /// Start at the category rail.
    Orbit,
}

impl Theme {
    /// Select a renderer linked into this build.
    fn named(name: &str) -> Result<Self, Error> {
        match name {
            "hearth" => Ok(Self::Hearth),
            "orbit" => Ok(Self::Orbit),
            _ => Err(Error::new(
                ErrorKind::InvalidInput,
                "expected theme hearth|orbit",
            )),
        }
    }
}

/// Parsed application entry point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Launch {
    /// Initial theme.
    pub(crate) theme: Theme,
    /// The bundled registry has disabled every alternate theme.
    pub(crate) single_theme: bool,
    /// Open the component gallery.
    pub(crate) gallery: bool,
}

impl Launch {
    /// Map the composition root's validated bundle selection to a linked renderer program.
    ///
    /// # Errors
    /// Returns an invalid-input error if the selected bundle has no linked renderer.
    pub fn bundled(selected: &str, gallery: bool, can_switch: bool) -> Result<Self, Error> {
        Ok(Self {
            theme: Theme::named(selected)?,
            gallery,
            single_theme: !can_switch,
        })
    }

    /// Parse the Linux launcher arguments, excluding the executable name.
    ///
    /// # Errors
    ///
    /// Returns an invalid-input error for an unknown flag or theme.
    pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Self, Error> {
        let mut launch = Self::default();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--theme" => {
                    launch.theme = Theme::named(args.next().as_deref().unwrap_or_default())?;
                }
                "--gallery" => launch.gallery = true,
                _ => {
                    return Err(Error::new(
                        ErrorKind::InvalidInput,
                        format!("unknown argument {arg}"),
                    ));
                }
            }
        }
        Ok(launch)
    }
}
