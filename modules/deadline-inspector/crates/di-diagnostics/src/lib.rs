#![forbid(unsafe_code)]
//! Validates QNX application timing CSV before calculating any percentile.
//! Negative deadline lateness means early completion, not zero lateness.

pub mod comparison;

use di_model::DeadlineSample;
use std::fmt;
use std::io::{self, BufRead};

const HEADER: &str = "cycle,planned_ns,started_ns,finished_ns,start_lag_ns,execution_ns,deadline_lateness_ns,missed";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InvalidSample {
    pub line: usize,
    pub reason: String,
}

impl fmt::Display for InvalidSample {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.reason)
    }
}

impl std::error::Error for InvalidSample {}

#[derive(Clone, Copy, Debug)]
pub struct Distribution {
    pub min_ns: i64,
    pub p50_ns: i64,
    pub p95_ns: i64,
    pub p99_ns: i64,
    pub max_ns: i64,
    pub mean_ns: f64,
}

impl Distribution {
    fn calculate(values: impl Iterator<Item = i64>) -> Self {
        let mut sorted: Vec<i64> = values.collect();
        sorted.sort_unstable();
        let n = sorted.len();
        let percentile = |p: usize| {
            let index = (n * p).div_ceil(100).saturating_sub(1).min(n - 1);
            sorted[index]
        };
        let mean_ns = sorted.iter().map(|&value| value as f64).sum::<f64>() / n as f64;
        Self {
            min_ns: sorted[0],
            p50_ns: percentile(50),
            p95_ns: percentile(95),
            p99_ns: percentile(99),
            max_ns: sorted[n - 1],
            mean_ns,
        }
    }
}

#[derive(Clone, Debug)]
pub struct DeadlineSummary {
    pub samples: usize,
    pub misses: usize,
    pub start_lag: Distribution,
    pub execution: Distribution,
    pub worst_lateness_ns: i64,
    pub worst_cycle: u64,
    pub minimum_margin_ns: i128,
}

pub fn summarize(samples: &[DeadlineSample]) -> Option<DeadlineSummary> {
    let worst = samples.iter().max_by_key(|s| s.deadline_lateness_ns)?;
    Some(DeadlineSummary {
        samples: samples.len(),
        misses: samples.iter().filter(|s| s.missed).count(),
        start_lag: Distribution::calculate(samples.iter().map(|s| s.start_lag_ns)),
        execution: Distribution::calculate(samples.iter().map(|s| s.execution_ns)),
        worst_lateness_ns: worst.deadline_lateness_ns,
        worst_cycle: worst.cycle,
        minimum_margin_ns: worst.margin_ns(),
    })
}

/// Reads the CSV format produced by qnx/deadline-probe.
/// Returns a distinct error for invalid measurements versus read failures.
pub fn parse_deadline_csv<R: BufRead>(
    reader: R,
) -> io::Result<Result<Vec<DeadlineSample>, InvalidSample>> {
    let mut samples = Vec::<DeadlineSample>::new();
    let mut has_header = false;

    for (index, line) in reader.lines().enumerate() {
        let line = line?;
        let line_number = index + 1;
        let fields = line.trim();
        if fields.is_empty() {
            continue;
        }
        if !has_header {
            if fields.trim_start_matches('\u{feff}') != HEADER {
                return Ok(Err(InvalidSample {
                    line: line_number,
                    reason: "unexpected CSV header".to_string(),
                }));
            }
            has_header = true;
            continue;
        }
        let values: Vec<&str> = fields.split(',').collect();
        if values.len() != 8 {
            return Ok(Err(InvalidSample {
                line: line_number,
                reason: "expected eight CSV columns".to_string(),
            }));
        }
        let numbers = match values[..7]
            .iter()
            .map(|value| value.parse::<i64>())
            .collect::<Result<Vec<_>, _>>()
        {
            Ok(numbers) => numbers,
            Err(_) => {
                return Ok(Err(InvalidSample {
                    line: line_number,
                    reason: "non-integer measurement".to_string(),
                }));
            }
        };
        let cycle = match u64::try_from(numbers[0]) {
            Ok(value) if value > 0 => value,
            _ => {
                return Ok(Err(InvalidSample {
                    line: line_number,
                    reason: "invalid cycle number".to_string(),
                }));
            }
        };
        if samples.last().is_some_and(|previous| cycle <= previous.cycle) {
            return Ok(Err(InvalidSample {
                line: line_number,
                reason: "cycle numbers must increase".to_string(),
            }));
        }

        let lag = i128::from(numbers[2]) - i128::from(numbers[1]);
        let execution = i128::from(numbers[3]) - i128::from(numbers[2]);
        if execution < 0
            || lag != i128::from(numbers[4])
            || execution != i128::from(numbers[5])
        {
            return Ok(Err(InvalidSample {
                line: line_number,
                reason: "timestamps and durations disagree".to_string(),
            }));
        }
        let missed = match values[7] {
            "0" => false,
            "1" => true,
            _ => {
                return Ok(Err(InvalidSample {
                    line: line_number,
                    reason: "missed flag must be 0 or 1".to_string(),
                }));
            }
        };
        if missed != (numbers[6] > 0) {
            return Ok(Err(InvalidSample {
                line: line_number,
                reason: "missed flag disagrees with lateness".to_string(),
            }));
        }
        samples.push(DeadlineSample {
            cycle,
            planned_ns: numbers[1],
            started_ns: numbers[2],
            finished_ns: numbers[3],
            start_lag_ns: numbers[4],
            execution_ns: numbers[5],
            deadline_lateness_ns: numbers[6],
            missed,
        });
    }
    if !has_header || samples.is_empty() {
        return Ok(Err(InvalidSample {
            line: 1,
            reason: "CSV has no usable measurements".to_string(),
        }));
    }
    Ok(Ok(samples))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_recorded_qnx_probe_fixture() {
        let csv = include_str!("../../../examples/deadline-probe.csv");
        let samples = parse_deadline_csv(csv.as_bytes()).unwrap().unwrap();
        let stats = summarize(&samples).unwrap();
        assert_eq!(stats.samples, 100);
        assert_eq!(stats.misses, 0);
        assert!(stats.start_lag.max_ns > 0);
        assert!(stats.minimum_margin_ns > 0);
    }

    #[test]
    fn detects_inconsistent_timestamps() {
        let input = format!(
            "{}\n1,100,110,120,7,10,-5,0\n",
            HEADER
        );
        assert!(parse_deadline_csv(input.as_bytes()).unwrap().is_err());
    }

    #[test]
    fn signed_negative_lateness_is_not_a_miss() {
        let input = format!(
            "{}\n1,100,110,120,10,10,-30,0\n",
            HEADER
        );
        let samples = parse_deadline_csv(input.as_bytes()).unwrap().unwrap();
        let stats = summarize(&samples).unwrap();
        assert_eq!(stats.minimum_margin_ns, 30);
        assert_eq!(stats.misses, 0);
    }
}
