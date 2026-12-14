//! Server-scoped IPC diagnostics over real decoded QNX kernel events.
//! Deliberately does not align application CLOCK_MONOTONIC with kernel ticks.

use di_correlator::ipc::reconstruct_ipc;
use di_correlator::server_ipc::{summarize_server_ipc, ServerIpcSummary, TickDistribution};
use di_trace_adapter::{parse_traceprinter, TraceParse};
use std::error::Error;
use std::fs::File;
use std::io::{BufReader, Error as IoError, ErrorKind};

struct Focus {
    parsed: TraceParse,
    summary: ServerIpcSummary,
    ipc_warning_count: usize,
    ambiguous_global: usize,
}

fn load_focus(path: &str, pid: u32) -> Result<Focus, Box<dyn Error>> {
    let trace = parse_traceprinter(BufReader::new(File::open(path)?))?;
    let ipc = reconstruct_ipc(&trace.events);
    let summary = summarize_server_ipc(&ipc, pid, 5);
    let result = Focus {
        parsed: trace,
        summary,
        ipc_warning_count: ipc.warnings.len(),
        ambiguous_global: ipc.discarded_ambiguous,
    };
    if result.summary.verified_reply_calls == 0 {
        return Err(IoError::new(
            ErrorKind::InvalidData,
            format!("no verified IPC reply-call chains for server PID {pid} in {path}"),
        )
        .into());
    }
    Ok(result)
}

pub fn parse_server_pid(value: &str) -> Result<u32, Box<dyn Error>> {
    let pid: u32 = value.parse()?;
    if pid == 0 {
        return Err(IoError::new(ErrorKind::InvalidInput, "server PID cannot be zero").into());
    }
    Ok(pid)
}

fn ms(ticks: f64, hz: u64) -> f64 {
    ticks * 1000.0 / hz as f64
}

fn describe_distribution(label: &str, s: &TickDistribution, hz: Option<u64>) {
    match hz.filter(|h| *h > 0) {
        Some(hz) => {
            println!(
                "{label}: n={} mean {:.6} ms | P50 {:.6} | P95 {:.6} | P99 {:.6} | max {:.6} ms",
                s.samples,
                ms(s.mean_ticks, hz),
                ms(s.p50_ticks as f64, hz),
                ms(s.p95_ticks as f64, hz),
                ms(s.p99_ticks as f64, hz),
                ms(s.max_ticks as f64, hz)
            );
        }
        None => {
            println!(
                "{label}: n={} mean {:.3} raw ticks | P95 {} raw ticks; clock rate unavailable",
                s.samples, s.mean_ticks, s.p95_ticks
            );
        }
    }
}

fn print_focus(run: &Focus, path: &str) {
    let s = &run.summary;
    println!("QNX IPC server focus — {path}");
    println!("Selected server PID: {}", s.server_pid);
    println!(
        "Verified reply-call chains: {} | Caller unverified: {} | Error calls: {} | Pending: {}",
        s.verified_reply_calls,
        s.unverified_reply_calls,
        s.error_calls,
        s.partial_chains
    );
    if let Some(ref duration) = s.send_to_receive {
        describe_distribution("Send → receive", duration, run.parsed.cycles_per_second);
    }
    if let Some(ref duration) = s.receive_to_reply_call {
        describe_distribution("Receive → reply syscall entry", duration, run.parsed.cycles_per_second);
    }
    if let Some(ref duration) = s.send_to_reply_call {
        describe_distribution("Send → reply syscall entry", duration, run.parsed.cycles_per_second);
    }

    println!(
        "Kernel evidence quality: {} per-CPU buffer sequence gaps | {} parser warnings | {} IPC warnings | {} globally ambiguous chains",
        run.parsed.missing_buffers,
        run.parsed.warnings.len(),
        run.ipc_warning_count,
        run.ambiguous_global
    );
    println!("Slowest verified kernel-observed chains (source file line references):");
    for (idx, exchange) in s.slowest_verified.iter().enumerate() {
        let ticks = exchange.reply_call_ticks - exchange.send_ticks;
        if let Some(hz) = run.parsed.cycles_per_second.filter(|hz| *hz > 0) {
            println!(
                "  {}. {} ms | rcvid 0x{:x} | send line {} → receive line {} → reply-call line {}",
                idx + 1,
                format_args!("{:.6}", ms(ticks as f64, hz)),
                exchange.rcvid,
                exchange.sender_observation_line,
                exchange.receiver_observation_line,
                exchange.reply_call_line,
            );
        } else {
            println!(
                "  {}. {} ticks | rcvid 0x{:x} | source lines {} → {} → {}",
                idx + 1,
                ticks,
                exchange.rcvid,
                exchange.sender_observation_line,
                exchange.receiver_observation_line,
                exchange.reply_call_line,
            );
        }
    }
    println!(
        "These are observed IPC syscall-entry times, not proof of reply delivery or per-cycle deadline attribution."
    );
}

pub fn focus(path: &str, pid: u32) -> Result<(), Box<dyn Error>> {
    let run = load_focus(path, pid)?;
    print_focus(&run, path);
    Ok(())
}

pub fn compare(
    baseline_path: &str,
    baseline_pid: u32,
    degraded_path: &str,
    degraded_pid: u32,
) -> Result<(), Box<dyn Error>> {
    let baseline = load_focus(baseline_path, baseline_pid)?;
    let degraded = load_focus(degraded_path, degraded_pid)?;
    println!("Deadline Inspector — server-scoped kernel IPC comparison");
    print_focus(&baseline, baseline_path);
    print_focus(&degraded, degraded_path);

    let base_hz = baseline.parsed.cycles_per_second.filter(|hz| *hz > 0)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "baseline trace has no valid clock frequency"))?;
    let slow_hz = degraded.parsed.cycles_per_second.filter(|hz| *hz > 0)
        .ok_or_else(|| IoError::new(ErrorKind::InvalidData, "degraded trace has no valid clock frequency"))?;
    let base_mean = baseline.summary.send_to_reply_call.as_ref()
        .and_then(|stats| stats.mean_ms(base_hz))
        .ok_or("baseline has no verified duration")?;
    let slow_mean = degraded.summary.send_to_reply_call.as_ref()
        .and_then(|stats| stats.mean_ms(slow_hz))
        .ok_or("degraded has no verified duration")?;
    println!(
        "Observed mean kernel send→reply-call duration shift: {:+.6} ms",
        slow_mean - base_mean
    );
    if baseline.parsed.missing_buffers > 0
        || degraded.parsed.missing_buffers > 0
        || baseline.summary.partial_chains > 0
        || degraded.summary.partial_chains > 0
        || baseline.summary.unverified_reply_calls > 0
        || degraded.summary.unverified_reply_calls > 0
        || baseline.ambiguous_global > 0
        || degraded.ambiguous_global > 0
        || !baseline.parsed.warnings.is_empty()
        || !degraded.parsed.warnings.is_empty()
    {
        println!(
            "WARNING: incomplete or ambiguous evidence detected. Do not interpret the difference as exhaustive."
        );
    }
    println!(
        "Independent kernel comparison only: no kernel/application clock synchronization and no per-cycle causal claim."
    );
    Ok(())
}
