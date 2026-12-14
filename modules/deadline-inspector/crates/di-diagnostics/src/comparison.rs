//! Compare observed application deadline measurements from two runs.
//!
//! Each file must declare one consistent relative deadline through
//! finished_ns - planned_ns - deadline_lateness_ns. Comparing runs does not
//! imply that their monotonic clocks are synchronized with kernel trace ticks.

use crate::{summarize, DeadlineSummary};
use di_model::DeadlineSample;

/// Observational difference between two application deadline datasets.
#[derive(Clone, Debug)]
pub struct DeadlineComparison {
    pub baseline: DeadlineSummary,
    pub degraded: DeadlineSummary,
    pub declared_deadline_ns: i128,
    pub miss_rate_delta_pp: f64,
    pub mean_execution_delta_ms: f64,
    pub p95_execution_delta_ms: f64,
    pub mean_start_lag_delta_ms: f64,
}

/// All rows in a single run must agree on the declared relative deadline.
pub fn declared_deadline_ns(samples: &[DeadlineSample]) -> Result<i128, String> {
    let first = samples
        .first()
        .ok_or_else(|| "measurement set is empty".to_owned())?;
    let expected = i128::from(first.finished_ns)
        - i128::from(first.planned_ns)
        - i128::from(first.deadline_lateness_ns);
    if expected <= 0 {
        return Err(format!(
            "invalid non-positive relative deadline: {expected} ns"
        ));
    }

    for sample in samples.iter().skip(1) {
        let inferred = i128::from(sample.finished_ns)
            - i128::from(sample.planned_ns)
            - i128::from(sample.deadline_lateness_ns);
        if inferred != expected {
            return Err(format!(
                "cycle {} has deadline {} ns; expected {} ns",
                sample.cycle, inferred, expected
            ));
        }
    }

    Ok(expected)
}

pub fn compare_deadlines(
    baseline: &[DeadlineSample],
    degraded: &[DeadlineSample],
) -> Result<DeadlineComparison, String> {
    let baseline_deadline = declared_deadline_ns(baseline)?;
    let degraded_deadline = declared_deadline_ns(degraded)?;
    if baseline_deadline != degraded_deadline {
        return Err(format!(
            "incompatible declared deadlines: baseline {} ns, degraded {} ns",
            baseline_deadline, degraded_deadline
        ));
    }

    let baseline = summarize(baseline).ok_or("no baseline samples")?;
    let degraded = summarize(degraded).ok_or("no degraded samples")?;
    let miss_rate_baseline = baseline.misses as f64 / baseline.samples as f64;
    let miss_rate_degraded = degraded.misses as f64 / degraded.samples as f64;

    Ok(DeadlineComparison {
        declared_deadline_ns: baseline_deadline,
        miss_rate_delta_pp: (miss_rate_degraded - miss_rate_baseline) * 100.0,
        mean_execution_delta_ms: (degraded.execution.mean_ns - baseline.execution.mean_ns) / 1e6,
        p95_execution_delta_ms: (degraded.execution.p95_ns - baseline.execution.p95_ns) as f64
            / 1e6,
        mean_start_lag_delta_ms: (degraded.start_lag.mean_ns - baseline.start_lag.mean_ns) / 1e6,
        baseline,
        degraded,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_deadline_csv;

    const HEADER: &str = "cycle,planned_ns,started_ns,finished_ns,start_lag_ns,execution_ns,deadline_lateness_ns,missed\n";
    const BASE: &str = "1,10000000,10800000,11300000,800000,500000,-700000,0\n2,20000000,20800000,21300000,800000,500000,-700000,0\n";
    const DEGRADED: &str = "1,10000000,10800000,14300000,800000,3500000,2300000,1\n2,20000000,20800000,24300000,800000,3500000,2300000,1\n";

    fn samples(rows: &str) -> Vec<DeadlineSample> {
        parse_deadline_csv(format!("{HEADER}{rows}").as_bytes())
            .unwrap()
            .unwrap()
    }

    #[test]
    fn compares_controlled_delay_with_same_deadline() {
        let result = compare_deadlines(&samples(BASE), &samples(DEGRADED)).unwrap();
        assert_eq!(result.baseline.misses, 0);
        assert_eq!(result.degraded.misses, 2);
        assert_eq!(result.declared_deadline_ns, 2_000_000);
        assert_eq!(result.miss_rate_delta_pp, 100.0);
        assert_eq!(result.mean_execution_delta_ms, 3.0);
        assert_eq!(result.p95_execution_delta_ms, 3.0);
    }

    #[test]
    fn rejects_mixed_deadlines_in_one_file() {
        let malformed = BASE.replace("-700000,0\n2,", "-600000,0\n2,");
        assert!(compare_deadlines(&samples(&malformed), &samples(DEGRADED))
            .unwrap_err()
            .contains("deadline"));
    }

    #[test]
    fn rejects_different_deadline_across_runs() {
        let degraded = DEGRADED.replace("2300000,1", "2800000,1");
        assert!(compare_deadlines(&samples(BASE), &samples(&degraded)).is_err());
    }
}
