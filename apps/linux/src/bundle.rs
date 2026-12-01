//! Resolve the installed programs and apply the household's enablement choices before opening GPUI.
//! spec: docs/specs/plugin-registry.spec.md#rules

use std::{error::Error, io};
use yaai_core::{BundleKind, Registry};
use yaai_ui_gpui::Launch;

/// Validate the bundled releases as one batch and select an enabled renderer program.
pub(super) fn configure(
    mut args: impl Iterator<Item = String>,
) -> Result<(Registry, Launch), Box<dyn Error>> {
    let mut registry = Registry::default();
    registry.register([
        plugin_sample::manifest()?,
        theme_hearth::manifest()?,
        theme_orbit::manifest()?,
    ])?;
    let mut preferred = "hearth".parse()?;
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
    let can_switch = registry
        .active()
        .any(|item| item.kind == BundleKind::Theme && item.id != selected.id);
    let launch = Launch::bundled(&selected.id.to_string(), gallery, can_switch)?;
    Ok((registry, launch))
}

#[cfg(test)]
mod tests {
    use super::{Launch, configure};

    /// Launch applies enablement in order and passes the final fallback to the renderer.
    #[test]
    fn disabled_requested_theme_launches_the_remaining_enabled_program() {
        let args = [
            "--theme",
            "hearth",
            "--disable",
            "orbit",
            "--enable",
            "orbit",
            "--disable",
            "hearth",
        ];
        let (_, launch) = configure(args.into_iter().map(str::to_owned)).unwrap();
        assert_eq!(launch, Launch::bundled("orbit", false, false).unwrap());
    }
}
