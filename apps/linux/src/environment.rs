//! Load local configuration before any app threads start.
//! spec: docs/specs/gpui-adapter.spec.md#rules

use std::io;
use std::path::Path;

/// Load app overrides, repository defaults and renderer defaults in priority order.
///
/// # Errors
/// Returns a safe diagnostic if a present dotenv file cannot be read or parsed.
pub(super) fn load() -> io::Result<()> {
    let app = Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = app.join("../..");
    load_directories(&[app, &root, &root.join("packages/ui-gpui")])
}

/// Load ordered workspace roots before starting threads.
///
/// # Errors
/// Returns a redacted diagnostic for unreadable or malformed files.
pub(super) fn load_directories(directories: &[&Path]) -> io::Result<()> {
    for directory in directories {
        for name in [".env.local", ".env"] {
            let path = directory.join(name);
            // This runs only at startup, before GPUI or application workers exist.
            match dotenvy::from_path(&path) {
                Ok(()) => {}
                Err(dotenvy::Error::Io(error)) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => {
                    let kind = match error {
                        dotenvy::Error::Io(error) => error.kind(),
                        dotenvy::Error::LineParse(..) | dotenvy::Error::EnvVar(_) | _ => {
                            io::ErrorKind::InvalidData
                        }
                    };
                    // dotenvy parse errors contain source text, which can include secrets.
                    return Err(io::Error::new(
                        kind,
                        format!(
                            "Cannot load {}; check its permissions and dotenv syntax",
                            path.display()
                        ),
                    ));
                }
            }
        }
    }
    Ok(())
}
