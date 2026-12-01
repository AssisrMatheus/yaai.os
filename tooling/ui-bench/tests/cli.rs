//! Exit codes, streams and JSON shape of the installed binary.
//! spec: docs/tooling/ui-bench.tool.md#exit-codes
use std::{
    path::{Path, PathBuf},
    process::Command,
};

/// Stdout, stderr and exit code of one invocation.
type Outcome = (String, String, Option<i32>);

/// Run the binary with a cleared environment from the fixtures directory.
fn bench(args: &[&str]) -> Outcome {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
    let output = Command::new(env!("CARGO_BIN_EXE_ui-bench"))
        .args(args)
        .current_dir(fixtures)
        .env_clear()
        .output();
    assert!(output.is_ok(), "the built binary starts");
    output.map_or_else(
        |_| (String::new(), String::new(), None),
        |output| {
            (
                String::from_utf8_lossy(&output.stdout).into_owned(),
                String::from_utf8_lossy(&output.stderr).into_owned(),
                output.status.code(),
            )
        },
    )
}

/// The pinned report of `capture.json`.
fn pinned() -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/baseline.json");
    let text = std::fs::read_to_string(&path);
    assert!(text.is_ok(), "read {}", path.display());
    text.unwrap_or_default()
}

/// A headless run labels its figure reducer latency and never input-to-frame.
#[test]
fn headless_run_passes_and_says_what_it_measured() {
    let (stdout, stderr, code) = bench(&[
        "run", "--items", "100", "--rows", "3", "--steps", "50", "--warmup", "0",
    ]);
    assert!(
        stdout.starts_with(
            "ui-bench run ok measure=reducer-latency input_to_frame=unmeasured samples=50 "
        ),
        "{stdout}"
    );
    assert_eq!(stdout.lines().count(), 1, "{stdout}");
    assert_eq!((stderr.as_str(), code), ("", Some(0)));
}

/// The capture report equals the pinned file, key for key.
#[test]
fn capture_json_matches_the_pinned_report() {
    let (stdout, stderr, code) = bench(&["capture", "--file", "capture.json", "--json"]);
    assert_eq!(stdout, pinned());
    assert_eq!((stderr.as_str(), code), ("", Some(0)));
}

/// Each regressed figure is reported on stdout and as an actionable stderr line.
#[test]
fn regression_against_baseline_exits_two() {
    let (stdout, stderr, code) = bench(&[
        "capture",
        "--file",
        "capture-regressed.json",
        "--baseline",
        "baseline.json",
    ]);
    assert!(
        stdout.starts_with("ui-bench capture regressed measure=input-to-present "),
        "{stdout}"
    );
    assert_eq!(
        stdout.lines().skip(1).collect::<Vec<_>>(),
        [
            "regression p95_ns=32999998 baseline_p95_ns=16666666 allowed_percent=10",
            "regression missed_refresh=1/5 baseline_missed_refresh=0/5",
            "regression focus_rerenders=15/4 baseline_focus_rerenders=8/4",
        ]
    );
    assert_eq!(
        stderr
            .lines()
            .filter(|line| line.starts_with("E_REGRESSION "))
            .count(),
        3
    );
    assert_eq!(code, Some(2));
}

/// Reducer latency cannot be gated against an input-to-present baseline.
#[test]
fn mixed_measures_exit_two_without_a_report() {
    let (stdout, stderr, code) = bench(&[
        "run",
        "--steps",
        "10",
        "--warmup",
        "0",
        "--baseline",
        "baseline.json",
        "--json",
    ]);
    assert_eq!(stdout, "");
    assert!(
        stderr.starts_with(
            "E_MEASURE baseline measures InputToPresent but this run measures ReducerLatency."
        ),
        "{stderr}"
    );
    assert_eq!(code, Some(2));
}

/// A missing capture and an empty run are the caller's to fix.
#[test]
fn invalid_input_exits_two() {
    let (stdout, stderr, code) = bench(&["capture", "--file", "absent.json"]);
    assert_eq!((stdout.as_str(), code), ("", Some(2)));
    assert!(
        stderr.starts_with("E_INPUT absent.json cannot read capture: "),
        "{stderr}"
    );
    let (stdout, stderr, code) = bench(&["run", "--steps", "0"]);
    assert_eq!((stdout.as_str(), code), ("", Some(2)));
    assert_eq!(
        stderr,
        "E_INPUT --steps is 0. Pass at least one timed step.\n"
    );
}

/// A report that cannot be written is the tool's failure, with no report on stdout.
#[test]
fn unwritable_report_exits_one() {
    let (stdout, stderr, code) = bench(&[
        "capture",
        "--file",
        "capture.json",
        "--out",
        "missing-dir/report.json",
        "--json",
    ]);
    assert_eq!((stdout.as_str(), code), ("", Some(1)));
    assert!(
        stderr.starts_with("E_OUTPUT missing-dir/report.json cannot write report: "),
        "{stderr}"
    );
}

/// Help answers without input and exits zero.
#[test]
fn help_exits_zero() {
    for args in [&["--help"][..], &["run", "--help"], &["capture", "--help"]] {
        let (stdout, stderr, code) = bench(args);
        assert!(stdout.contains("Example: bin/ui-bench"), "{stdout}");
        assert_eq!((stderr.as_str(), code), ("", Some(0)));
    }
}

/// A headless baseline round-trips, and gates only a run of the same workload.
#[test]
fn headless_baseline_requires_the_same_workload() {
    let dir = std::env::temp_dir().join(format!("ui-bench-cli-{}", std::process::id()));
    assert!(
        std::fs::create_dir_all(&dir).is_ok(),
        "create {}",
        dir.display()
    );
    let baseline = dir.join("headless.json");
    let baseline = baseline.to_string_lossy();
    let small = [
        "run", "--items", "50", "--rows", "3", "--steps", "40", "--warmup", "0",
    ];
    let (_, stderr, code) = bench(&[&small[..], &["--out", &baseline]].concat());
    assert_eq!((stderr.as_str(), code), ("", Some(0)));
    // * The allowance absorbs host timing noise; this case checks comparability, not speed.
    let (stdout, stderr, code) = bench(
        &[
            &small[..],
            &["--baseline", &baseline, "--max-p95-regression", "1000000"],
        ]
        .concat(),
    );
    assert!(stdout.starts_with("ui-bench run ok "), "{stdout}");
    assert_eq!((stderr.as_str(), code), ("", Some(0)));
    let (stdout, stderr, code) = bench(&[
        "run",
        "--items",
        "50",
        "--rows",
        "4",
        "--steps",
        "40",
        "--warmup",
        "0",
        "--baseline",
        &baseline,
    ]);
    assert_eq!((stdout.as_str(), code), ("", Some(2)));
    assert!(
        stderr.starts_with(
            "E_WORKLOAD baseline ran \"headless items=50 rows=3 steps=40 warmup=0 seed=7\""
        ),
        "{stderr}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
