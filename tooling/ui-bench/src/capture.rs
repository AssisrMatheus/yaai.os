//! Summarise observed presentation timestamps and render counters from a renderer capture.
//! spec: docs/tooling/ui-bench.tool.md#options
use crate::report::{Measure, Report, VERSION};
use crate::stats;
use serde::Deserialize;

/// Capture schema version.
const CAPTURE_VERSION: u32 = 1;

/// A capture written by a renderer adapter or an external trace converter.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Capture {
    /// Schema version, currently 1.
    version: u32,
    /// Renderer, device and build that produced the timestamps.
    source: String,
    /// Capture date, `YYYY-MM-DD`.
    captured: String,
    /// Display refresh rate during the capture.
    refresh_hz: u32,
    /// Remote inputs and the presentation of the frame that showed each.
    inputs: Vec<Event>,
    /// Presentation timestamps of every frame during the run, in nanoseconds.
    #[serde(default)]
    frames: Vec<u64>,
}

/// One input as observed by the renderer.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Event {
    /// When the platform delivered the input, in nanoseconds.
    received_ns: u64,
    /// When the frame reflecting it was presented, in nanoseconds.
    presented_ns: u64,
    /// Items the renderer re-rendered for this input, when counted.
    #[serde(default)]
    focus_renders: Option<u64>,
}

/// A capture that cannot be summarised, with the field to fix.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Invalid(pub(crate) String);

/// Validate a capture and summarise it as an input-to-present report.
///
/// # Errors
///
/// Returns [`Invalid`] naming the field when the version, provenance, refresh rate or any
/// timestamp is unusable.
pub(crate) fn report(capture: &Capture) -> Result<Report, Invalid> {
    let fail = |message: &str| Err(Invalid(message.to_owned()));
    if capture.version != CAPTURE_VERSION {
        return fail("version: use 1");
    }
    if capture.source.trim().is_empty() {
        return fail("source: name the renderer, device and build");
    }
    if !is_date(&capture.captured) {
        return fail("captured: use YYYY-MM-DD");
    }
    let mut samples = Vec::with_capacity(capture.inputs.len());
    let (mut counted, mut renders) = (0_u64, 0_u64);
    for (index, event) in capture.inputs.iter().enumerate() {
        let Some(latency) = event.presented_ns.checked_sub(event.received_ns) else {
            return Err(Invalid(format!(
                "inputs[{index}]: presented_ns precedes received_ns"
            )));
        };
        samples.push(latency);
        if let Some(count) = event.focus_renders {
            counted = counted.saturating_add(1);
            renders = renders.saturating_add(count);
        }
    }
    let Some(missed) = stats::missed_refreshes(&capture.frames, capture.refresh_hz) else {
        return fail("frames: use strictly increasing timestamps and a positive refresh_hz");
    };
    let frames = u64::try_from(capture.frames.len()).unwrap_or(u64::MAX);
    let samples_len = u64::try_from(samples.len()).unwrap_or(u64::MAX);
    let Some(latency) = stats::latency(samples) else {
        return fail("inputs: record at least one input");
    };
    Ok(Report {
        version: VERSION,
        measure: Measure::InputToPresent,
        source: format!("{} captured={}", capture.source.trim(), capture.captured),
        samples: samples_len,
        p50_ns: latency.p50,
        p95_ns: latency.p95,
        max_ns: latency.max,
        focus_moves: counted,
        focus_rerenders: (counted > 0).then_some(renders),
        frames: (frames > 0).then_some(frames),
        missed_refresh: (frames > 0).then_some(missed),
        scrolls: None,
        mounted: None,
        regressions: Vec::new(),
    })
}

/// `YYYY-MM-DD` shape check; the calendar itself is the producer's concern.
fn is_date(text: &str) -> bool {
    text.len() == 10
        && text.char_indices().all(|(index, character)| {
            if index == 4 || index == 7 {
                character == '-'
            } else {
                character.is_ascii_digit()
            }
        })
}

#[cfg(test)]
mod tests {
    //! Capture validation. spec: docs/tooling/ui-bench.tool.md#options
    use super::{Capture, Invalid, Report, report};

    /// Parse and summarise a capture literal; a parse failure is reported as invalid.
    fn summarise(json: &str) -> Result<Report, Invalid> {
        let capture: Capture =
            serde_json::from_str(json).map_err(|error| Invalid(error.to_string()))?;
        report(&capture)
    }

    /// Latency, render counters and frames come from the capture; provenance is kept.
    #[test]
    fn summarises_observed_figures() {
        let summary = summarise(
            r#"{"version":1,"source":"probe","captured":"2026-12-01","refresh_hz":60,
            "inputs":[{"received_ns":0,"presented_ns":20},{"received_ns":5,"presented_ns":15,"focus_renders":2}],
            "frames":[0,16666666,50000000]}"#,
        )
        .map(|summary| {
            (
                (summary.p50_ns, summary.p95_ns),
                (summary.focus_moves, summary.focus_rerenders),
                (summary.frames, summary.missed_refresh),
                summary.source,
            )
        });
        assert_eq!(
            summary,
            Ok((
                (10, 20),
                (1, Some(2)),
                (Some(3), Some(1)),
                "probe captured=2026-12-01".to_owned()
            ))
        );
    }

    /// Without counters or frames, those figures are absent rather than zero.
    #[test]
    fn absent_counters_stay_absent() {
        let summary = summarise(
            r#"{"version":1,"source":"probe","captured":"2026-12-01","refresh_hz":60,
            "inputs":[{"received_ns":1,"presented_ns":2}]}"#,
        );
        assert_eq!(
            summary.map(|summary| (summary.focus_rerenders, summary.missed_refresh)),
            Ok((None, None))
        );
    }

    /// Each unusable field is named.
    #[test]
    fn names_the_invalid_field() {
        assert_eq!(
            summarise(
                r#"{"version":1,"source":"probe","captured":"2026-12-01","refresh_hz":60,
                "inputs":[{"received_ns":9,"presented_ns":2}]}"#
            )
            .err(),
            Some(Invalid(
                "inputs[0]: presented_ns precedes received_ns".to_owned()
            ))
        );
        assert_eq!(
            summarise(
                r#"{"version":1,"source":"probe","captured":"Dec 1","refresh_hz":60,"inputs":[]}"#
            )
            .err(),
            Some(Invalid("captured: use YYYY-MM-DD".to_owned()))
        );
        assert_eq!(
            summarise(
                r#"{"version":1,"source":" ","captured":"2026-12-01","refresh_hz":60,"inputs":[]}"#
            )
            .err(),
            Some(Invalid(
                "source: name the renderer, device and build".to_owned()
            ))
        );
    }
}
