//! Resolve startup options before showing the window.
//! spec: docs/specs/gpui-adapter.spec.md

use std::io::{Error, ErrorKind};

/// Parsed application entry point.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Launch {
    /// Open the component gallery.
    pub(crate) gallery: bool,
}

impl Launch {
    /// Map the composition root's validated bundle selection to a linked renderer program.
    ///
    /// # Errors
    /// Returns an invalid-input error if the selected bundle has no linked renderer.
    pub fn bundled(selected: &str, gallery: bool) -> Result<Self, Error> {
        if selected != "vision" {
            return Err(Error::new(ErrorKind::InvalidInput, "expected theme vision"));
        }
        Ok(Self { gallery })
    }

    /// Parse the native app arguments, excluding the executable name.
    ///
    /// # Errors
    ///
    /// Returns an invalid-input error for an unknown flag or theme.
    pub fn parse(mut args: impl Iterator<Item = String>) -> Result<Self, Error> {
        let mut launch = Self::default();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--theme" => {
                    launch =
                        Self::bundled(args.next().as_deref().unwrap_or_default(), launch.gallery)?;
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
