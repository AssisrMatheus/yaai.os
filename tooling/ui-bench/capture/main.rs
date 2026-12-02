//! Capture real pixels and presentation latency from a Linux product executable.
//! spec: docs/tooling/ui-bench.tool.md#commands
mod session;
mod trace;

use clap::Parser;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use session::Session;
use std::{
    ffi::OsString,
    fs::{self, File},
    io::{self, BufReader, Write},
    path::{Path, PathBuf},
    process::ExitCode,
};

/// Product capture parameters.
#[derive(Debug, Parser)]
#[command(name = "ui-bench live")]
struct Args {
    /// Normal native application executable built in release mode.
    #[arg(long)]
    app: PathBuf,
    /// External Fakeland CLI executable.
    #[arg(long, default_value = "fakeland")]
    fakeland: PathBuf,
    /// New directory for the raw traces, screenshots and verdict.
    #[arg(long)]
    out: PathBuf,
    /// Keys needed to enter the library from the normal launch state, in order.
    #[arg(long)]
    enter: Vec<String>,
    /// Product launch argument, repeatable.
    #[arg(long, allow_hyphen_values = true)]
    app_arg: Vec<String>,
    /// Simulated output width in pixels.
    #[arg(long, default_value_t = 800)]
    width: u32,
    /// Simulated output height in pixels.
    #[arg(long, default_value_t = 480)]
    height: u32,
    /// Even number of measured presses per phase.
    #[arg(long, default_value_t = 24)]
    samples: usize,
    /// Inject inputs this many milliseconds after a refresh instead of sampling different phases.
    #[arg(long, value_parser = clap::value_parser!(u8).range(0..=16))]
    fixed_phase_ms: Option<u8>,
    /// Pixel detector rectangle, formatted X,Y,W,H. Defaults to the output.
    #[arg(long)]
    roi: Option<String>,
    /// Fail if either phase exceeds this absolute p95 limit in nanoseconds.
    #[arg(long)]
    budget_p95_ns: Option<u64>,
    /// Fail if either phase missed more refreshes while inputs awaited a visible response.
    #[arg(long)]
    max_missed_refreshes: Option<usize>,
    /// Fail if live element counts are absent or exceed this per-phase limit.
    #[arg(long)]
    max_live_elements: Option<usize>,
    /// Write the machine-readable verdict to stdout.
    #[arg(long)]
    json: bool,
}

/// Renderer-owned cumulative counters and measured collection size.
#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
struct Counters {
    /// Root renders.
    root: u64,
    /// Collection renders.
    collection: u64,
    /// Focus indicator renders.
    focus: u64,
    /// Visible logical rows.
    rows: usize,
    /// Entire logical collection.
    items: usize,
    /// Instrumented live elements when available.
    live_elements: Option<usize>,
}

/// Public input or measurement failure.
fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// Decode compositor/controller JSON before consulting any fields.
fn decode(bytes: &[u8]) -> io::Result<Value> {
    Ok(serde_json::from_slice(bytes)?)
}

/// Read the latest complete renderer snapshot after settling the window.
fn counters(session: &Session) -> io::Result<Counters> {
    let logs = decode(&session.control(["logs", "--lines", "500"])?)?;
    let value = logs
        .get("stderr")
        .and_then(Value::as_str)
        .and_then(|log| {
            log.lines()
                .rev()
                .find_map(|line| line.strip_prefix("YAAI_BENCH "))
        })
        .ok_or_else(|| invalid("missing YAAI_BENCH renderer counters on app stderr"))?;
    Ok(serde_json::from_str(value)?)
}

/// Save a JSON artifact with stable field names.
fn write_json<T: Serialize>(path: &Path, value: &T) -> io::Result<()> {
    let mut file = File::create(path)?;
    serde_json::to_writer_pretty(&mut file, value)?;
    writeln!(file)
}

/// Query the compositor for a disjoint region in output pixels.
fn region(args: &Args) -> io::Result<Value> {
    let [x, y, w, h] = if let Some(roi) = &args.roi {
        let parts: Vec<_> = roi
            .split(',')
            .map(str::parse::<u32>)
            .collect::<Result<_, _>>()
            .map_err(|_| invalid("invalid --roi; use X,Y,W,H"))?;
        <[u32; 4]>::try_from(parts).map_err(|_| invalid("invalid --roi; use X,Y,W,H"))?
    } else {
        [0, 0, args.width, args.height]
    };
    if w == 0
        || h == 0
        || x.checked_add(w).is_none_or(|n| n > args.width)
        || y.checked_add(h).is_none_or(|n| n > args.height)
    {
        return Err(invalid("pixel region must fit the output"));
    }
    Ok(json!({ "x":x, "y":y, "w":w, "h":h }))
}

/// Capture one initialised session, recording one phase without counting idle gaps as missed frames.
fn phase(
    session: &Session,
    args: &Args,
    phase: &str,
    roi: &Value,
    date: &str,
) -> io::Result<Phase> {
    let before = counters(session)?;
    let report_path = args.out.join(format!("{phase}-fakeland.json"));
    let trace_path = args.out.join(format!("{phase}.jsonl"));
    let focus = phase == "focus";
    let mut params = json!({"key":"Down","undo":if focus { Some("Up") } else { None },"repeats":args.samples,
        "detector":"pixels","roi":roi,"timeout":"1s","threshold":0.00001,"seed":7});
    if let Some(ms) = args.fixed_phase_ms {
        let _ = params
            .as_object_mut()
            .ok_or_else(|| invalid("expected probe options"))?
            .insert(
                "phase".into(),
                json!({"type":"fixed","offset":format!("{ms}ms")}),
            );
    }
    drop(session.control(["trace", "start"])?);
    let bench = session.control([
        OsString::from("bench"),
        "key-latency".into(),
        "--iterations".into(),
        "1".into(),
        "--warmup".into(),
        "0".into(),
        "--params-json".into(),
        params.to_string().into(),
        "--report".into(),
        report_path.clone().into_os_string(),
    ]);
    drop(session.control([
        OsString::from("trace"),
        "stop".into(),
        trace_path.clone().into_os_string(),
    ])?);
    drop(bench?);
    session.settle()?;
    let after = counters(session)?;
    let measured = trace::measure(BufReader::new(File::open(trace_path)?), args.samples)?;
    let difference = |new: u64, old: u64| {
        new.checked_sub(old)
            .ok_or_else(|| invalid("renderer counters went backwards"))
    };
    let collection = difference(after.collection, before.collection)?;
    let indicator = difference(after.focus, before.focus)?;
    let root = difference(after.root, before.root)?;
    let benchmark = decode(&fs::read(report_path)?)?;
    let source = format!(
        "Linux product {phase} {}x{}@60; {} rows; {} items",
        args.width, args.height, before.rows, before.items
    );
    let capture = json!({"version":1,"source":source,"captured":date,"refresh_hz":60,"inputs":measured.inputs});
    write_json(&args.out.join(format!("{phase}-inputs.json")), &capture)?;
    let samples = u64::try_from(args.samples).map_err(|_| invalid("invalid sample count"))?;
    let repaint_ok = if focus {
        root == 0 && collection == 0 && before.rows == after.rows && indicator >= samples
    } else {
        collection >= samples
    };
    let element_error = element_finding(
        args.max_live_elements,
        before.live_elements,
        after.live_elements,
    );
    if let Some(error) = &element_error {
        let _ = writeln!(io::stderr(), "E_REGRESSION {phase} {error}");
    }
    let valid = benchmark
        .pointer("/validity/valid")
        .and_then(Value::as_bool)
        .ok_or_else(|| invalid("Fakeland report lacks validity status"))?;
    Ok(Phase {
        inputs: args.samples,
        p95_ns: measured.p95_ns,
        missed_refreshes: measured.missed,
        crossed_refreshes: measured.crossed,
        renders: RenderDelta {
            root,
            collection,
            focus: indicator,
        },
        before,
        after,
        passed: element_error.is_none()
            && repaint_ok
            && valid
            && args
                .budget_p95_ns
                .is_none_or(|limit| measured.p95_ns <= limit)
            && args
                .max_missed_refreshes
                .is_none_or(|limit| measured.missed <= limit),
    })
}

/// Cumulative renderer advances while a single phase ran.
#[derive(Debug, Serialize)]
struct RenderDelta {
    /// Root region renders.
    root: u64,
    /// Collection region renders.
    collection: u64,
    /// Focus feedback renders.
    focus: u64,
}

/// Presentation and invalidation verdict for one action.
#[derive(Debug, Serialize)]
struct Phase {
    /// Number of completed input/pixel/presentation joins.
    inputs: usize,
    /// Nearest-rank response latency in nanoseconds.
    p95_ns: u64,
    /// All raw refresh crossings, including inputs dispatched after the compositor latch.
    crossed_refreshes: usize,
    /// Refresh opportunities whose latch was still available when dispatched.
    missed_refreshes: usize,
    /// Region render counts.
    renders: RenderDelta,
    /// Counters before injection.
    before: Counters,
    /// Counters after settling the final response.
    after: Counters,
    /// Whether the timing budget, invalidation rules and compositor validity passed.
    passed: bool,
}

/// Product capture for one window geometry.
#[derive(Debug, Serialize)]
struct Summary {
    /// Output width and height.
    output: [u32; 2],
    /// Virtual refresh rate.
    refresh_hz: u32,
    /// Dispatch phase in milliseconds, or a seeded randomized phase when absent.
    fixed_phase_ms: Option<u8>,
    /// Pixel detector bounds.
    roi: Value,
    /// Limit applied to both phases.
    budget_p95_ns: Option<u64>,
    /// Maximum missed refreshes per phase when a gate is supplied.
    max_missed_refreshes: Option<usize>,
    /// Maximum live elements permitted when configured.
    max_live_elements: Option<usize>,
    /// In-viewport movement.
    focus: Phase,
    /// Movement across the viewport boundary.
    scroll: Phase,
    /// Both gates passed.
    passed: bool,
}

/// Verify that the renderer supplied both counters before applying a requested ceiling.
fn element_finding(
    limit: Option<usize>,
    before: Option<usize>,
    after: Option<usize>,
) -> Option<String> {
    let limit = limit?;
    let Some((before, after)) = before.zip(after) else {
        return Some(format!("live element count unavailable; limit={limit}"));
    };
    let count = before.max(after);
    (count > limit).then(|| format!("live_elements={count} max_live_elements={limit}"))
}

/// Capture the screen, an in-viewport focus move, and then inputs that scroll the collection.
fn capture(args: &Args) -> io::Result<Summary> {
    if args.samples < 2 || !args.samples.is_multiple_of(2) {
        return Err(invalid("--samples must be positive and even"));
    }
    let roi = region(args)?;
    let app = args.app.canonicalize()?;
    fs::create_dir(&args.out)?;
    let session = Session::start(&args.fakeland, args.width, args.height, &args.out)?;
    let mut launch: Vec<OsString> = [
        "launch",
        "--wait",
        "20s",
        "--env",
        "YAAI_BENCH_TRACE=1",
        "--",
    ]
    .into_iter()
    .map(Into::into)
    .collect();
    launch.push(app.into_os_string());
    launch.extend(args.app_arg.iter().map(OsString::from));
    let window = decode(&session.control(launch)?)?;
    write_json(&args.out.join("window.json"), &window)?;
    if window.pointer("/window/geometry/w").and_then(Value::as_u64) != Some(u64::from(args.width))
        || window.pointer("/window/geometry/h").and_then(Value::as_u64)
            != Some(u64::from(args.height))
    {
        return Err(invalid("mapped window size differs from requested output"));
    }
    for key in &args.enter {
        drop(session.control(["key", key])?);
        session.settle()?;
    }
    session.settle()?;
    let initial = counters(&session)?;
    if initial.rows < 2 || initial.items <= initial.rows.saturating_add(args.samples) {
        return Err(invalid(
            "expected a scrollable sample collection with enough items",
        ));
    }
    let shot = |name: &str| {
        session
            .control([OsString::from("shot"), args.out.join(name).into_os_string()])
            .map(drop)
    };
    shot("initial.png")?;
    drop(session.control(["key", "Down"])?);
    session.settle()?;
    shot("focus.png")?;
    drop(session.control(["key", "Up"])?);
    session.settle()?;
    let today = std::process::Command::new("date")
        .args(["-u", "+%F"])
        .output()?;
    if !today.status.success() {
        return Err(io::Error::other("could not read capture date"));
    }
    let date = String::from_utf8(today.stdout).map_err(|_| invalid("invalid date output"))?;
    let focus = phase(&session, args, "focus", &roi, date.trim())?;
    for _ in 1..initial.rows {
        drop(session.control(["key", "Down"])?);
        session.settle()?;
    }
    let scroll = phase(&session, args, "scroll", &roi, date.trim())?;
    shot("scroll.png")?;
    let passed = focus.passed && scroll.passed;
    let result = Summary {
        output: [args.width, args.height],
        refresh_hz: 60,
        fixed_phase_ms: args.fixed_phase_ms,
        roi,
        budget_p95_ns: args.budget_p95_ns,
        max_missed_refreshes: args.max_missed_refreshes,
        max_live_elements: args.max_live_elements,
        focus,
        scroll,
        passed,
    };
    write_json(&args.out.join("summary.json"), &result)?;
    Ok(result)
}

/// Report the gate to the shell and keep errors off stdout.
fn main() -> ExitCode {
    let args = Args::parse();
    match capture(&args) {
        Ok(report) => {
            let result = if args.json {
                serde_json::to_writer(io::stdout(), &report)
                    .map_err(io::Error::from)
                    .and_then(|()| writeln!(io::stdout()))
            } else {
                writeln!(
                    io::stdout(),
                    "ui-bench live passed={} focus_p95_ns={} scroll_p95_ns={} evidence={}",
                    report.passed,
                    report.focus.p95_ns,
                    report.scroll.p95_ns,
                    args.out.display()
                )
            };
            if result.is_err() {
                ExitCode::FAILURE
            } else if report.passed {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(2)
            }
        }
        Err(error) => {
            let _ = writeln!(io::stderr(), "ui-bench live: {error}");
            if error.kind() == io::ErrorKind::InvalidData {
                ExitCode::from(2)
            } else {
                ExitCode::FAILURE
            }
        }
    }
}

#[cfg(test)]
mod tests {
    //! Exercise optional renderer telemetry and user-visible budget diagnostics.
    use super::element_finding;

    #[test]
    fn enforces_the_larger_observed_live_count() {
        assert_eq!(
            element_finding(Some(27), Some(25), Some(28)).as_deref(),
            Some("live_elements=28 max_live_elements=27")
        );
        assert!(element_finding(Some(27), Some(27), Some(25)).is_none());
        assert!(element_finding(Some(27), None, Some(25)).is_some());
        assert!(element_finding(None, None, None).is_none());
    }
}
