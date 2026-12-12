//! Export Vision's shared roles as Android resources during the Gradle build.
//! spec: docs/architecture/vision.md#native-roles
use std::{
    fs,
    io::{self, Write},
    path::Path,
    process::ExitCode,
};
use theme_vision::semantics::{Mode, semantics};

/// The two modes vary panel opacity. Their shared roles have identical values.
fn emit(root: &Path) -> io::Result<()> {
    let values = root.join("values");
    fs::create_dir_all(&values)?;
    let mut xml = io::BufWriter::new(fs::File::create(values.join("vision_roles.xml"))?);
    let roles = semantics(Mode::Glass);
    writeln!(xml, "<resources>")?;
    for (name, colour) in [
        ("ink", roles.colour_canvas().surface()),
        ("snow", roles.colour_canvas().foreground()),
        ("slate", roles.colour_content().surface()),
        ("mist", roles.colour_secondary()),
        ("sea_glass", roles.colour_accent()),
        ("selected", roles.colour_focused().surface()),
        ("on_selected", roles.colour_focused().foreground()),
    ] {
        let rgb = colour.resolve();
        writeln!(
            xml,
            "  <color name=\"{name}\">#{:02X}{:02X}{:02X}</color>",
            rgb.red(),
            rgb.green(),
            rgb.blue()
        )?;
    }
    for (name, length) in [
        ("radius_art", roles.radius_artwork()),
        ("radius_control", roles.radius_option()),
        ("radius_panel", roles.radius_panel()),
    ] {
        writeln!(
            xml,
            "  <dimen name=\"{name}\">{}dp</dimen>",
            length.resolve().get()
        )?;
    }
    writeln!(xml, "</resources>")?;
    xml.flush()
}

/// The generated directory is private to the resource task.
fn main() -> ExitCode {
    let Some(path) = std::env::args_os().nth(1) else {
        return ExitCode::from(2);
    };
    match emit(Path::new(&path)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            let _ = writeln!(io::stderr().lock(), "Vision resources: {error}");
            ExitCode::FAILURE
        }
    }
}
