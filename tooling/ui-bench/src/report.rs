//! The measurement report, its regression gate and its plain rendering.
//! spec: docs/tooling/ui-bench.tool.md#output
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;

/// Report schema version.
pub(crate) const VERSION: u32 = 1;

/// What a report's latency measures. Reports of different kinds never compare.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Measure {
    /// Input proposal, model update, viewport reconcile and part projection, headless.
    /// No renderer, compositor or display is involved.
    ReducerLatency,
    /// Observed time from input receipt to the presentation of its frame.
    InputToPresent,
}

impl Measure {
    /// Stable wording for plain output.
    const fn label(self) -> &'static str {
        match self {
            Self::ReducerLatency => "reducer-latency input_to_frame=unmeasured",
            Self::InputToPresent => "input-to-present",
        }
    }
}

/// One measurement. Keys are stable; absent figures are `null`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Report {
    /// Schema version, currently 1.
    pub(crate) version: u32,
    /// What `p50_ns`, `p95_ns` and `max_ns` measure.
    pub(crate) measure: Measure,
    /// Provenance: `headless` or the capture's `source` and `captured` date.
    pub(crate) source: String,
    /// Timed inputs.
    pub(crate) samples: u64,
    /// Median latency.
    pub(crate) p50_ns: u64,
    /// 95th percentile latency.
    pub(crate) p95_ns: u64,
    /// Slowest sample.
    pub(crate) max_ns: u64,
    /// Accepted focus moves (headless) or inputs carrying a render counter (capture).
    pub(crate) focus_moves: u64,
    /// Items re-rendered by those inputs, or `null` when the capture has no counter.
    pub(crate) focus_rerenders: Option<u64>,
    /// Presented frames, or `null` when nothing was presented.
    pub(crate) frames: Option<u64>,
    /// Refresh periods skipped between frames, or `null` without frames.
    pub(crate) missed_refresh: Option<u64>,
    /// Viewport scrolls (headless only).
    pub(crate) scrolls: Option<u64>,
    /// Items newly mounted by scrolling (headless only).
    pub(crate) mounted: Option<u64>,
    /// Gate findings against the baseline and budget; empty when the gate holds.
    #[serde(default)]
    pub(crate) regressions: Vec<String>,
}

/// Limits a report is gated against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Gate {
    /// Allowed p95 growth over the baseline, in percent.
    pub(crate) p95_regression_percent: u32,
    /// Absolute p95 ceiling, when set.
    pub(crate) budget_p95_ns: Option<u64>,
}

/// Why two reports cannot be compared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Incomparable {
    /// The reports measure different things.
    Measure {
        /// The baseline's measure.
        baseline: Measure,
        /// The current measure.
        current: Measure,
    },
    /// Headless reports of different workloads; their counters differ by construction.
    Workload {
        /// The baseline's source.
        baseline: String,
        /// The current source.
        current: String,
    },
}

/// `numerator / denominator` exceeds `base_numerator / base_denominator`, without division.
fn rate_exceeds(
    numerator: u64,
    denominator: u64,
    base_numerator: u64,
    base_denominator: u64,
) -> bool {
    u128::from(numerator).saturating_mul(u128::from(base_denominator))
        > u128::from(base_numerator).saturating_mul(u128::from(denominator))
}

impl Report {
    /// Record every regression against `gate` and an optional same-measure `baseline`.
    ///
    /// # Errors
    ///
    /// Returns [`Incomparable`] when the baseline measures something else, so reducer
    /// latency is never compared with, or reported as, input-to-present latency, or when
    /// a headless baseline ran a different workload.
    pub(crate) fn gate(&mut self, gate: Gate, baseline: Option<&Self>) -> Result<(), Incomparable> {
        if let Some(budget) = gate.budget_p95_ns.filter(|&budget| self.p95_ns > budget) {
            self.regressions
                .push(format!("p95_ns={} budget_p95_ns={budget}", self.p95_ns));
        }
        let Some(base) = baseline else {
            return Ok(());
        };
        if base.measure != self.measure {
            return Err(Incomparable::Measure {
                baseline: base.measure,
                current: self.measure,
            });
        }
        if self.measure == Measure::ReducerLatency && base.source != self.source {
            return Err(Incomparable::Workload {
                baseline: base.source.clone(),
                current: self.source.clone(),
            });
        }
        let allowed = u128::from(base.p95_ns)
            .saturating_mul(u128::from(gate.p95_regression_percent).saturating_add(100))
            / 100;
        if u128::from(self.p95_ns) > allowed {
            self.regressions.push(format!(
                "p95_ns={} baseline_p95_ns={} allowed_percent={}",
                self.p95_ns, base.p95_ns, gate.p95_regression_percent
            ));
        }
        if let (Some(missed), Some(frames), Some(base_missed), Some(base_frames)) = (
            self.missed_refresh,
            self.frames,
            base.missed_refresh,
            base.frames,
        ) && rate_exceeds(missed, frames, base_missed, base_frames)
        {
            self.regressions.push(format!(
                "missed_refresh={missed}/{frames} baseline_missed_refresh={base_missed}/{base_frames}"
            ));
        }
        if let (Some(renders), Some(base_renders)) = (self.focus_rerenders, base.focus_rerenders)
            && rate_exceeds(renders, self.focus_moves, base_renders, base.focus_moves)
        {
            self.regressions.push(format!(
                "focus_rerenders={renders}/{} baseline_focus_rerenders={base_renders}/{}",
                self.focus_moves, base.focus_moves
            ));
        }
        Ok(())
    }

    /// Plain output: one verdict line, then one line per regression.
    pub(crate) fn plain(&self, command: &str) -> String {
        /// Render an optional figure.
        fn figure(value: Option<u64>) -> String {
            value.map_or_else(|| "n/a".to_owned(), |value| value.to_string())
        }
        let verdict = if self.regressions.is_empty() {
            "ok"
        } else {
            "regressed"
        };
        let mut out = format!(
            "ui-bench {command} {verdict} measure={} samples={} p50_ns={} p95_ns={} max_ns={} focus_moves={} focus_rerenders={} frames={} missed_refresh={} scrolls={} mounted={} regressions={}\n",
            self.measure.label(),
            self.samples,
            self.p50_ns,
            self.p95_ns,
            self.max_ns,
            self.focus_moves,
            figure(self.focus_rerenders),
            figure(self.frames),
            figure(self.missed_refresh),
            figure(self.scrolls),
            figure(self.mounted),
            self.regressions.len(),
        );
        for regression in &self.regressions {
            let _ = writeln!(out, "regression {regression}");
        }
        out
    }
}

#[cfg(test)]
mod tests {
    //! Gate contract. spec: docs/tooling/ui-bench.tool.md#commands
    use super::{Gate, Incomparable, Measure, Report, VERSION};

    /// A capture report with the given figures.
    fn capture(p95_ns: u64, missed: u64, renders: u64) -> Report {
        Report {
            version: VERSION,
            measure: Measure::InputToPresent,
            source: "fixture".to_owned(),
            samples: 10,
            p50_ns: 1,
            p95_ns,
            max_ns: p95_ns,
            focus_moves: 10,
            focus_rerenders: Some(renders),
            frames: Some(100),
            missed_refresh: Some(missed),
            scrolls: None,
            mounted: None,
            regressions: Vec::new(),
        }
    }

    /// Default gate with a ten per cent allowance.
    const GATE: Gate = Gate {
        p95_regression_percent: 10,
        budget_p95_ns: None,
    };

    /// Growth within the allowance passes; each regressed figure is reported once.
    #[test]
    fn gates_p95_missed_refresh_and_rerenders() {
        let base = capture(1_000, 2, 20);
        let mut within = capture(1_100, 2, 20);
        assert_eq!(within.gate(GATE, Some(&base)), Ok(()));
        assert_eq!(within.regressions, Vec::<String>::new());
        let mut worse = capture(1_101, 3, 21);
        assert_eq!(worse.gate(GATE, Some(&base)), Ok(()));
        assert_eq!(
            worse.regressions,
            [
                "p95_ns=1101 baseline_p95_ns=1000 allowed_percent=10",
                "missed_refresh=3/100 baseline_missed_refresh=2/100",
                "focus_rerenders=21/10 baseline_focus_rerenders=20/10",
            ]
        );
    }

    /// Reducer latency never compares with presented latency; a budget applies alone.
    #[test]
    fn refuses_mixed_measures_and_applies_budget() {
        let mut reducer = capture(5, 0, 0);
        reducer.measure = Measure::ReducerLatency;
        assert_eq!(
            reducer.gate(GATE, Some(&capture(5, 0, 0))),
            Err(Incomparable::Measure {
                baseline: Measure::InputToPresent,
                current: Measure::ReducerLatency
            })
        );
        let mut other = reducer.clone();
        other.source = "headless rows=3".to_owned();
        assert_eq!(
            reducer.gate(GATE, Some(&other)),
            Err(Incomparable::Workload {
                baseline: "headless rows=3".to_owned(),
                current: "fixture".to_owned()
            })
        );
        let mut slow = capture(9, 0, 0);
        let budget = Gate {
            budget_p95_ns: Some(8),
            ..GATE
        };
        assert_eq!(slow.gate(budget, None), Ok(()));
        assert_eq!(slow.regressions, ["p95_ns=9 budget_p95_ns=8"]);
        assert!(reducer.plain("run").contains("input_to_frame=unmeasured"));
    }
}
