//! Resolve the installed programs and apply the household's enablement choices before opening GPUI.
//! spec: docs/specs/plugin-registry.spec.md#rules

use std::{error::Error, io};
use yaai_core::Registry;
use yaai_ui_gpui::Launch;

/// Validate the bundled releases as one batch and select an enabled renderer program.
pub(super) fn configure(
    mut args: impl Iterator<Item = String>,
) -> Result<(Registry, Launch), Box<dyn Error>> {
    let mut registry = Registry::default();
    let vision = theme_vision::manifest()?;
    let mut preferred = vision.id.clone();
    registry.register([plugin_sample::manifest()?, vision])?;
    let mut gallery = false;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--gallery" => gallery = true,
            "--theme" | "--enable" | "--disable" => {
                let id = args
                    .next()
                    .ok_or_else(|| {
                        io::Error::new(
                            io::ErrorKind::InvalidInput,
                            format!("expected bundle ID after {arg}"),
                        )
                    })?
                    .parse()?;
                if arg == "--theme" {
                    preferred = id;
                } else {
                    registry.set_enabled(&id, arg == "--enable")?;
                }
            }
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    format!("unknown argument {arg}"),
                )
                .into());
            }
        }
    }
    let selected = registry.select_theme(&preferred)?;
    let launch = Launch::bundled(&selected.id.to_string(), gallery)?;
    Ok((registry, launch))
}

#[cfg(test)]
mod tests {
    use super::{Launch, configure};

    /// Only an enabled Vision can launch and the last enablement operation wins.
    #[test]
    fn launch_requires_the_bundled_theme() {
        for args in [
            ["--theme", "missing"],
            ["--disable", "vision"],
            ["--theme", "sample"],
        ] {
            assert!(configure(args.into_iter().map(str::to_owned)).is_err());
        }
        let args = ["--disable", "vision", "--enable", "vision", "--gallery"];
        let (registry, launch) = configure(args.into_iter().map(str::to_owned)).unwrap();
        assert_eq!(registry.active().count(), 2);
        assert_eq!(launch, Launch::bundled("vision", true).unwrap());
    }
}
