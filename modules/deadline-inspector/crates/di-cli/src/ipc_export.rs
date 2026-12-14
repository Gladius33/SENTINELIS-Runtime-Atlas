//! Machine-readable QNX IPC observations, without raw process/trace contents.
//!
//! This data is deliberately not a per-cycle causal diagnosis. The export
//! preserves original trace source-line numbers and QNX kernel clock ticks;
//! application-clock alignment and reply delivery are explicitly unverified.

use di_correlator::ipc::reconstruct_ipc;
use di_correlator::server_ipc::{summarize_server_ipc, TickDistribution};
use di_trace_adapter::parse_traceprinter;
use serde::Serialize;
use std::error::Error;
use std::fs::File;
use std::io::{BufReader, Error as IoError, ErrorKind};

const SCHEMA: &str = "deadline-inspector.qnx-ipc-evidence.v1";

#[derive(Serialize)]
struct TraceQuality {
    parser_warnings: usize,
    ipc_warnings_global: usize,
    ambiguous_chains_global: usize,
    missing_control_buffers: u64,
    per_cpu_buffer_count: std::collections::BTreeMap<u16, usize>,
    observed_evidence_incomplete: bool,
}

#[derive(Serialize)]
struct Outcomes {
    verified_reply_calls: usize,
    unverified_reply_calls: usize,
    error_calls: usize,
    pending_chains: usize,
}

#[derive(Serialize)]
struct TickStats {
    unit: &'static str,
    count: usize,
    min: u64,
    p50: u64,
    p95: u64,
    p99: u64,
    max: u64,
    mean: f64,
}

impl From<&TickDistribution> for TickStats {
    fn from(value: &TickDistribution) -> Self {
        Self {
            unit: "kernel_ticks",
            count: value.samples,
            min: value.min_ticks,
            p50: value.p50_ticks,
            p95: value.p95_ticks,
            p99: value.p99_ticks,
            max: value.max_ticks,
            mean: value.mean_ticks,
        }
    }
}

#[derive(Serialize)]
struct Latency {
    send_to_receive: Option<TickStats>,
    receive_to_reply_call: Option<TickStats>,
    send_to_reply_call: Option<TickStats>,
}

#[derive(Serialize)]
struct ReplyCall {
    rcvid: u32,
    send_ticks: u64,
    receive_ticks: u64,
    reply_call_ticks: u64,
    send_to_receive_ticks: u64,
    receive_to_reply_call_ticks: u64,
    send_to_reply_call_ticks: u64,
    send_source_line: usize,
    receive_source_line: usize,
    reply_call_source_line: usize,
    caller_pid_observed: bool,
    outcome: &'static str,
}

#[derive(Serialize)]
struct ErrorCall {
    rcvid: u32,
    send_source_line: usize,
    receive_source_line: usize,
    error_call_source_line: usize,
    error_code: Option<u32>,
    outcome: &'static str,
}

#[derive(Serialize)]
struct Pending {
    rcvid: u32,
    send_source_line: usize,
    receive_source_line: Option<usize>,
    outcome: &'static str,
}

#[derive(Serialize)]
struct Evidence {
    schema: &'static str,
    server_pid: u32,
    kernel_cycles_per_second: Option<u64>,
    trace_cpu_count: Option<u16>,
    application_clock_aligned: bool,
    successful_reply_delivery_confirmed: bool,
    scope: &'static str,
    quality: TraceQuality,
    outcomes: Outcomes,
    latency: Latency,
    reply_calls: Vec<ReplyCall>,
    error_calls: Vec<ErrorCall>,
    pending: Vec<Pending>,
}

fn build_evidence(input: &str, server_pid: u32) -> Result<Evidence, Box<dyn Error>> {
    let parsed = parse_traceprinter(BufReader::new(File::open(input)?))?;
    let ipc = reconstruct_ipc(&parsed.events);
    let summary = summarize_server_ipc(&ipc, server_pid, 0);

    let mut reply_calls: Vec<_> = ipc
        .reply_calls
        .iter()
        .filter(|exchange| exchange.server_pid == Some(server_pid))
        .map(|exchange| ReplyCall {
            rcvid: exchange.rcvid,
            send_ticks: exchange.send_ticks,
            receive_ticks: exchange.receive_ticks,
            reply_call_ticks: exchange.reply_call_ticks,
            send_to_receive_ticks: exchange.send_to_receive_ticks(),
            receive_to_reply_call_ticks: exchange.receive_to_reply_call_ticks(),
            send_to_reply_call_ticks: exchange.reply_call_ticks - exchange.send_ticks,
            send_source_line: exchange.sender_observation_line,
            receive_source_line: exchange.receiver_observation_line,
            reply_call_source_line: exchange.reply_call_line,
            caller_pid_observed: exchange.caller_pid_observed,
            outcome: "reply_syscall_entry_only",
        })
        .collect();
    reply_calls.sort_by_key(|exchange| exchange.send_source_line);

    let mut error_calls: Vec<_> = ipc
        .error_calls
        .iter()
        .filter(|error| error.server_pid == Some(server_pid))
        .map(|error| ErrorCall {
            rcvid: error.rcvid,
            send_source_line: error.send_line,
            receive_source_line: error.receive_line,
            error_call_source_line: error.error_call_line,
            error_code: error.error_code,
            outcome: "error_syscall_entry",
        })
        .collect();
    error_calls.sort_by_key(|error| error.send_source_line);

    let mut pending: Vec<_> = ipc
        .pending
        .iter()
        .filter(|exchange| exchange.server_pid == Some(server_pid))
        .map(|exchange| Pending {
            rcvid: exchange.rcvid,
            send_source_line: exchange.send_line,
            receive_source_line: exchange.receive_line,
            outcome: "unresolved",
        })
        .collect();
    pending.sort_by_key(|exchange| exchange.send_source_line);

    if reply_calls.is_empty() && error_calls.is_empty() && pending.is_empty() {
        return Err(IoError::new(
            ErrorKind::InvalidData,
            format!("no observed IPC chains for server PID {server_pid}"),
        ).into());
    }

    let quality = TraceQuality {
        parser_warnings: parsed.warnings.len(),
        ipc_warnings_global: ipc.warnings.len(),
        ambiguous_chains_global: ipc.discarded_ambiguous,
        missing_control_buffers: parsed.missing_buffers,
        per_cpu_buffer_count: parsed.buffer_count_by_cpu,
        observed_evidence_incomplete: !parsed.warnings.is_empty()
            || !ipc.warnings.is_empty()
            || ipc.discarded_ambiguous > 0
            || parsed.missing_buffers > 0
            || summary.unverified_reply_calls > 0
            || summary.partial_chains > 0,
    };

    Ok(Evidence {
        schema: SCHEMA,
        server_pid,
        kernel_cycles_per_second: parsed.cycles_per_second.filter(|rate| *rate > 0),
        trace_cpu_count: parsed.cpu_count,
        application_clock_aligned: false,
        successful_reply_delivery_confirmed: false,
        scope: "server-scoped observations; not synchronized to application cycles",
        quality,
        outcomes: Outcomes {
            verified_reply_calls: summary.verified_reply_calls,
            unverified_reply_calls: summary.unverified_reply_calls,
            error_calls: summary.error_calls,
            pending_chains: summary.partial_chains,
        },
        latency: Latency {
            send_to_receive: summary.send_to_receive.as_ref().map(TickStats::from),
            receive_to_reply_call: summary.receive_to_reply_call.as_ref().map(TickStats::from),
            send_to_reply_call: summary.send_to_reply_call.as_ref().map(TickStats::from),
        },
        reply_calls,
        error_calls,
        pending,
    })
}

pub fn export(input: &str, server_pid: u32, output: &str) -> Result<(), Box<dyn Error>> {
    let report = build_evidence(input, server_pid)?;
    let serialized = serde_json::to_string_pretty(&report)?;
    std::fs::write(output, format!("{serialized}\n"))?;
    println!(
        "Exported {} reply calls, {} errors, {} pending chains to {output}",
        report.reply_calls.len(), report.error_calls.len(), report.pending.len()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn fixture(file: &str) -> String {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/traceprinter")
            .join(file)
            .to_string_lossy()
            .into_owned()
    }

    #[test]
    fn real_qnx_baseline_export_tracks_source_lines_without_app_alignment() {
        let report = build_evidence(&fixture("qnx8-ipc-baseline.real-excerpt.txt"), 1789976).unwrap();
        let json = serde_json::to_value(&report).unwrap();
        assert_eq!(json["schema"], SCHEMA);
        assert_eq!(json["server_pid"], 1789976);
        assert_eq!(json["kernel_cycles_per_second"], 1497738392_u64);
        assert_eq!(json["application_clock_aligned"], false);
        assert_eq!(json["successful_reply_delivery_confirmed"], false);
        assert_eq!(json["outcomes"]["verified_reply_calls"], 4);
        assert_eq!(json["outcomes"]["error_calls"], 0);
        assert_eq!(json["reply_calls"].as_array().unwrap().len(), 4);
        assert_eq!(json["latency"]["send_to_reply_call"]["unit"], "kernel_ticks");
        assert_eq!(json["reply_calls"][0]["outcome"], "reply_syscall_entry_only");
        assert_eq!(json["reply_calls"][0]["send_source_line"], 5);
        assert_eq!(json["quality"]["observed_evidence_incomplete"], false);
    }

    #[test]
    fn real_qnx_degraded_export_has_longer_kernel_latency() {
        let a = build_evidence(&fixture("qnx8-ipc-baseline.real-excerpt.txt"), 1789976).unwrap();
        let b = build_evidence(&fixture("qnx8-ipc-degraded.real-excerpt.txt"), 1789976).unwrap();
        assert_eq!(b.outcomes.verified_reply_calls, 4);
        assert!(
            b.latency.send_to_reply_call.unwrap().mean
                > a.latency.send_to_reply_call.unwrap().mean * 4.0
        );
    }

    #[test]
    fn reports_error_calls_separately_from_reply_calls() {
        let evidence = build_evidence(&fixture("qnx8-20261119-reduced.txt"), 282643).unwrap();
        let json = serde_json::to_value(evidence).unwrap();
        assert_eq!(json["outcomes"]["error_calls"], 1);
        assert_eq!(json["outcomes"]["verified_reply_calls"], 0);
        assert_eq!(json["error_calls"][0]["error_code"], 2);
        assert!(json["reply_calls"].as_array().unwrap().is_empty());
    }

    #[test]
    fn nonexistent_server_is_rejected() {
        let err = build_evidence(&fixture("qnx8-20261119-reduced.txt"), 999999)
            .err()
            .expect("nonexistent server must fail");
        assert!(err.to_string().contains("no observed IPC chains"));
    }
}
