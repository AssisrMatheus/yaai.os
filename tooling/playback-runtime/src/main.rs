//! Prepare checksum-pinned playback dependencies beside the app; never shipped.
//! spec: docs/tooling/playback-runtime.tool.md#commands

mod library;

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};

/// Repository root independent of the caller's working directory.
const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");
/// Exact supported Bun release, shared with the app packaging contract.
const BUN_VERSION: &str = include_str!("../../../.bun-version");

/// Execute one build dependency, keeping stdout reserved for the verdict.
fn run(command: &mut Command) -> io::Result<()> {
    let status = command.stdout(Stdio::null()).status()?;
    if status.success() {
        Ok(())
    } else {
        Err(io::Error::other(format!("{command:?} failed: {status}")))
    }
}

/// Verify a cached artifact before use, including on cache hits.
fn verify(path: &Path, hash: &str) -> io::Result<bool> {
    if !path.is_file() {
        return Ok(false);
    }
    let output = Command::new("shasum")
        .args(["-a", "256"])
        .arg(path)
        .output()?;
    Ok(output.status.success()
        && String::from_utf8_lossy(&output.stdout)
            .split_whitespace()
            .next()
            == Some(hash))
}

/// Download an immutable release and verify it before extraction or execution.
fn download(url: &str, hash: &str) -> io::Result<PathBuf> {
    let cache = Path::new(ROOT).join("target/playback-downloads");
    fs::create_dir_all(&cache)?;
    let path = cache.join(hash);
    if !verify(&path, hash)? {
        let partial = path.with_extension("partial");
        run(Command::new("curl")
            .args([
                "--fail",
                "--location",
                "--silent",
                "--show-error",
                "--max-time",
                "300",
                "--output",
            ])
            .arg(&partial)
            .arg(url))?;
        if !verify(&partial, hash)? {
            return Err(io::Error::other(
                "E_CHECKSUM: release checksum differs; inspect the pinned release before retrying",
            ));
        }
        fs::rename(partial, &path)?;
    }
    Ok(path)
}

/// Select released upstream artifacts for the build host.
fn artifacts() -> Option<(&'static str, &'static str)> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("macos", "aarch64" | "x86_64") => Some((
            "yt-dlp_macos",
            "43fc87fc581f64b48c366ce20b9cacb9c2949cc1ac4b9eca56fe25ac52dbb63b",
        )),
        ("linux", "x86_64") => Some((
            "yt-dlp_linux",
            "cc4a3aa98fb438a1dac04a6fb006fe57acbeed00fc12db9ec84e3036dbbe6ccb",
        )),
        ("linux", "aarch64") => Some((
            "yt-dlp_linux_aarch64",
            "e80b05e7e7ae5e2b7ff480937b51699c733563bfa5c185a19dfceadc4e6191bf",
        )),
        _ => None,
    }
}

/// Stage a complete runtime, validating executables before publishing it.
fn prepare(profile: &str, artifacts: (&str, &str)) -> io::Result<()> {
    let (ytdlp_name, ytdlp_hash) = artifacts;
    let destination = Path::new(ROOT)
        .join("target")
        .join(profile)
        .join("playback");
    let staging = destination.with_extension("staging");
    if staging.exists() {
        fs::remove_dir_all(&staging)?;
    }
    fs::create_dir_all(&staging)?;
    let bun = Command::new("bun").arg("--version").output()?;
    if !bun.status.success() || String::from_utf8_lossy(&bun.stdout).trim() != BUN_VERSION.trim() {
        return Err(io::Error::other(
            "E_BUN: install the root .bun-version on the build machine and retry",
        ));
    }
    let bun_path = Command::new("bun")
        .args(["-e", "process.stdout.write(process.execPath)"])
        .output()?;
    if !bun_path.status.success() {
        return Err(io::Error::other("E_BUN: cannot locate Bun executable"));
    }
    let _ = fs::copy(
        String::from_utf8_lossy(&bun_path.stdout).as_ref(),
        staging.join("bun"),
    )?;
    let ytdlp = download(
        &format!("https://github.com/yt-dlp/yt-dlp/releases/download/2026.11.23/{ytdlp_name}.zip"),
        ytdlp_hash,
    )?;
    run(Command::new("unzip")
        .arg("-q")
        .arg(ytdlp)
        .arg("-d")
        .arg(&staging))?;
    fs::rename(staging.join(ytdlp_name), staging.join("yt-dlp"))?;
    run(Command::new("chmod")
        .arg("755")
        .arg(staging.join("yt-dlp"))
        .arg(staging.join("bun")))?;
    for executable in [&staging.join("yt-dlp"), &staging.join("bun")] {
        run(Command::new(executable)
            .arg("--version")
            .env("PATH", "/usr/bin:/bin"))?;
    }
    library::prepare(&staging)?;
    let tool = std::env::current_exe()?;
    let helper = tool
        .parent()
        .ok_or_else(|| io::Error::other("E_EXTRACT: missing tool directory"))?
        .join("playback-extract");
    let _ = fs::copy(helper, staging.join("extract"))?;
    if destination.exists() {
        fs::remove_dir_all(&destination)?;
    }
    fs::rename(staging, destination)
}

/// Parse noninteractive build inputs and map failures to the tool exit contract.
#[expect(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "The CLI boundary owns verdicts and actionable diagnostics."
)]
fn main() -> ExitCode {
    let args: Vec<_> = std::env::args().skip(1).collect();
    if args == ["--help"] {
        println!(
            "playback-runtime <debug|release> [--json]\nPrepare bundled libmpv, yt-dlp/EJS and Bun in target/<profile>/playback.\nExample: bin/playback-runtime debug\nExit: 0 ready, 2 invalid input, 1 build dependency failed."
        );
        return ExitCode::SUCCESS;
    }
    let Some(profile) = args
        .first()
        .filter(|profile| matches!(profile.as_str(), "debug" | "release"))
    else {
        eprintln!("E_ARGS: use bin/playback-runtime <debug|release> [--json]");
        return ExitCode::from(2);
    };
    if args.len() > 2 || args.get(1).is_some_and(|arg| arg != "--json") {
        eprintln!("E_ARGS: use bin/playback-runtime --help");
        return ExitCode::from(2);
    }
    let Some(artifacts) = artifacts() else {
        eprintln!("E_TARGET: build on macOS or Linux arm64/x86_64");
        return ExitCode::from(2);
    };
    match prepare(profile, artifacts) {
        Ok(()) => {
            if args.get(1).is_some() {
                println!("{{\"profile\":\"{profile}\",\"ready\":true}}");
            } else {
                println!("playback-runtime {profile}: ready");
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!(
                "E_RUNTIME: {error}; repair the build dependency and retry bin/playback-runtime {profile}"
            );
            ExitCode::FAILURE
        }
    }
}
