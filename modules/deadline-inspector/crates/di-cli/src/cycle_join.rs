//! Evidence-based cycle association. Sequence matching without a shared
//! event marker remains a CANDIDATE even when timing tests pass.

use di_correlator::ipc::{reconstruct_ipc, IpcExchange};
use di_correlator::server_sched::{SchedulerIndex, ServerProcessingWindow};
use di_correlator::ready_context::{ClockIstOverlap, ContextEvent, ReadyContext, ReadyContextIndex};
use di_model::DeadlineSample;
use di_trace_adapter::TraceParse;
use serde::Serialize;
use crate::quality::{assess, TraceQualityEvidence};
use std::error::Error;
use std::fs::File;
use std::io::{BufRead, BufReader, Error as IoError, ErrorKind};

const START_TOLERANCE_NS: i128 = 150_000;
const DURATION_TOLERANCE_NS: i128 = 250_000;

#[derive(Clone, Debug)]
pub struct Anchor {
    cycle: u64,
    before_ticks: u64,
    after_ticks: u64,
}

pub fn parse_anchors<R: BufRead>(reader: R) -> Result<Vec<Anchor>, String> {
    let mut lines = reader.lines();
    if lines.next().ok_or("empty anchors file")?.map_err(|e| e.to_string())?
        .trim() != "cycle,clockcycles_before_send,clockcycles_after_reply" {
        return Err("invalid ClockCycles anchor CSV header".to_owned());
    }
    let mut entries: Vec<Anchor> = Vec::new();
    for text in lines {
        let text = text.map_err(|e| e.to_string())?;
        if text.trim().is_empty() { continue; }
        let values: Vec<_> = text.trim().split(',').collect();
        if values.len() != 3 { return Err("expected three anchor columns".to_owned()); }
        let cycle = values[0].parse::<u64>().map_err(|_| "invalid cycle")?;
        let before_ticks = values[1].parse::<u64>().map_err(|_| "invalid before ticks")?;
        let after_ticks = values[2].parse::<u64>().map_err(|_| "invalid after ticks")?;
        if cycle == 0 || before_ticks == 0 || before_ticks >= after_ticks
            || entries.last().is_some_and(|previous| {
                cycle != previous.cycle + 1 || before_ticks <= previous.after_ticks
            }) {
            return Err("invalid, overlapping or nonconsecutive anchor sequence".to_owned());
        }
        entries.push(Anchor {cycle, before_ticks, after_ticks});
    }
    if entries.is_empty() { return Err("no anchors".to_owned()); }
    Ok(entries)
}

#[derive(Serialize)]
pub struct SchedulerIntervalEvidence {
    state: &'static str,
    event: Option<String>,
    state_transition_source_line: Option<usize>,
    from_ticks: u64,
    to_ticks: u64,
}


#[derive(Serialize)]
pub struct ContextEventEvidence {
    source_line: usize,
    clock_ticks: u64,
    class: String,
    name: String,
    pid: Option<u32>,
    tid: Option<u32>,
    priority: Option<u32>,
}

impl From<ContextEvent> for ContextEventEvidence {
    fn from(event: ContextEvent) -> Self {
        Self {
            source_line: event.source_line, clock_ticks: event.clock_ticks,
            class: event.class, name: event.name, pid: event.pid,
            tid: event.tid, priority: event.priority,
        }
    }
}


#[derive(Serialize)]
pub struct ClockIstOverlapEvidence {
    pid: u32,
    tid: u32,
    name: String,
    run_source_line: usize,
    end_source_line: usize,
    from_ticks: u64,
    to_ticks: u64,
}

impl From<ClockIstOverlap> for ClockIstOverlapEvidence {
    fn from(segment: ClockIstOverlap) -> Self {
        Self {
            pid: segment.pid, tid: segment.tid, name: segment.name,
            run_source_line: segment.run_source_line, end_source_line: segment.end_source_line,
            from_ticks: segment.from_ticks, to_ticks: segment.to_ticks,
        }
    }
}

#[derive(Serialize)]
pub struct ReadyContextEvidence {
    from_ticks: u64,
    to_ticks: u64,
    state_transition_source_line: Option<usize>,
    candidate_cpu: Option<u16>,
    classification: &'static str,
    peer_running_event_count: usize,
    interrupt_event_count: usize,
    preceding_interrupt_event_count: usize,
    preceding_interrupt_lookback_ticks: u64,
    preceding_interrupt_events: Vec<ContextEventEvidence>,
    clock_ist_running_overlap_ticks: u64,
    clock_ist_interval_count: usize,
    clock_ist_running_intervals: Vec<ClockIstOverlapEvidence>,
    truncated: bool,
    peer_running_events: Vec<ContextEventEvidence>,
    interrupt_events: Vec<ContextEventEvidence>,
    causality_proven: bool,
}

impl From<ReadyContext> for ReadyContextEvidence {
    fn from(context: ReadyContext) -> Self {
        Self {
            from_ticks: context.from_ticks, to_ticks: context.to_ticks,
            state_transition_source_line: context.state_transition_source_line,
            candidate_cpu: context.candidate_cpu,
            classification: context.classification,
            peer_running_event_count: context.peer_running_event_count,
            interrupt_event_count: context.interrupt_event_count,
            preceding_interrupt_event_count: context.preceding_interrupt_event_count,
            preceding_interrupt_lookback_ticks: context.preceding_interrupt_lookback_ticks,
            preceding_interrupt_events: context.preceding_interrupt_events.into_iter().map(Into::into).collect(),
            clock_ist_running_overlap_ticks: context.clock_ist_running_overlap_ticks,
            clock_ist_interval_count: context.clock_ist_interval_count,
            clock_ist_running_intervals: context.clock_ist_running_intervals.into_iter().map(Into::into).collect(),
            truncated: context.truncated,
            peer_running_events: context.peer_running_events.into_iter().map(Into::into).collect(),
            interrupt_events: context.interrupt_events.into_iter().map(Into::into).collect(),
            causality_proven: false,
        }
    }
}

#[derive(Serialize)]
pub struct ServerActivityEvidence {
    thread_tid: u32,
    complete_state_coverage: bool,
    reception_to_reply_entry_ticks: u64,
    running_ticks: u64,
    ready_ticks: u64,
    blocked_ticks: u64,
    unobserved_ticks: u64,
    running_ns: i128,
    ready_ns: i128,
    blocked_ns: i128,
    unobserved_ns: i128,
    observation: &'static str,
    intervals: Vec<SchedulerIntervalEvidence>,
    ready_context: Vec<ReadyContextEvidence>,
    clock_ist_running_overlap_ticks: u64,
    clock_ist_running_overlap_ns: i128,
}

impl ServerActivityEvidence {
    fn from_window(window: ServerProcessingWindow, hz: u64, ready_context: Vec<ReadyContext>) -> Self {
        let complete_state_coverage = window.fully_observed();
        let clock_ist_running_overlap_ticks: u64 = ready_context.iter()
            .map(|context| context.clock_ist_running_overlap_ticks).sum();
        let observation = if !complete_state_coverage {
            "partial_thread_state_evidence"
        } else if u128::from(window.running_ticks) * 10
            >= u128::from(window.receive_to_reply_ticks) * 9
        {
            "server_running_dominates_observed_processing_window"
        } else {
            "server_running_ready_or_blocked_mix_observed"
        };
        Self {
            thread_tid: window.server_tid,
            complete_state_coverage,
            reception_to_reply_entry_ticks: window.receive_to_reply_ticks,
            running_ticks: window.running_ticks,
            ready_ticks: window.ready_ticks,
            blocked_ticks: window.blocked_ticks,
            unobserved_ticks: window.unobserved_ticks,
            running_ns: tick_ns(window.running_ticks, hz),
            ready_ns: tick_ns(window.ready_ticks, hz),
            blocked_ns: tick_ns(window.blocked_ticks, hz),
            unobserved_ns: tick_ns(window.unobserved_ticks, hz),
            observation,
            ready_context: ready_context.into_iter().map(Into::into).collect(),
            clock_ist_running_overlap_ticks,
            clock_ist_running_overlap_ns: tick_ns(clock_ist_running_overlap_ticks, hz),
            intervals: window.slices.into_iter().map(|slice| SchedulerIntervalEvidence {
                state: slice.state,
                event: slice.state_event,
                state_transition_source_line: slice.transition_line,
                from_ticks: slice.start_ticks,
                to_ticks: slice.end_ticks,
            }).collect(),
        }
    }
}

#[derive(Serialize)]
pub struct DeadlineSensitivityEvidence {
    method: &'static str,
    removed_observed_ready_ns: i128,
    lateness_minus_ready_ns: i128,
    still_missed_minus_ready: bool,
    removed_clock_ist_overlap_ns: i128,
    lateness_minus_clock_ist_overlap_ns: i128,
    still_missed_minus_clock_ist_overlap: bool,
    causal_counterfactual_proven: bool,
}

#[derive(Serialize)]
pub struct SchedulerStateConfidence {
    status: &'static str,
    unavailable_reason: Option<String>,
    unobserved_ticks: Option<u64>,
    causal_explanation_proven: bool,
}

#[derive(Serialize)]
pub struct MatchedCycle {
    cycle: u64,
    application_missed_deadline: bool,
    application_execution_ns: i64,
    application_start_lag_ns: i64,
    application_deadline_lateness_ns: i64,
    kernel_send_to_reply_entry_ns: i128,
    duration_disagreement_ns: i128,
    server_rcvid: u32,
    send_ticks: u64,
    receive_ticks: u64,
    reply_entry_ticks: u64,
    send_source_line: usize,
    receive_source_line: usize,
    reply_source_line: usize,
    server_activity: Option<ServerActivityEvidence>,
    deadline_sensitivity: Option<DeadlineSensitivityEvidence>,
    scheduler_state_confidence: SchedulerStateConfidence,
}

#[derive(Serialize)]
pub struct Association {
    schema: &'static str,
    server_pid: u32,
    method: &'static str,
    instrumented_cycle_identity: bool,
    reply_delivery_proven: bool,
    deadline_causality_proven: bool,
    kernel_clock_hz: u64,
    declared_relative_deadline_ns: i128,
    inferred_kernel_minus_application_offset_ns: Option<i128>,
    max_clock_residual_ns: i128,
    max_duration_disagreement_ns: i128,
    parser_warnings_global: usize,
    ipc_warnings_global: usize,
    trace_quality: TraceQualityEvidence,
    cycles: Vec<MatchedCycle>,
}

fn tick_ns(ticks: u64, hz: u64) -> i128 {
    i128::from(ticks) * 1_000_000_000 / i128::from(hz)
}

pub fn associate(
    samples: &[DeadlineSample],
    trace: &TraceParse,
    server_pid: u32,
    anchors: Option<&[Anchor]>,
) -> Result<Association, String> {
    if samples.len() < 4 { return Err("need at least four consecutive cycles".to_owned()); }
    let deadline = di_diagnostics::comparison::declared_deadline_ns(samples)?;
    let quality = assess(trace);
    if !quality.association_eligible {
        let where_seen = quality.source_issues.first().map_or_else(
            || "missing or inadequate trace header/buffer evidence".to_owned(),
            |issue| format!("line {}: {}", issue.source_line, issue.detail),
        );
        return Err(format!(
            "trace-quality gate rejected correlation ({where_seen}); run `di trace-quality` for source-linked diagnostics"
        ));
    }
    let hz = trace.cycles_per_second.filter(|value| *value > 0)
        .ok_or("missing QNX kernel clock frequency")?;
    if trace.missing_buffers != 0 {
        return Err("trace control-buffer sequence gaps prevent association".to_owned());
    }
    if samples.windows(2).any(|w| {
        w[1].cycle != w[0].cycle + 1 || w[1].started_ns <= w[0].started_ns
    }) {
        return Err("application cycles must be contiguous and increasing".to_owned());
    }

    let ipc = reconstruct_ipc(&trace.events);
    if ipc.discarded_ambiguous != 0 { return Err("ambiguous IPC chains".to_owned()); }
    if ipc.error_calls.iter().any(|event| event.server_pid == Some(server_pid))
        || ipc.pending.iter().any(|event| event.server_pid == Some(server_pid)) {
        return Err("selected server contains errors or unresolved IPC chains".to_owned());
    }
    let mut replies: Vec<IpcExchange> = ipc.reply_calls.into_iter()
        .filter(|event| event.server_pid == Some(server_pid)).collect();
    replies.sort_by_key(|reply| reply.send_ticks);
    if replies.len() != samples.len() {
        return Err(format!(
            "cycle count mismatch: {} application vs {} IPC", samples.len(), replies.len()
        ));
    }
    if replies.iter().any(|reply| !reply.caller_pid_observed) {
        return Err("unverified reply caller context".to_owned());
    }
    if replies.windows(2).any(|w| w[1].send_ticks <= w[0].reply_call_ticks) {
        return Err("overlapping, reordered or duplicated server IPC chains".to_owned());
    }

    if let Some(anchors) = anchors {
        if anchors.len() != samples.len() { return Err("anchor count differs".to_owned()); }
        for ((sample, reply), anchor) in samples.iter().zip(&replies).zip(anchors) {
            if sample.cycle != anchor.cycle ||
                !(anchor.before_ticks <= reply.send_ticks
                    && reply.send_ticks <= reply.receive_ticks
                    && reply.receive_ticks <= reply.reply_call_ticks
                    && reply.reply_call_ticks <= anchor.after_ticks) {
                return Err(format!(
                    "ClockCycles() bracket does not contain exchange for cycle {}", sample.cycle
                ));
            }
        }
    }

    let mut offsets: Vec<i128> = samples.iter().zip(&replies)
        .map(|(sample, reply)| tick_ns(reply.send_ticks, hz) - i128::from(sample.started_ns))
        .collect();
    offsets.sort_unstable();
    let offset = offsets[offsets.len() / 2];
    let start_residual = offsets.iter().map(|value| (*value - offset).abs()).max().unwrap_or(0);

    let scheduler_index = SchedulerIndex::new(&trace.events)?;
    let ready_context_index = ReadyContextIndex::new(&trace.events);
    let mut max_duration_delta = 0;
    let mut joined = Vec::with_capacity(samples.len());
    for (sample, reply) in samples.iter().zip(&replies) {
        let kernel_duration = tick_ns(reply.reply_call_ticks, hz) - tick_ns(reply.send_ticks, hz);
        let delta = kernel_duration - i128::from(sample.execution_ns);
        max_duration_delta = max_duration_delta.max(delta.abs());
        // Preserve the reason when scheduler evidence is unavailable instead
        // of dropping an error with `.ok()` and implying zero READY time.
        let (server_activity, unavailable_reason) = match scheduler_index.processing_window(reply) {
            Ok(window) => {
                let ready_context = ready_context_index.describe(server_pid, &window, hz);
                (Some(ServerActivityEvidence::from_window(window, hz, ready_context)), None)
            }
            Err(reason) => (None, Some(reason)),
        };
        let scheduler_state_confidence = SchedulerStateConfidence {
            status: match &server_activity {
                Some(activity) if activity.complete_state_coverage => "observed_full_window",
                Some(_) => "observed_partial_window",
                None => "unavailable",
            },
            unavailable_reason,
            unobserved_ticks: server_activity.as_ref().map(|activity| activity.unobserved_ticks),
            causal_explanation_proven: false,
        };
        let deadline_sensitivity = if anchors.is_some() {
            server_activity.as_ref().filter(|activity| activity.complete_state_coverage)
                .map(|activity| {
                    let lateness = i128::from(sample.deadline_lateness_ns);
                    DeadlineSensitivityEvidence {
                        method: "arithmetic_subtraction_only",
                        removed_observed_ready_ns: activity.ready_ns,
                        lateness_minus_ready_ns: lateness - activity.ready_ns,
                        still_missed_minus_ready: lateness - activity.ready_ns > 0,
                        removed_clock_ist_overlap_ns: activity.clock_ist_running_overlap_ns,
                        lateness_minus_clock_ist_overlap_ns: lateness - activity.clock_ist_running_overlap_ns,
                        still_missed_minus_clock_ist_overlap: lateness - activity.clock_ist_running_overlap_ns > 0,
                        causal_counterfactual_proven: false,
                    }
                })
        } else {
            None
        };
        joined.push(MatchedCycle {
            cycle: sample.cycle,
            application_missed_deadline: sample.missed,
            application_execution_ns: sample.execution_ns,
            application_start_lag_ns: sample.start_lag_ns,
            application_deadline_lateness_ns: sample.deadline_lateness_ns,
            kernel_send_to_reply_entry_ns: kernel_duration,
            duration_disagreement_ns: delta,
            server_rcvid: reply.rcvid,
            send_ticks: reply.send_ticks,
            receive_ticks: reply.receive_ticks,
            reply_entry_ticks: reply.reply_call_ticks,
            send_source_line: reply.sender_observation_line,
            receive_source_line: reply.receiver_observation_line,
            reply_source_line: reply.reply_call_line,
            server_activity,
            deadline_sensitivity,
            scheduler_state_confidence,
        });
    }
    if start_residual > START_TOLERANCE_NS {
        return Err(format!("kernel/application clock offset scatter {start_residual} ns too large"));
    }
    if max_duration_delta > DURATION_TOLERANCE_NS {
        return Err(format!(
            "kernel/application duration disagreement {max_duration_delta} ns too large"
        ));
    }

    Ok(Association {
        schema: "deadline-inspector.qnx-cycle-association.v1",
        server_pid,
        method: if anchors.is_some() { "clockcycles_bracketed_identity" }
            else { "unverified_sequence_candidate" },
        instrumented_cycle_identity: anchors.is_some(),
        reply_delivery_proven: false,
        deadline_causality_proven: false,
        kernel_clock_hz: hz,
        declared_relative_deadline_ns: deadline,
        inferred_kernel_minus_application_offset_ns: anchors.is_none().then_some(offset),
        max_clock_residual_ns: start_residual,
        max_duration_disagreement_ns: max_duration_delta,
        parser_warnings_global: trace.warnings.len(),
        ipc_warnings_global: ipc.warnings.len(),
        trace_quality: quality,
        cycles: joined,
    })
}

pub fn run(csv: &str, trace: &str, pid: u32, output: &str, anchors: Option<&str>)
    -> Result<(), Box<dyn Error>>
{
    let csv_data = di_diagnostics::parse_deadline_csv(BufReader::new(File::open(csv)?))?
        .map_err(|err| IoError::new(ErrorKind::InvalidData, err))?;
    let parsed = di_trace_adapter::parse_traceprinter(BufReader::new(File::open(trace)?))?;
    let anchors = anchors.map(|path| -> Result<Vec<Anchor>, Box<dyn Error>> {
        Ok(parse_anchors(BufReader::new(File::open(path)?))
            .map_err(|err| IoError::new(ErrorKind::InvalidData, err))?)
    }).transpose()?;
    let result = associate(&csv_data, &parsed, pid, anchors.as_deref())
        .map_err(|err| IoError::new(ErrorKind::InvalidData, err))?;
    std::fs::write(output, format!("{}\n", serde_json::to_string_pretty(&result)?))?;
    println!("{} cycles linked ({}) → {output}", result.cycles.len(), result.method);
    println!("No reply-delivery or per-cycle causal proof is claimed.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use di_diagnostics::parse_deadline_csv;

    fn data(degraded: bool) -> (Vec<DeadlineSample>, TraceParse) {
        let csv = if degraded {
            include_str!("../../../fixtures/measurements/qnx8-ipc-degraded-four.real.csv")
        } else {
            include_str!("../../../fixtures/measurements/qnx8-ipc-baseline-four.real.csv")
        };
        let trace = if degraded {
            include_str!("../../../fixtures/traceprinter/qnx8-ipc-degraded.real-excerpt.txt")
        } else {
            include_str!("../../../fixtures/traceprinter/qnx8-ipc-baseline.real-excerpt.txt")
        };
        (parse_deadline_csv(csv.as_bytes()).unwrap().unwrap(),
         di_trace_adapter::parse_traceprinter(trace.as_bytes()).unwrap())
    }

    #[test]
    fn baseline_real_events_only_allow_candidate_join() {
        let (csv, trace) = data(false);
        let result = associate(&csv, &trace, 1789976, None).unwrap();
        assert_eq!(result.cycles.len(), 4);
        assert!(!result.instrumented_cycle_identity);
        assert!(!result.deadline_causality_proven);
        assert_eq!(result.cycles[0].send_source_line, 5);
        assert_eq!(result.declared_relative_deadline_ns, 2_000_000);
        assert_eq!(result.cycles[0].application_deadline_lateness_ns, -510_885);
        assert!(result.max_clock_residual_ns < START_TOLERANCE_NS);
    }
    #[test]
    fn degraded_real_events_only_allow_candidate_join() {
        let (csv, trace) = data(true);
        let result = associate(&csv, &trace, 1789976, None).unwrap();
        assert_eq!(result.cycles.iter().filter(|c| c.application_missed_deadline).count(), 4);
        assert!(result.max_duration_disagreement_ns < DURATION_TOLERANCE_NS);
    }
    #[test]
    fn clockcycles_brackets_upgrade_only_identity_proof() {
        let (csv, trace) = data(false);
        let ipc = reconstruct_ipc(&trace.events);
        let mut replies: Vec<_> = ipc.reply_calls.iter()
            .filter(|r| r.server_pid == Some(1789976)).collect();
        replies.sort_by_key(|r| r.send_ticks);
        let anchors: Vec<Anchor> = csv.iter().zip(replies.iter()).map(|(sample, reply)| Anchor {
            cycle: sample.cycle,
            before_ticks: reply.send_ticks - 100,
            after_ticks: reply.reply_call_ticks + 100,
        }).collect();
        let result = associate(&csv, &trace, 1789976, Some(&anchors)).unwrap();
        assert!(result.instrumented_cycle_identity);
        assert!(!result.deadline_causality_proven);
    }
    #[test]
    fn invalid_brackets_and_trace_gaps_are_rejected() {
        let (csv, mut trace) = data(false);
        trace.missing_buffers = 1;
        assert!(associate(&csv, &trace, 1789976, None).is_err());
        let bad = "cycle,clockcycles_before_send,clockcycles_after_reply\n1,10,20\n2,19,30\n";
        assert!(parse_anchors(bad.as_bytes()).is_err());
    }

    #[test]
    fn real_qnx_8_clockcycles_brackets_validate_both_scenarios() {
        for degraded in [false, true] {
            let (csv_text, trace_text, anchor_text) = if degraded {
                (
                    include_str!("../../../fixtures/clock-validation-20261119/degraded.real.csv"),
                    include_str!("../../../fixtures/clock-validation-20261119/degraded.real-excerpt.txt"),
                    include_str!("../../../fixtures/clock-validation-20261119/degraded.real.anchors.csv"),
                )
            } else {
                (
                    include_str!("../../../fixtures/clock-validation-20261119/baseline.real.csv"),
                    include_str!("../../../fixtures/clock-validation-20261119/baseline.real-excerpt.txt"),
                    include_str!("../../../fixtures/clock-validation-20261119/baseline.real.anchors.csv"),
                )
            };

            let samples = parse_deadline_csv(csv_text.as_bytes()).unwrap().unwrap();
            let trace = di_trace_adapter::parse_traceprinter(trace_text.as_bytes()).unwrap();
            let anchors = parse_anchors(anchor_text.as_bytes()).unwrap();
            let linked = associate(&samples, &trace, 1_032_216, Some(&anchors)).unwrap();
            assert_eq!(linked.cycles.len(), 4);
            assert_eq!(linked.kernel_clock_hz, 1_497_656_610);
            assert!(linked.instrumented_cycle_identity);
            assert_eq!(linked.method, "clockcycles_bracketed_identity");
            assert!(!linked.reply_delivery_proven);
            assert!(!linked.deadline_causality_proven);
            assert_eq!(linked.cycles.iter().filter(|c| c.application_missed_deadline).count(),
                       if degraded { 4 } else { 0 });
            assert!(linked.max_clock_residual_ns < 150_000);
            assert!(linked.max_duration_disagreement_ns < 250_000);

            // Preserve the conservative behavior when real anchors are altered.
            let mut corrupted = anchors;
            corrupted[2].after_ticks = corrupted[2].before_ticks + 1;
            assert!(associate(&samples, &trace, 1_032_216, Some(&corrupted)).is_err());
        }
    }
    #[test]
    fn real_scheduler_transition_fixture_is_included_in_cycle_report() {
        let csv = include_str!("../../../fixtures/clock-validation-20261119/degraded.real.csv");
        let anchors = include_str!("../../../fixtures/clock-validation-20261119/degraded.real.anchors.csv");
        let trace = include_str!("../../../fixtures/scheduler-20261119/degraded-first-four.real-excerpt.txt");
        let samples = parse_deadline_csv(csv.as_bytes()).unwrap().unwrap();
        let parsed = di_trace_adapter::parse_traceprinter(trace.as_bytes()).unwrap();
        let anchors = parse_anchors(anchors.as_bytes()).unwrap();
        let full = associate(&samples, &parsed, 1_032_216, Some(&anchors)).unwrap();
        assert_eq!(full.cycles.len(), 4);
        let activity = full.cycles[0].server_activity.as_ref().unwrap();
        assert!(activity.complete_state_coverage);
        assert!(activity.ready_ticks > 0);
        assert_eq!(activity.thread_tid, 1);
        assert_eq!(
            activity.running_ticks + activity.ready_ticks + activity.blocked_ticks,
            activity.reception_to_reply_entry_ticks
        );
        assert!(activity.intervals.iter().any(|segment|
            segment.state == "ready" && segment.state_transition_source_line.is_some()));
        assert!(!full.deadline_causality_proven);
        let sensitivity = full.cycles[0].deadline_sensitivity.as_ref().unwrap();
        assert_eq!(sensitivity.method, "arithmetic_subtraction_only");
        assert!(!sensitivity.causal_counterfactual_proven);
        assert_eq!(sensitivity.removed_observed_ready_ns, activity.ready_ns);
        assert_eq!(sensitivity.lateness_minus_ready_ns,
                   i128::from(full.cycles[0].application_deadline_lateness_ns) - activity.ready_ns);
        assert_eq!(activity.clock_ist_running_overlap_ticks, 0);
        // These excerpts intentionally preserve server transitions but omit
        // competing threads/IRQs; they must not fabricate causes.
        assert_eq!(activity.ready_context.len(),
            activity.intervals.iter().filter(|slice| slice.state == "ready").count());
        assert!(activity.ready_context.iter().all(|context|
            !context.causality_proven
            && context.classification == "unresolved"
            && context.peer_running_event_count == 0
            && context.interrupt_event_count == 0));
    }

    #[test]
    fn source_linked_parser_warning_rejects_correlation() {
        let (csv, mut trace) = data(false);
        trace.warnings.push(di_model::TraceWarning {
            source_line: 123,
            explanation: "Malformed traceprinter event".into(),
        });
        let err = associate(&csv, &trace, 1789976, None).err().unwrap();
        assert!(err.contains("line 123"));
        assert!(err.contains("trace-quality"));
    }

    #[test]
    fn missing_header_cpu_or_malformed_event_rejects_association() {
        let (csv, mut trace) = data(false);
        trace.cpu_count = None;
        assert!(associate(&csv, &trace, 1789976, None).is_err());
        let (csv, mut trace) = data(false);
        trace.warnings.push(di_model::TraceWarning {
            source_line: 8, explanation: "Malformed traceprinter event".into()
        });
        assert!(associate(&csv, &trace, 1789976, None).is_err());
    }

    #[test]
    fn unknown_thread_state_marks_cycle_partial_and_disables_sensitivity() {
        let (csv, mut trace) = data(false);
        let ipc = reconstruct_ipc(&trace.events);
        let reply = &ipc.reply_calls[0];
        let begin = reply.receive_ticks;
        let end = reply.reply_call_ticks;
        let delta = end - begin;
        assert!(delta > 8);
        let idx = trace.events.iter().position(|event|
            event.source_line == reply.reply_call_line).unwrap();
        let cpu = trace.events[idx].cpu;
        for (i, (ticks, name)) in [
            (begin + delta / 4, "THFUTURE_STATE"),
            (begin + 3 * delta / 4, "THRUNNING"),
        ].into_iter().enumerate() {
            trace.events.insert(idx + i, di_model::TraceEvent {
                source_line: 10_000 + i,
                clock_ticks: ticks,
                cpu,
                class: "THREAD".into(),
                name: name.into(),
                pid: Some(1789976),
                tid: Some(1),
                fields: Vec::new(),
            });
        }
        let result = associate(&csv, &trace, 1789976, None).unwrap();
        let row = &result.cycles[0];
        assert_eq!(row.scheduler_state_confidence.status, "observed_partial_window");
        assert!(row.server_activity.as_ref().unwrap().unobserved_ticks > 0);
        assert!(row.deadline_sensitivity.is_none());
        assert!(!row.scheduler_state_confidence.causal_explanation_proven);
    }

    #[test]
    fn missing_kernel_event_is_not_filled_in() {
        let (csv, mut trace) = data(false);
        trace.events.retain(|event| event.source_line != 8);
        assert!(associate(&csv, &trace, 1789976, None).is_err());
    }
}