//! Verify dotenv startup precedence and safe failures in single-threaded processes.
//! spec: docs/specs/gpui-adapter.spec.md#rules

#[expect(
    dead_code,
    reason = "isolated test roots replace the production workspace roots"
)]
#[path = "../src/environment.rs"]
mod environment;

use std::error::Error;
use std::fs;
use std::path::Path;
use std::process::Command;

/// Run isolated startup scenarios without touching developer configuration.
fn main() -> Result<(), Box<dyn Error>> {
    if let Some(root) = std::env::args_os().nth(1) {
        environment::load_directories(&[&Path::new(&root).join("app"), Path::new(&root)])?;
        if Some(std::env::var("YAAI_YOUTUBE_CLIENT_ID")?) != std::env::args().nth(2)
            || std::env::var("YAAI_YOUTUBE_CLIENT_SECRET")? != "root"
        {
            return Err("dotenv precedence or fallback failed".into());
        }
        return Ok(());
    }
    let root = tempfile::tempdir()?;
    let app = root.path().join("app");
    fs::create_dir(&app)?;
    fs::write(
        root.path().join(".env"),
        "YAAI_YOUTUBE_CLIENT_ID=root\nYAAI_YOUTUBE_CLIENT_SECRET=root\n",
    )?;
    fs::write(app.join(".env"), "YAAI_YOUTUBE_CLIENT_ID=app\n")?;
    fs::write(
        app.join(".env.local"),
        "YAAI_YOUTUBE_CLIENT_ID='local value'\n",
    )?;
    let executable = std::env::current_exe()?;
    for expected in ["inherited", "local value", "app", "root"] {
        let mut command = Command::new(&executable);
        let command = command
            .env_clear()
            .current_dir("/")
            .arg(root.path())
            .arg(expected);
        if expected == "inherited" {
            let _ = command.env("YAAI_YOUTUBE_CLIENT_ID", expected); // Builder returns the same command.
        }
        let output = command.output()?;
        if !output.status.success() {
            return Err(format!(
                "startup scenario {expected}: {}",
                String::from_utf8_lossy(&output.stderr)
            )
            .into());
        }
        if expected == "local value" {
            fs::remove_file(app.join(".env.local"))?;
        } else if expected == "app" {
            fs::remove_file(app.join(".env"))?;
        }
    }
    fs::write(app.join(".env"), "SECRET='do-not-print-this\n")?;
    let output = Command::new(executable)
        .env_clear()
        .arg(root.path())
        .arg("root")
        .output()?;
    if output.status.success() {
        return Err("malformed dotenv file accepted".into());
    }
    let diagnostic = String::from_utf8(output.stderr)?;
    if !diagnostic.contains("dotenv syntax") || diagnostic.contains("do-not-print-this") {
        return Err("dotenv failure diagnostic missing or exposes secrets".into());
    }
    Ok(())
}
