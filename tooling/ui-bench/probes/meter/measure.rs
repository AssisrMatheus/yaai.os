//! Measure real D-pad-to-pixel responses on a private, fixed-refresh Wayland compositor.
//! spec: docs/research/rendering-performance.md#linux-method
use anyhow::{Context as _, Result, ensure};
use fakeland::{
    CaptureOptions, CaptureTarget, Fakeland, LaunchSpec, OutputConfig, Session, WindowRef,
};
use fakeland_bench::{
    BenchRun,
    analyzers::FrameCost,
    presets::{self, PresetParams},
};
use fakeland_types::{Hz, Nanos};
use serde::Serialize;
use serde_json::{Value, json};
use std::{env, fs, io::Write as _, path::Path};

/// Refresh rate of the private output.
const HZ: f64 = 60.0;
/// A key is issued this long after vblank, leaving nearly one period for work.
const PHASE: &str = "2ms";
/// Number of samples per action and live element count.
const SAMPLES: usize = 108;
/// Allowed percentage of missed presentations.
const ALLOWED_MISSES_PERCENT: usize = 1;

/// An actual input and the compositor's modeled presentation timestamp.
#[derive(Debug, Copy, Clone, Serialize)]
struct Sample {
    /// Monotonic send time.
    received_ns: u64,
    /// Monotonic presentation time.
    presented_ns: u64,
    /// Position of this input within the display period.
    #[serde(skip)]
    phase: u64,
}
/// Collect one raw compositor report, retaining invalid attempts for inspection.
fn measure(
    session: &Session,
    key: &str,
    undo: &str,
    roi: Value,
    repeats: u32,
    iterations: u32,
) -> Result<BenchRun> {
    let params = PresetParams::new()
        .set("iterations", iterations)
        .set("warmup", 0)
        .set("key", key)
        .set("undo", undo)
        .set("roi", roi)
        .set("detector", "pixels")
        .set("phase", json!({"type":"fixed","offset":PHASE}))
        .set("quiet", "40ms")
        .set("repeats", repeats)
        .set("timeout", "500ms");
    let bench = presets::by_name("key-latency")
        .context("missing key-latency preset")?
        .bench(&params)?;
    Ok(bench.analyze(FrameCost::default()).blocking_run(session)?)
}

/// Extract the measured input-to-present samples. A timeout has no numeric latency and fails.
fn samples(run: &BenchRun) -> Result<Vec<Sample>> {
    let mut all = Vec::with_capacity(SAMPLES);
    for iteration in run.measured() {
        let input = iteration
            .input
            .as_ref()
            .context("missing iteration trace")?;
        for result in input.probes.iter().flat_map(|probe| &probe.results) {
            let received_ns = result.input_sent.context("missing input time")?.as_nanos();
            let presented_ns = result
                .presented
                .context("input timed out before presentation")?
                .as_nanos();
            ensure!(
                presented_ns >= received_ns && !result.timed_out,
                "invalid presentation"
            );
            all.push(Sample {
                received_ns,
                presented_ns,
                phase: u64::try_from(result.phase_in_frame.context("missing vblank phase")?.0)?,
            });
        }
    }
    ensure!(
        all.len() == SAMPLES,
        "expected {SAMPLES} measured inputs, got {}",
        all.len()
    );
    Ok(all)
}

/// Returns nearest-rank p95 in nanoseconds and the number of missed refreshes.
fn summary(samples: &[Sample]) -> Result<(u64, u64)> {
    const PERIOD_NS: u64 = 1_000_000_000 / 60;
    let mut misses = 0_u64;
    let mut latencies = Vec::with_capacity(samples.len());
    for sample in samples {
        let elapsed = sample
            .presented_ns
            .checked_sub(sample.received_ns)
            .context("input after presentation")?;
        latencies.push(elapsed);
        let span = elapsed
            .checked_add(sample.phase)
            .context("phase overflow")?;
        let rounded = span.checked_add(PERIOD_NS / 2).context("period overflow")? / PERIOD_NS;
        misses = misses.saturating_add(rounded.saturating_sub(1));
    }
    latencies.sort_unstable();
    let rank = latencies
        .len()
        .checked_mul(95)
        .context("rank overflow")?
        .div_ceil(100);
    let value = latencies
        .get(rank.saturating_sub(1))
        .context("no latency samples")?;
    Ok((*value, misses))
}

/// The focus detector covers both indicator positions; the scroll detector sees alternating rows.
fn focus_roi() -> Value {
    json!({"x":0,"y":0,"w":120,"h":40})
}

/// Ask for renderer statistics outside each timed sequence.
fn counters(session: &Session, app: &fakeland::App) -> Result<(usize, usize)> {
    let before = app.stdout();
    let _sent = session.blocking_key("Return")?;
    for _ in 0..400 {
        let log = app.stdout();
        if let Some(line) = log
            .strip_prefix(&before)
            .and_then(|new| new.lines().find_map(|s| s.strip_prefix("counts ")))
        {
            let (collection, indicator) =
                line.split_once(' ').context("malformed renderer counts")?;
            return Ok((collection.parse()?, indicator.parse()?));
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    anyhow::bail!("timed out requesting renderer counters")
}

/// Run a new private compositor and app instance for this mounted cell count.
fn run_width(binary: &Path, out: &Path, cells: u32, date: &str) -> Result<bool> {
    let session = Fakeland::builder()
        .output(OutputConfig::new("DP-1").mode(800, 480, Hz(HZ)))
        .start()?;
    let app = session
        .blocking_launch(LaunchSpec::new(binary.to_string_lossy()).args([cells.to_string()]))?;
    let window = app
        .blocking_wait_window(Nanos::from_secs(20))
        .with_context(|| app.stderr())?;
    let _settled = session.blocking_wait_settled(
        WindowRef::id(window.id),
        Nanos::from_millis(120),
        Nanos::from_secs(5),
    )?;
    let shot = session.blocking_screenshot(
        CaptureTarget::default(),
        CaptureOptions {
            include_cursor: false,
            max_dim: None,
        },
    )?;
    ensure!(
        shot.image.pixel(8, 8) == Some([0, 238, 34, 255]),
        "focus fixture failed its resting-pixel check"
    );
    // Prime both cached entities and transfer platform focus before measuring user actions.
    drop(measure(&session, "Right", "Left", focus_roi(), 2, 1)?);
    let mut passed = true;
    for (name, key, undo, roi) in [
        ("focus", "Right", "Left", focus_roi()),
        ("scroll", "Down", "Up", json!({"x":0,"y":50,"w":14,"h":200})),
    ] {
        for attempt in 1..=3 {
            let (old_collections, old_indicators) = counters(&session, &app)?;
            let run = measure(&session, key, undo, roi.clone(), 36, 3)?;
            let report = run.report_ref();
            let (new_collections, new_indicators) = counters(&session, &app)?;
            let collections = new_collections
                .checked_sub(old_collections)
                .context("collection counter reset")?;
            let indicators = new_indicators
                .checked_sub(old_indicators)
                .context("indicator counter reset")?;
            let file = out.join(format!("{cells}-{name}-{attempt}.json"));
            fs::write(file, serde_json::to_vec(report)?)?;
            if !report.validity.valid && attempt < 3 {
                continue;
            }
            let observations = samples(&run)?;
            let (p95_ns, misses) = summary(&observations)?;
            let valid = report.validity.valid;
            let gpu = serde_json::to_value(&report.environment)?
                .get("gpu")
                .and_then(Value::as_str)
                .unwrap_or("unspecified GPU")
                .to_owned();
            let source =
                format!("Fakeland 0.1.0 + GPUI 0.3.14, {gpu}, {name}, {cells} cells per row");
            let capture = json!({"version":1,"captured":date,"refresh_hz":60,"source":source,"inputs":observations});
            fs::write(
                out.join(format!("{cells}-{name}.capture.json")),
                serde_json::to_vec(&capture)?,
            )?;
            let local = if name == "focus" {
                collections == 0 && indicators > 0
            } else {
                indicators == 0 && collections > 0
            };
            let within = valid
                && local
                && p95_ns <= 1_000_000_000 / 60
                && misses.saturating_mul(100) <= u64::try_from(SAMPLES * ALLOWED_MISSES_PERCENT)?;
            writeln!(
                std::io::stdout().lock(),
                "cells_per_row={cells} action={name} samples={SAMPLES} presented_p95_ns={p95_ns} missed_refreshes={misses} collection_renders={collections} indicator_renders={indicators} valid={valid} within_target={within}"
            )?;
            passed &= within;
            break;
        }
    }
    session.blocking_shutdown()?;
    Ok(passed)
}

/// Accept a renderer executable, an output directory and one or more cell counts per row.
fn main() -> Result<std::process::ExitCode> {
    let mut args = env::args().skip(1);
    let binary = args.next().context("expected renderer binary")?;
    let dir = args.next().context("expected report directory")?;
    let date = args.next().context("expected capture date YYYY-MM-DD")?;
    let counts: Vec<u32> = args.map(|s| s.parse()).collect::<Result<_, _>>()?;
    ensure!(
        !counts.is_empty() && counts.iter().all(|v| (2..=1024).contains(v)),
        "choose cells per visible row between 2 and 1024"
    );
    fs::create_dir_all(&dir)?;
    let mut pass = true;
    for count in counts {
        pass &= run_width(Path::new(&binary), Path::new(&dir), count, &date)?;
    }
    Ok(if pass {
        std::process::ExitCode::SUCCESS
    } else {
        std::process::ExitCode::from(2)
    })
}

#[cfg(test)]
mod tests {
    use super::{Sample, summary};

    /// One response on the second vblank misses just one refresh and remains outside p95.
    #[test]
    fn counts_missed_refresh_separately_from_p95() {
        let on_time = Sample {
            received_ns: 2_000_000,
            presented_ns: 16_666_666,
            phase: 2_000_000,
        };
        let mut samples = vec![on_time; 19];
        samples.push(Sample {
            presented_ns: 33_333_332,
            ..on_time
        });
        assert_eq!(summary(&samples).ok(), Some((14_666_666, 1)));
    }
}
