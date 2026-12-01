//! Nearest-rank percentiles and refresh accounting over integer nanoseconds.
//! spec: docs/tooling/ui-bench.tool.md#output

/// Latency distribution of one measurement, in nanoseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Latency {
    /// Median.
    pub(crate) p50: u64,
    /// 95th percentile.
    pub(crate) p95: u64,
    /// Slowest sample.
    pub(crate) max: u64,
}

/// Summarise samples with the nearest-rank method. Returns `None` for no samples.
pub(crate) fn latency(mut samples: Vec<u64>) -> Option<Latency> {
    samples.sort_unstable();
    Some(Latency {
        p50: nearest_rank(&samples, 50)?,
        p95: nearest_rank(&samples, 95)?,
        max: *samples.last()?,
    })
}

/// The smallest sample at or above `percent` of the sorted samples.
fn nearest_rank(sorted: &[u64], percent: usize) -> Option<u64> {
    let rank = sorted.len().checked_mul(percent)?.div_ceil(100);
    sorted.get(rank.checked_sub(1)?).copied()
}

/// Refresh periods skipped between consecutive presented frames.
///
/// An interval counts as `round(interval / period) - 1` missed refreshes. Rounding absorbs
/// vsync jitter below half a period; this threshold is the tool's choice, not a platform
/// definition. Returns `None` when `frames` is not strictly increasing.
pub(crate) fn missed_refreshes(frames: &[u64], refresh_hz: u32) -> Option<u64> {
    let period = 1_000_000_000_u64.checked_div(u64::from(refresh_hz))?;
    let half = period / 2;
    frames.windows(2).try_fold(0_u64, |missed, pair| {
        let &[start, end] = pair else {
            return None;
        };
        let interval = end.checked_sub(start).filter(|&gap| gap > 0)?;
        let periods = interval.checked_add(half)?.checked_div(period)?;
        missed.checked_add(periods.saturating_sub(1))
    })
}

#[cfg(test)]
mod tests {
    //! Percentile and refresh arithmetic. spec: docs/tooling/ui-bench.tool.md#output
    use super::{Latency, latency, missed_refreshes};

    /// Nearest rank on 1..=20 picks the 10th and 19th values.
    #[test]
    fn nearest_rank_percentiles() {
        assert_eq!(
            latency((1..=20).rev().collect()),
            Some(Latency {
                p50: 10,
                p95: 19,
                max: 20
            })
        );
        assert_eq!(
            latency(vec![7]),
            Some(Latency {
                p50: 7,
                p95: 7,
                max: 7
            })
        );
        assert_eq!(latency(Vec::new()), None);
    }

    /// At 60 Hz, a 33.4 ms gap skips one refresh, a 24 ms gap rounds to one period and
    /// misses none, and a non-increasing timestamp is rejected.
    #[test]
    fn refresh_accounting() {
        let period = 16_666_666;
        assert_eq!(missed_refreshes(&[0, period, 3 * period + 1], 60), Some(1));
        assert_eq!(missed_refreshes(&[0, 24_000_000], 60), Some(0));
        assert_eq!(missed_refreshes(&[0, 50_000_000, 66_666_666], 60), Some(2));
        assert_eq!(missed_refreshes(&[5, 5], 60), None);
        assert_eq!(missed_refreshes(&[], 60), Some(0));
        assert_eq!(missed_refreshes(&[0, 1], 0), None);
    }
}
