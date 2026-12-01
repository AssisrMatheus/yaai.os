//! Correlate input, changed pixels and the exact commit observed on a private output.
//! spec: docs/tooling/ui-bench.tool.md#commands
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::io::{self, BufRead};

/// Latch offset fixed by the private session's configuration.
const LATCH_NS: u64 = 1_000_000;

/// Only the fields used for the input-to-presentation join from a Fakeland JSONL record.
#[derive(Debug, Deserialize)]
struct Event {
    /// Monotonic recording timestamp.
    t: u64,
    /// Typed compositor event payload.
    #[serde(flatten)]
    kind: Kind,
}

/// Events establishing causality and simulation refreshes.
#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Kind {
    /// The compositor delivered input to the client socket.
    InputSent {
        /// Input identity.
        id: u64,
    },
    /// The pixel detector tracked this input.
    ProbeInput {
        /// Detector identity.
        probe: u64,
        /// Input identity.
        input: u64,
    },
    /// The detector found a different set of pixels in this commit.
    ProbeDetected {
        /// Detector identity.
        probe: u64,
        /// Changed commit identity.
        commit: u64,
        /// Which detector accepted this commit.
        detector: String,
    },
    /// A detector saw no matching pixels before its deadline.
    ProbeTimedOut {},
    /// Compositor presented the commit on the output at the given time.
    Presented {
        /// Presented commit.
        commit: u64,
        /// Simulated output time.
        time: u64,
    },
    /// One simulated display refresh.
    Vblank {
        /// Time on the simulated display's clock grid.
        ideal: u64,
    },
    /// An unrelated compositor event.
    #[serde(other)]
    Other,
}

/// An observed input and its visible response, compatible with the capture consumer.
#[derive(Debug, Clone, Copy, Serialize)]
pub(super) struct Input {
    /// Time the compositor flushed the client's input.
    pub(super) received_ns: u64,
    /// Time the changed commit was presented.
    pub(super) presented_ns: u64,
}

/// Per-phase metrics from a compositor trace.
#[derive(Debug)]
pub(super) struct Measured {
    /// Inputs including their matched observable response.
    pub(super) inputs: Vec<Input>,
    /// 95th-percentile latency in nanoseconds, nearest rank.
    pub(super) p95_ns: u64,
    /// All observed refreshes between dispatch and presentation, including ineligible latches.
    pub(super) crossed: usize,
    /// Refresh opportunities whose latch was still open at dispatch.
    pub(super) missed: usize,
}

/// A corrupt or incomplete trace must never produce a valid budget.
fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

/// Check the producer's JSONL version before accepting its events.
fn validate_header(line: Option<String>) -> io::Result<()> {
    let line = line.ok_or_else(|| invalid("empty trace"))?;
    let header: serde_json::Value = serde_json::from_str(&line)?;
    if header
        .get("format_version")
        .and_then(serde_json::Value::as_u64)
        != Some(1)
    {
        return Err(invalid("expected Fakeland trace version 1"));
    }
    Ok(())
}

/// Follow per-probe identities through to a presented commit. Exclude deliberately idle intervals.
pub(super) fn measure(reader: impl BufRead, samples: usize) -> io::Result<Measured> {
    let mut sent = BTreeMap::new();
    let mut probes = BTreeMap::new();
    let mut detected = BTreeMap::new();
    let mut presented = BTreeMap::new();
    let mut refreshes = Vec::new();
    let mut lines = reader.lines();
    validate_header(lines.next().transpose()?)?;
    for line in lines {
        let event: Event = serde_json::from_str(&line?)?;
        match event.kind {
            Kind::InputSent { id } => {
                let _ = sent.insert(id, event.t);
            }
            Kind::ProbeInput { probe, input } => {
                let _ = probes.insert(probe, input);
            }
            Kind::ProbeDetected {
                probe,
                commit,
                detector,
            } => {
                if detector != "pixels_changed" {
                    return Err(invalid("expected pixel detector"));
                }
                let _ = detected.insert(probe, commit);
            }
            Kind::ProbeTimedOut {} => {
                return Err(invalid("input timed out waiting for a pixel change"));
            }
            Kind::Presented { commit, time } => {
                let _ = presented.insert(commit, time);
            }
            Kind::Vblank { ideal } => refreshes.push(ideal),
            Kind::Other => {}
        }
    }
    if probes.len() != samples || detected.len() != samples || samples == 0 {
        return Err(invalid("incomplete probe stream"));
    }
    if refreshes.is_empty()
        || refreshes
            .windows(2)
            .any(|pair| !pair.is_sorted() || pair.first() == pair.last())
    {
        return Err(invalid(
            "missing or non-increasing compositor refresh times",
        ));
    }
    let mut inputs = Vec::with_capacity(samples);
    let mut latencies = Vec::with_capacity(samples);
    let mut missed = 0_usize;
    let mut crossed = 0_usize;
    for (probe, input) in &probes {
        let received_ns = *sent
            .get(input)
            .ok_or_else(|| invalid("missing input dispatch"))?;
        let presented_ns = *detected
            .get(probe)
            .and_then(|commit| presented.get(commit))
            .ok_or_else(|| invalid("changed commit was never presented"))?;
        if refreshes.binary_search(&presented_ns).is_err() {
            return Err(invalid("presentation has no matching output refresh"));
        }
        let latency = presented_ns
            .checked_sub(received_ns)
            .ok_or_else(|| invalid("presentation precedes input"))?;
        for &time in refreshes
            .iter()
            .filter(|&&time| time > received_ns && time < presented_ns)
        {
            crossed = crossed.saturating_add(1);
            if time.saturating_sub(LATCH_NS) >= received_ns {
                missed = missed.saturating_add(1);
            }
        }
        inputs.push(Input {
            received_ns,
            presented_ns,
        });
        latencies.push(latency);
    }
    latencies.sort_unstable();
    let rank = samples.saturating_sub(samples / 20).saturating_sub(1);
    let p95_ns = *latencies
        .get(rank)
        .ok_or_else(|| invalid("missing latency samples"))?;
    Ok(Measured {
        inputs,
        p95_ns,
        crossed,
        missed,
    })
}

#[cfg(test)]
mod tests {
    //! Check the join against short hand-constructed trace records, independent of a GPU.
    use super::measure;
    use std::io::Cursor;

    /// Idle refreshes outside the outstanding request and unrelated commits are excluded.
    #[test]
    fn counts_only_refreshes_between_dispatch_and_the_matching_visible_commit() {
        let input = concat!(
            "{\"format_version\":1}\n",
            "{\"t\":10000000,\"type\":\"vblank\",\"ideal\":10000000}\n",
            "{\"t\":12000000,\"type\":\"input_sent\",\"id\":7}\n",
            "{\"t\":13000000,\"type\":\"probe_input\",\"probe\":3,\"input\":7}\n",
            "{\"t\":20000000,\"type\":\"vblank\",\"ideal\":20000000}\n",
            "{\"t\":21000000,\"type\":\"presented\",\"commit\":90,\"time\":20000000}\n",
            "{\"t\":23000000,\"type\":\"probe_detected\",\"probe\":3,\"commit\":91,\"detector\":\"pixels_changed\"}\n",
            "{\"t\":31000000,\"type\":\"vblank\",\"ideal\":30000000}\n",
            "{\"t\":31000000,\"type\":\"presented\",\"commit\":91,\"time\":30000000}\n",
            "{\"t\":40000000,\"type\":\"vblank\",\"ideal\":40000000}\n"
        );
        let measured = measure(Cursor::new(input), 1).unwrap();
        assert_eq!(measured.missed, 1);
        assert_eq!(measured.crossed, 1);
        assert_eq!(measured.p95_ns, 18_000_000);
        let after_latch = input
            .replace("12000000", "19500000")
            .replace("13000000", "19500001");
        let measured = measure(Cursor::new(after_latch), 1).unwrap();
        assert_eq!((measured.crossed, measured.missed), (1, 0));
        assert_eq!(measured.p95_ns, 10_500_000);
    }

    /// No-response detection never becomes a zero-latency sample.
    #[test]
    fn rejects_an_input_that_never_changes_pixels() {
        let input = "{\"format_version\":1}\n{\"t\":20,\"type\":\"probe_timed_out\",\"probe\":3}\n";
        assert!(measure(Cursor::new(input), 1).is_err());
    }
}
