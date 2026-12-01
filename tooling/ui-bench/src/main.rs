//! Benchmark remote focus and scrolling through the listbox, and gate captured frame timing.
//! spec: docs/tooling/ui-bench.tool.md
mod capture;
mod headless;
mod report;
mod stats;

use clap::{Args, Parser, Subcommand};
use report::{Gate, Report};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::ExitCode,
    time::Instant,
};

/// The process's monotonic clock in nanoseconds since the call, read only at this edge
/// and injected into the measurement.
#[expect(
    clippy::disallowed_methods,
    reason = "BP-RUST-075: the benchmark edge owns the clock and injects it into the run"
)]
fn monotonic() -> impl FnMut() -> u64 {
    let origin = Instant::now();
    move || u64::try_from(origin.elapsed().as_nanos()).unwrap_or(u64::MAX)
}

/// Benchmark focus and scrolling through the shipped listbox and a virtualised window.
#[derive(Debug, Parser)]
#[command(
    name = "ui-bench",
    after_help = "Exit: 0 gate holds, 2 invalid input or regression, 1 tool or write failure.\nExample: bin/ui-bench run --steps 20000 --json"
)]
struct Cli {
    /// What to measure.
    #[command(subcommand)]
    command: Command,
}

/// Subcommands.
#[derive(Debug, Subcommand)]
enum Command {
    /// Time remote input through proposal, update, scroll and projection. Reducer latency
    /// only: no renderer runs, so nothing here is input-to-frame.
    #[command(
        after_help = "Example: bin/ui-bench run --items 1000000 --rows 9 --steps 20000 --seed 7"
    )]
    Run(RunArgs),
    /// Summarise a renderer capture of observed presentation timestamps and render counters.
    #[command(
        after_help = "Example: bin/ui-bench capture --file capture.json --baseline baseline.json"
    )]
    Capture(CaptureArgs),
}

/// Headless workload.
#[derive(Debug, Args)]
struct RunArgs {
    /// Options in the listbox.
    #[arg(long, default_value_t = 1_000_000)]
    items: usize,
    /// Rows visible in the viewport.
    #[arg(long, default_value_t = 9)]
    rows: usize,
    /// Timed remote inputs.
    #[arg(long, default_value_t = 20_000)]
    steps: u64,
    /// Untimed inputs run before timing.
    #[arg(long, default_value_t = 1_000)]
    warmup: u64,
    /// Seed of the deterministic input script.
    #[arg(long, default_value_t = 7)]
    seed: u64,
    /// Gate and output options.
    #[command(flatten)]
    common: Common,
}

/// Capture input.
#[derive(Debug, Args)]
struct CaptureArgs {
    /// Capture JSON, version 1.
    #[arg(long)]
    file: PathBuf,
    /// Gate and output options.
    #[command(flatten)]
    common: Common,
}

/// Options shared by both measurements.
#[derive(Debug, Args)]
struct Common {
    /// Earlier `--json` report of the same measure to gate against.
    #[arg(long)]
    baseline: Option<PathBuf>,
    /// Allowed p95 growth over the baseline, in percent.
    #[arg(long, default_value_t = 10)]
    max_p95_regression: u32,
    /// Absolute p95 ceiling in nanoseconds.
    #[arg(long)]
    budget_p95_ns: Option<u64>,
    /// Also write the JSON report to this file.
    #[arg(long)]
    out: Option<PathBuf>,
    /// Print the report as one JSON object.
    #[arg(long)]
    json: bool,
}

/// Why no verdict was produced.
#[derive(Debug)]
enum Failure {
    /// The caller must change its input (exit 2).
    Caller(String),
    /// The tool or its environment failed (exit 1).
    Tool(String),
}

/// Read and parse a caller-supplied JSON file.
fn read_json<T: serde::de::DeserializeOwned>(path: &Path, what: &str) -> Result<T, Failure> {
    let text = fs::read_to_string(path).map_err(|error| {
        Failure::Caller(format!(
            "E_INPUT {} cannot read {what}: {error}. Pass an existing file.",
            path.display()
        ))
    })?;
    serde_json::from_str(&text).map_err(|error| {
        Failure::Caller(format!(
            "E_INPUT {}:{}:{} invalid {what}: {error}. See docs/tooling/ui-bench.tool.md#options.",
            path.display(),
            error.line(),
            error.column()
        ))
    })
}

/// Measure, gate and emit. Returns whether the gate holds.
fn execute(command: &Command) -> Result<bool, Failure> {
    let (name, mut current, common) = match command {
        Command::Run(args) => {
            if args.rows == 0 {
                return Err(Failure::Caller(
                    "E_INPUT --rows is 0. Pass at least one visible row.".to_owned(),
                ));
            }
            let report = headless::report(
                headless::Workload {
                    items: args.items,
                    rows: args.rows,
                    steps: args.steps,
                    warmup: args.warmup,
                    seed: args.seed,
                },
                &mut monotonic(),
            )
            .ok_or_else(|| {
                Failure::Caller("E_INPUT --steps is 0. Pass at least one timed step.".to_owned())
            })?;
            ("run", report, &args.common)
        }
        Command::Capture(args) => {
            let parsed: capture::Capture = read_json(&args.file, "capture")?;
            let report = capture::report(&parsed).map_err(|capture::Invalid(field)| {
                Failure::Caller(format!(
                    "E_CAPTURE {} {field}. See docs/tooling/ui-bench.tool.md#options.",
                    args.file.display()
                ))
            })?;
            ("capture", report, &args.common)
        }
    };
    let baseline = common
        .baseline
        .as_deref()
        .map(|path| read_json::<Report>(path, "baseline report"))
        .transpose()?;
    let gate = Gate {
        p95_regression_percent: common.max_p95_regression,
        budget_p95_ns: common.budget_p95_ns,
    };
    current
        .gate(gate, baseline.as_ref())
        .map_err(|mismatch| Failure::Caller(match mismatch {
            report::Incomparable::Measure { baseline, current } => format!(
                "E_MEASURE baseline measures {baseline:?} but this run measures {current:?}. Gate against a report of the same measure."
            ),
            report::Incomparable::Workload { baseline, current } => format!(
                "E_WORKLOAD baseline ran \"{baseline}\" but this run is \"{current}\". Rerun with the baseline's options or refresh it with --out."
            ),
        }))?;
    let json = serde_json::to_string(&current)
        .map_err(|error| Failure::Tool(format!("E_OUTPUT cannot encode report: {error}")))?;
    if let Some(path) = &common.out {
        fs::write(path, format!("{json}\n")).map_err(|error| {
            Failure::Tool(format!(
                "E_OUTPUT {} cannot write report: {error}. Check the directory exists and is writable.",
                path.display()
            ))
        })?;
    }
    let text = if common.json {
        format!("{json}\n")
    } else {
        current.plain(name)
    };
    io::stdout()
        .lock()
        .write_all(text.as_bytes())
        .map_err(|error| Failure::Tool(format!("E_OUTPUT cannot write stdout: {error}")))?;
    let holds = current.regressions.is_empty();
    if !holds {
        let mut err = io::stderr().lock();
        for regression in &current.regressions {
            let _ = writeln!(
                err,
                "E_REGRESSION {regression}. Find the cause, or refresh the baseline with --out when the change is intended."
            );
        }
    }
    Ok(holds)
}

/// Map outcomes to the tooling exit contract.
fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(error) => {
            let _ = error.print();
            return if error.use_stderr() {
                ExitCode::from(2)
            } else {
                ExitCode::SUCCESS
            };
        }
    };
    match execute(&cli.command) {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(2),
        Err(Failure::Caller(message)) => {
            let _ = writeln!(io::stderr().lock(), "{message}");
            ExitCode::from(2)
        }
        Err(Failure::Tool(message)) => {
            let _ = writeln!(io::stderr().lock(), "{message}");
            ExitCode::FAILURE
        }
    }
}
