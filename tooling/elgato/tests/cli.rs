//! Hardware-independent CLI contracts. spec: docs/tooling/elgato.tool.md
use std::{fs, io, os::unix::fs::PermissionsExt, path::Path, process::Command};

/// Keep the test process away from real capture programs.
fn cli(dir: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_elgato"));
    let _ = command.current_dir(dir).env_clear().env("PATH", dir);
    command
}

/// Supply a local command double in the isolated search path.
fn program(path: &Path, body: &str) -> io::Result<()> {
    fs::write(path, format!("#!/bin/sh\n{body}\n"))?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))
}

/// Audio needs no camera and reports a parseable saved path.
#[test]
fn saves_audio() {
    let dir = tempfile::tempdir().unwrap();
    program(
        &dir.path().join("pactl"),
        "echo '7 alsa_input.usb-Elgato_Elgato_4K_X_test'",
    )
    .unwrap();
    program(
        &dir.path().join("ffmpeg"),
        r#"for last do :; done
printf audio > "$last""#,
    )
    .unwrap();
    let output = cli(dir.path())
        .args(["sample.wav", "--json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(output.stderr, b"");
    assert_eq!(
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap(),
        serde_json::json!({"path":"sample.wav"})
    );
    assert_eq!(fs::read(dir.path().join("sample.wav")).unwrap(), b"audio");
}

/// A missing dependency cannot produce a successful report or a file.
#[test]
fn missing_dependency() {
    let dir = tempfile::tempdir().unwrap();
    let output = cli(dir.path())
        .args(["sample.wav", "--json"])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stdout, b"");
    assert!(output.stderr.starts_with(b"E_CAPTURE"));
    assert!(!dir.path().join("sample.wav").try_exists().unwrap());
}

/// Reject invalid combinations and protect an existing file before discovery.
#[test]
fn rejects_invalid_requests() {
    let dir = tempfile::tempdir().unwrap();
    let saved = dir.path().join("saved.png");
    fs::write(&saved, b"original").unwrap();
    for args in [
        &["saved.png"][..],
        &["a.png", "--seconds", "1"],
        &["a.wav", "--hdr10"],
        &["a.mp4", "--seconds", "0"],
        &["a.jpg"],
    ] {
        let output = cli(dir.path()).args(args).output().unwrap();
        assert_eq!(output.status.code(), Some(2));
        assert_eq!(output.stdout, b"");
        assert_ne!(output.stderr, b"");
    }
    assert_eq!(fs::read(saved).unwrap(), b"original");
}
