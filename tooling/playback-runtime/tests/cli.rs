//! Offline CLI contract checks; no dependency downloads.
//! spec: docs/tooling/playback-runtime.tool.md#exit-codes

use std::process::Command;

/// Help works without builder dependencies or runtime preparation.
#[test]
fn help_needs_no_dependencies() {
    let output = Command::new(env!("CARGO_BIN_EXE_playback-runtime"))
        .arg("--help")
        .env_clear()
        .output()
        .unwrap();
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("debug|release"));
    assert_eq!(output.stderr, b"");
}

/// Invalid profiles ask the caller to act without preparing anything.
#[test]
fn rejects_unknown_profile() {
    let output = Command::new(env!("CARGO_BIN_EXE_playback-runtime"))
        .arg("../other")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(output.stdout, b"");
    assert!(String::from_utf8_lossy(&output.stderr).contains("E_ARGS"));
}
