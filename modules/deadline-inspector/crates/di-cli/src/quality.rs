//! Trace quality is an *observation of defects*, not a certificate that a
//! kernel capture includes every event at either end of recording.
use di_correlator::ipc::reconstruct_ipc;
use di_model::TraceEvent;
use di_trace_adapter::TraceParse;
use serde::Serialize;
use std::error::Error;
use std::fs::File;
use std::io::BufReader;

const MAX_WARNINGS: usize = 20;

#[derive(Debug, Clone, Serialize)]
pub struct QualityFinding {
    pub source_line: usize,
    pub code: &'static str,
    pub detail: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct TraceQualityEvidence {
    pub schema: &'static str,
    pub status: &'static str,
    pub association_eligible: bool,
    pub event_count: usize,
    pub kernel_clock_hz: Option<u64>,
    pub declared_cpu_count: Option<u16>,
    pub control_buffer_records: usize,
    pub buffer_continuity_observed: bool,
    pub missing_buffer_sequences: u64,
    pub parser_warning_count: usize,
    pub ipc_warning_count: usize,
    pub ipc_pending_chain_count: usize,
    pub ipc_ambiguous_chain_count: usize,
    pub source_issue_count: usize,
    pub source_issues: Vec<QualityFinding>,
    pub source_issues_truncated: bool,
    pub limitations: Vec<&'static str>,
}

fn check_events(events: &[TraceEvent], declared_cpus: Option<u16>) -> Vec<QualityFinding> {
    let mut findings = Vec::new();
    let mut last_tick: Option<u64> = None;
    for event in events {
        if declared_cpus.is_some_and(|count| event.cpu >= count) {
            findings.push(QualityFinding {
                source_line: event.source_line,
                code: "cpu_outside_header_range",
                detail: format!("CPU {} is outside TRACE_CPU_NUM", event.cpu),
            });
        }
        if last_tick.is_some_and(|last| event.clock_ticks < last) {
            findings.push(QualityFinding {
                source_line: event.source_line,
                code: "kernel_tick_regression",
                detail: "Event ticks decrease relative to the preceding parsed event".into(),
            });
        }
        last_tick = Some(event.clock_ticks);
        if event.class == "THREAD"
            && event.name.starts_with("TH")
            && (event.pid.is_none() || event.tid.is_none())
        {
            findings.push(QualityFinding {
                source_line: event.source_line,
                code: "thread_identity_missing",
                detail: format!("THREAD:{} lacks a complete pid/tid", event.name),
            });
        }
    }
    findings
}

pub fn assess(trace: &TraceParse) -> TraceQualityEvidence {
    let ipc = reconstruct_ipc(&trace.events);
    let buffers = trace.buffer_count_by_cpu.values().sum::<usize>();
    let mut issues: Vec<QualityFinding> = trace.warnings.iter().map(|warning| QualityFinding {
        source_line: warning.source_line,
        code: "traceparser_warning",
        detail: warning.explanation.clone(),
    }).collect();
    issues.extend(check_events(&trace.events, trace.cpu_count));
    issues.sort_by_key(|issue| issue.source_line);
    let rejected = !issues.is_empty()
        || trace.missing_buffers > 0
        || trace.cycles_per_second.is_none()
        || trace.cpu_count.is_none()
        || trace.events.is_empty();
    let limited = buffers == 0 || !ipc.pending.is_empty() || ipc.discarded_ambiguous != 0
        || !ipc.warnings.is_empty();
    let status = if rejected { "rejected" } else if limited { "limited" } else { "observed_no_defects" };
    let mut limitations = vec![
        "No proof that recording contains the first and last kernel events",
        "No independent proof of successful IPC reply delivery or deadline causality",
    ];
    if buffers == 0 {
        limitations.push("No CONTROL:BUFFER records: per-CPU buffer continuity is unverified");
    }
    if !ipc.pending.is_empty() || ipc.discarded_ambiguous != 0 {
        limitations.push("Pending or ambiguous IPC chains may reflect missing or filtered evidence");
    }
    if !ipc.warnings.is_empty() {
        limitations.push("IPC reconstruction reported warnings that require review");
    }
    TraceQualityEvidence {
        schema: "deadline-inspector.qnx-trace-quality.v1",
        status,
        association_eligible: !rejected,
        event_count: trace.events.len(),
        kernel_clock_hz: trace.cycles_per_second,
        declared_cpu_count: trace.cpu_count,
        control_buffer_records: buffers,
        buffer_continuity_observed: buffers > 0,
        missing_buffer_sequences: trace.missing_buffers,
        parser_warning_count: trace.warnings.len(),
        ipc_warning_count: ipc.warnings.len(),
        ipc_pending_chain_count: ipc.pending.len(),
        ipc_ambiguous_chain_count: ipc.discarded_ambiguous,
        source_issue_count: issues.len(),
        source_issues_truncated: issues.len() > MAX_WARNINGS,
        source_issues: issues.into_iter().take(MAX_WARNINGS).collect(),
        limitations,
    }
}

pub fn run(trace: &str, output: &str, strict: bool) -> Result<(), Box<dyn Error>> {
    let parsed = di_trace_adapter::parse_traceprinter(BufReader::new(File::open(trace)?))?;
    let result = assess(&parsed);
    // Even an invalid trace produces an inspectable, source-linked JSON report.
    std::fs::write(output, format!("{}\n", serde_json::to_string_pretty(&result)?))?;
    println!("Trace quality: {} | {} events | {} issue(s) | {} buffers → {}",
        result.status, result.event_count, result.source_issue_count,
        result.control_buffer_records, output);
    if strict && !result.association_eligible {
        return Err("strict trace-quality gate rejected incomplete or malformed capture".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use di_trace_adapter::parse_traceprinter;
    const HEADER: &str = "TRACE_CYCLES_PER_SEC:: 1000000000\nTRACE_CPU_NUM:: 2\n";

    fn parsed(body: &str) -> TraceParse {
        parse_traceprinter(format!("{HEADER}{body}").as_bytes()).unwrap()
    }

    #[test]
    fn no_control_buffer_records_means_coverage_unverified_not_corruption() {
        let quality = assess(&parsed("t:0x10 CPU:00 THREAD:THRUNNING pid:2 tid:1\n"));
        assert_eq!(quality.status, "limited");
        assert!(quality.association_eligible);
        assert!(!quality.buffer_continuity_observed);
        assert_eq!(quality.source_issue_count, 0);
    }

    #[test]
    fn buffer_gaps_duplicates_and_clock_regressions_fail_closed() {
        for body in [
            "t:0x10 CPU:00 CONTROL:BUFFER sequence = 1\nt:0x11 CPU:00 CONTROL:BUFFER sequence = 3\n",
            "t:0x10 CPU:00 CONTROL:BUFFER sequence = 1\nt:0x11 CPU:00 CONTROL:BUFFER sequence = 1\n",
            "t:0x20 CPU:00 THREAD:THRUNNING pid:2 tid:1\nt:0x10 CPU:00 THREAD:THREADY pid:2 tid:1\n",
            "t:0x10 CPU:02 THREAD:THRUNNING pid:2 tid:1\n",
            "t:0x10 CPU:00 THREAD:THRUNNING pid:2\n",
            "t:0xZZ CPU:00 THREAD:THRUNNING pid:2 tid:1\n",
        ] {
            let quality = assess(&parsed(body));
            assert_eq!(quality.status, "rejected", "{body}");
            assert!(!quality.association_eligible);
            assert!(quality.source_issue_count > 0);
            assert!(quality.source_issues[0].source_line > 0);
        }
    }

    #[test]
    fn missing_clock_header_does_not_invent_frequency() {
        let quality = assess(&parse_traceprinter(
            "TRACE_CPU_NUM:: 2\nt:0x10 CPU:00 THREAD:THRUNNING pid:2 tid:1\n".as_bytes()
        ).unwrap());
        assert_eq!(quality.status, "rejected");
        assert_eq!(quality.kernel_clock_hz, None);
        assert_eq!(quality.source_issue_count, 0);
    }

    #[test]
    fn conflicting_header_is_not_accepted() {
        let quality = assess(&parse_traceprinter(
            format!("{HEADER}TRACE_CPU_NUM:: 4\nt:0x10 CPU:00 THREAD:THRUNNING pid:2 tid:1\n").as_bytes()
        ).unwrap());
        assert_eq!(quality.status, "rejected");
        assert!(quality.source_issues.iter().any(|issue| issue.detail.contains("Conflicting")));
    }

    #[test]
    fn public_real_qnx_excerpt_is_limited_not_complete_capture() {
        let text = include_str!("../../../fixtures/clock-validation-20261119/baseline.real-excerpt.txt");
        let quality = assess(&parse_traceprinter(text.as_bytes()).unwrap());
        assert_eq!(quality.status, "limited");
        assert!(quality.association_eligible);
        assert!(!quality.buffer_continuity_observed);
    }
}