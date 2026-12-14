#![forbid(unsafe_code)]
use di_correlator::{longest_ipc_waits, reconstruct_thread_states};
use di_correlator::ipc::reconstruct_ipc;
use di_diagnostics::comparison::{compare_deadlines, DeadlineComparison};
use di_diagnostics::{parse_deadline_csv, summarize};
use di_trace_adapter::parse_traceprinter;
use std::collections::BTreeMap;
use std::env;
use std::fs::File;
use std::io::{self, BufReader};
use std::process::ExitCode;

mod report;
mod ipc_focus;
mod ipc_export;
mod cycle_join;
mod quality;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("deadline-inspector: {error}");
            ExitCode::FAILURE
        }
    }
}

fn help() {
    println!("Deadline Inspector for QNX");
    println!("  di deadlines <measurements.csv>  Analyze application deadline observations");
    println!("  di trace <traceprinter.txt>    Summarize decoded QNX trace events");
    println!("  di trace-quality <trace.txt> <output.json> [--strict]  Report evidence defects");
    println!("  di compare <baseline.csv> <degraded.csv>");
    println!("  di report <baseline.csv> <degraded.csv> <output.html>");
    println!("  di experiment <baseline.csv> <baseline.trace.txt> <degraded.csv> <degraded.trace.txt>");
    println!("  di ipc-server <traceprinter.txt> <server-pid>");
    println!("  di ipc-export <traceprinter.txt> <server-pid> <output.json>");
    println!("  di ipc-compare <baseline.trace.txt> <baseline-pid> <degraded.trace.txt> <degraded-pid>");
    println!("  di cycle-match <csv> <trace.txt> <server-pid> <out.json> [anchors.csv]");
    println!("  di --version");
    println!("Kernel tick duration is converted only when TRACE_CYCLES_PER_SEC is present.");
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    match args.as_slice() {
        [] => {
            help();
            Ok(())
        }
        [option] if option == "-h" || option == "--help" => {
            help();
            Ok(())
        }
        [option] if option == "-V" || option == "--version" => {
            println!("deadline-inspector {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        [command, path] if command == "deadlines" => analyze_deadlines(path),
        [command, path] if command == "trace" => analyze_trace(path),
        [command, path, output] if command == "trace-quality" => {
            quality::run(path, output, false)
        }
        [command, path, output, strict]
            if command == "trace-quality" && strict == "--strict" => {
                quality::run(path, output, true)
            }
        [command, csv, trace, pid, output] if command == "cycle-match" => {
            cycle_join::run(csv, trace, ipc_focus::parse_server_pid(pid)?, output, None)
        }
        [command, csv, trace, pid, output, anchors] if command == "cycle-match" => {
            cycle_join::run(csv, trace, ipc_focus::parse_server_pid(pid)?, output, Some(anchors))
        }
        [command, trace, pid, output] if command == "ipc-export" => {
            ipc_export::export(trace, ipc_focus::parse_server_pid(pid)?, output)
        }
        [command, trace, pid] if command == "ipc-server" => {
            ipc_focus::focus(trace, ipc_focus::parse_server_pid(pid)?)
        }
        [command, baseline, baseline_pid, degraded, degraded_pid]
            if command == "ipc-compare" =>
        {
            ipc_focus::compare(
                baseline,
                ipc_focus::parse_server_pid(baseline_pid)?,
                degraded,
                ipc_focus::parse_server_pid(degraded_pid)?,
            )
        }
        [command, baseline, degraded, output] if command == "report" => {
            generate_report(baseline, degraded, output)
        }
        [command, baseline, degraded] if command == "compare" => {
            analyze_comparison(baseline, degraded, None)
        }
        [command, baseline, baseline_trace, degraded, degraded_trace]
            if command == "experiment" =>
        {
            analyze_comparison(
                baseline,
                degraded,
                Some((baseline_trace, degraded_trace)),
            )
        },
        _ => {
            help();
            Err("invalid arguments".into())
        }
    }
}


fn load_deadlines(path: &str) -> Result<Vec<di_model::DeadlineSample>, Box<dyn std::error::Error>> {
    let reader = BufReader::new(File::open(path)?);
    let records = parse_deadline_csv(reader)?
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    Ok(records)
}

fn print_run_summary(label: &str, summary: &di_diagnostics::DeadlineSummary) {
    println!(
        "{label}: {} samples | {} missed ({:.1}%) | mean MsgSend {:.6} ms | P95 {:.6} ms | worst lateness {:.6} ms",
        summary.samples,
        summary.misses,
        summary.misses as f64 * 100.0 / summary.samples as f64,
        summary.execution.mean_ns / 1e6,
        summary.execution.p95_ns as f64 / 1e6,
        summary.worst_lateness_ns as f64 / 1e6
    );
}

fn print_comparison(diff: &DeadlineComparison) {
    println!("Deadline Inspector — QNX application deadline comparison");
    println!(
        "Declared relative deadline: {:.6} ms (verified in both CSVs)",
        diff.declared_deadline_ns as f64 / 1e6
    );
    print_run_summary("BASELINE", &diff.baseline);
    print_run_summary("DEGRADED", &diff.degraded);
    println!(
        "Observed miss-rate change: {:+.1} percentage points",
        diff.miss_rate_delta_pp
    );
    println!(
        "Observed mean synchronous-call duration change: {:+.6} ms",
        diff.mean_execution_delta_ms
    );
    println!(
        "Observed P95 duration change: {:+.6} ms",
        diff.p95_execution_delta_ms
    );
    println!(
        "Observed mean start-lag change: {:+.6} ms",
        diff.mean_start_lag_delta_ms
    );
    if diff.miss_rate_delta_pp > 0.0 {
        println!(
            "Finding: deadline misses increased under the degraded workload."
        );
    } else {
        println!("Finding: no increase in observed deadline misses.");
    }
    println!(
        "Evidence scope: application timestamps and declared deadlines.          Association with individual kernel events requires explicit clock alignment."
    );
    println!(
        "Observed data do not establish WCET, real-time guarantees or causality by themselves."
    );
}

fn trace_evidence(label: &str, path: &str) -> Result<(), Box<dyn std::error::Error>> {
    let parsed = parse_traceprinter(BufReader::new(File::open(path)?))?;
    let ipc = reconstruct_ipc(&parsed.events);
    let event_count = |name: &str| {
        parsed.events.iter().filter(|event| event.class == "COMM" && event.name == name).count()
    };
    println!(
        "{label} KERNEL: {} events | {} sends | {} receives | {} reply-call chains | {} error-call chains",
        parsed.events.len(),
        event_count("SND_MESSAGE"),
        event_count("REC_MESSAGE"),
        ipc.reply_calls.len(),
        ipc.error_calls.len()
    );
    println!(
        "{label} QUALITY: {} kernel buffers | {} missing sequence numbers | {} parser warnings | {} IPC warnings | {} pending IPC chains | {} ambiguous",
        parsed.buffer_count_by_cpu.values().sum::<usize>(),
        parsed.missing_buffers,
        parsed.warnings.len(),
        ipc.warnings.len(),
        ipc.pending.len(),
        ipc.discarded_ambiguous
    );
    if let Some(cycles) = parsed.cycles_per_second {
        println!("{label} KERNEL CLOCK: {cycles} ticks/s (header)");
    } else {
        println!("{label} KERNEL CLOCK: unavailable; no nanosecond conversion");
    }
    if parsed.missing_buffers > 0 || !parsed.warnings.is_empty() || !ipc.pending.is_empty() {
        println!(
            "{label} WARNING: incomplete kernel evidence; trace-to-application              attribution is not permitted."
        );
    }
    Ok(())
}

fn generate_report(
    baseline: &str,
    degraded: &str,
    output: &str,
) -> Result<(), Box<dyn std::error::Error>> {
    let baseline_records = load_deadlines(baseline)?;
    let degraded_records = load_deadlines(degraded)?;
    let compared = compare_deadlines(&baseline_records, &degraded_records)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;
    std::fs::write(output, report::render_comparison_html(&compared))?;
    println!("Offline HTML report written to: {output}");
    Ok(())
}

fn analyze_comparison(
    baseline: &str,
    degraded: &str,
    traces: Option<(&str, &str)>,
) -> Result<(), Box<dyn std::error::Error>> {
    let baseline_records = load_deadlines(baseline)?;
    let degraded_records = load_deadlines(degraded)?;
    let compared = compare_deadlines(&baseline_records, &degraded_records)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error))?;

    print_comparison(&compared);
    if let Some((baseline_trace, degraded_trace)) = traces {
        println!("--- Kernel evidence summary (independent clock domain) ---");
        trace_evidence("BASELINE", baseline_trace)?;
        trace_evidence("DEGRADED", degraded_trace)?;
        println!(
            "Kernel trace and application clock are not aligned;              these summaries share a named experiment, not a proven per-event join."
        );
    }
    Ok(())
}

fn analyze_deadlines(path: &str) -> Result<(), Box<dyn std::error::Error>> {
    let reader = BufReader::new(File::open(path)?);
    let records = parse_deadline_csv(reader)?
        .map_err(|err| io::Error::new(io::ErrorKind::InvalidData, err))?;
    let summary = summarize(&records).ok_or("no measurements")?;

    println!("Deadline Inspector — {path}");
    println!(
        "Cycles: {} | Misses: {} ({:.2}%)",
        summary.samples,
        summary.misses,
        100.0 * summary.misses as f64 / summary.samples as f64
    );
    println!(
        "Startup lag (ms): min {:.6} | P50 {:.6} | P95 {:.6} | P99 {:.6} | max {:.6}",
        summary.start_lag.min_ns as f64 / 1e6,
        summary.start_lag.p50_ns as f64 / 1e6,
        summary.start_lag.p95_ns as f64 / 1e6,
        summary.start_lag.p99_ns as f64 / 1e6,
        summary.start_lag.max_ns as f64 / 1e6
    );
    println!(
        "Execution (ms): mean {:.6} | P95 {:.6} | P99 {:.6} | max {:.6}",
        summary.execution.mean_ns / 1e6,
        summary.execution.p95_ns as f64 / 1e6,
        summary.execution.p99_ns as f64 / 1e6,
        summary.execution.max_ns as f64 / 1e6
    );
    println!(
        "Worst signed lateness: {:.6} ms (cycle {})",
        summary.worst_lateness_ns as f64 / 1e6,
        summary.worst_cycle
    );
    println!(
        "Minimum observed deadline margin: {:.6} ms",
        summary.minimum_margin_ns as f64 / 1e6
    );
    println!("Not a WCET proof or real-time guarantee.");
    Ok(())
}

fn analyze_trace(path: &str) -> Result<(), Box<dyn std::error::Error>> {
    let reader = BufReader::new(File::open(path)?);
    let parsed = parse_traceprinter(reader)?;
    let timeline = reconstruct_thread_states(&parsed.events);
    let ipc = reconstruct_ipc(&parsed.events);
    let mut counts: BTreeMap<(&str, &str), usize> = BTreeMap::new();

    for event in &parsed.events {
        *counts.entry((&event.class, &event.name)).or_default() += 1;
    }
    println!("Deadline Inspector — decoded traceprinter text: {path}");
    if let Some(rate) = parsed.cycles_per_second {
        println!("Kernel clock: {rate} ticks/s (QNX trace header)");
        if let (Some(first), Some(last)) = (
            parsed.events.iter().map(|e| e.clock_ticks).min(),
            parsed.events.iter().map(|e| e.clock_ticks).max(),
        ) {
            let seconds = last.saturating_sub(first) as f64 / rate as f64;
            println!("Observed kernel event span: {seconds:.6} s");
        }
    } else {
        println!("Kernel clock frequency unavailable; timings remain raw ticks.");
    }
    if let Some(cpus) = parsed.cpu_count {
        println!("CPUs: {cpus}");
    }
    println!(
        "Kernel trace buffers: {:?} | Missing sequence numbers: {}",
        parsed.buffer_count_by_cpu, parsed.missing_buffers
    );
    println!(
        "Events: {} | Thread transitions: {}",
        parsed.events.len(),
        timeline.observed_transitions
    );
    println!(
        "Closed state intervals: {} | Open states (not extrapolated): {}",
        timeline.intervals.len(),
        timeline.open_states.len()
    );
    println!(
        "IPC reply-call chains: {} | Error completions: {} | Partial: {} | Ambiguous: {}",
        ipc.reply_calls.len(),
        ipc.error_calls.len(),
        ipc.pending.len(),
        ipc.discarded_ambiguous
    );
    println!(
        "Warnings: {} parser, {} timeline, {} IPC",
        parsed.warnings.len(), timeline.warnings.len(), ipc.warnings.len()
    );
    for exchange in ipc.reply_calls.iter().take(5) {
        println!(
            "  server {:?} rcvid 0x{:x} send→receive {} ticks, receive→reply-call {} ticks (lines {}→{}→{}; caller PID observed: {})",
            exchange.server_pid,
            exchange.rcvid,
            exchange.send_to_receive_ticks(),
            exchange.receive_to_reply_call_ticks(),
            exchange.sender_observation_line,
            exchange.receiver_observation_line,
            exchange.reply_call_line,
            exchange.caller_pid_observed
        );
        if let Some(rate) = parsed.cycles_per_second {
            println!(
                "    observed send→reply-call: {:.6} ms",
                (exchange.reply_call_ticks - exchange.send_ticks) as f64 * 1_000.0 / rate as f64
            );
        }
    }
    println!(
        "Reply caller context not verified: {}",
        ipc.unverified_caller_context
    );
    println!(
        "Reply-call timestamps show syscall entry, not confirmed successful delivery."
    );
    for ((class, name), count) in counts {
        println!("{class:<16} {name:<22} {count}");
    }
    let waits = longest_ipc_waits(&timeline, 5);
    if !waits.is_empty() {
        println!("Longest observed IPC-blocking windows (raw ticks):");
        for interval in waits {
            println!(
                "  pid {} tid {} {:?}: {} ticks (source lines {}..{})",
                interval.thread.pid,
                interval.thread.tid,
                interval.state,
                interval.duration_ticks(),
                interval.start_line,
                interval.end_line
            );
        }
    }
    for warning in parsed
        .warnings
        .iter()
        .chain(timeline.warnings.iter())
        .chain(ipc.warnings.iter())
        .take(20) {
        println!("line {}: {}", warning.source_line, warning.explanation);
    }
    println!("Measured kernel-event differences use raw ticks; any displayed milliseconds rely solely on the trace clock header, not application clock alignment.");
    Ok(())
}