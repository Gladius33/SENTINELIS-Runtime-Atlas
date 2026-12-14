//! Correlated scheduler context for READY slices, without causal inference.
//!
//! THRUNNING for a peer and INT_ENTR/INT_EXIT on a candidate CPU are
//! observations, not evidence that either event caused a READY transition.
//! Sparse/filtered traces remain unresolved, never "no competing work".

use di_model::{ThreadKey, TraceEvent};
use crate::server_sched::ServerProcessingWindow;
use std::collections::BTreeMap;

const MAX_EVENTS_PER_KIND: usize = 16;
// Interrupt deliveries often precede THREADY. A proximity window is context,
// never proof that an interrupt triggered the scheduler transition.
const INTERRUPT_LOOKBACK_NS: u64 = 10_000;

#[derive(Clone, Debug)]
pub struct ContextEvent {
    pub source_line: usize,
    pub clock_ticks: u64,
    pub class: String,
    pub name: String,
    pub pid: Option<u32>,
    pub tid: Option<u32>,
    pub priority: Option<u32>,
}

impl ContextEvent {
    fn from_trace(event: &TraceEvent) -> Self {
        let priority = event.fields.iter()
            .find(|(name, _)| name == "priority")
            .and_then(|(_, value)| value.parse::<u32>().ok());
        Self {
            source_line: event.source_line,
            clock_ticks: event.clock_ticks,
            class: event.class.clone(),
            name: event.name.clone(),
            pid: event.pid,
            tid: event.tid,
            priority,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ClockIstOverlap {
    pub pid: u32,
    pub tid: u32,
    pub name: String,
    pub run_source_line: usize,
    pub end_source_line: usize,
    pub from_ticks: u64,
    pub to_ticks: u64,
}

#[derive(Clone, Debug)]
struct ClockIstRunning {
    thread: ThreadKey,
    name: String,
    run_source_line: usize,
    end_source_line: usize,
    start_ticks: u64,
    end_ticks: u64,
}

fn covered_ticks(mut intervals: Vec<(u64, u64)>) -> u64 {
    intervals.sort_unstable();
    let Some(&(mut start, mut end)) = intervals.first() else { return 0; };
    let mut total = 0u64;
    for (left, right) in intervals.into_iter().skip(1) {
        if left <= end {
            end = end.max(right);
        } else {
            total += end - start;
            start = left;
            end = right;
        }
    }
    total + end - start
}

#[derive(Clone, Debug)]
pub struct ReadyContext {
    pub from_ticks: u64,
    pub to_ticks: u64,
    pub state_transition_source_line: Option<usize>,
    pub candidate_cpu: Option<u16>,
    pub classification: &'static str,
    pub peer_running_event_count: usize,
    pub interrupt_event_count: usize,
    pub preceding_interrupt_event_count: usize,
    pub preceding_interrupt_lookback_ticks: u64,
    pub preceding_interrupt_events: Vec<ContextEvent>,
    /// Union of independently bounded clock IST RUNNING intervals
    /// intersecting this server READY slice, measured in raw kernel ticks.
    /// This is observed state overlap, NOT an estimate of causal delay.
    pub clock_ist_running_overlap_ticks: u64,
    pub clock_ist_interval_count: usize,
    pub clock_ist_running_intervals: Vec<ClockIstOverlap>,
    pub truncated: bool,
    pub peer_running_events: Vec<ContextEvent>,
    pub interrupt_events: Vec<ContextEvent>,
}

pub struct ReadyContextIndex<'a> {
    by_line: BTreeMap<usize, &'a TraceEvent>,
    relevant_by_cpu: BTreeMap<u16, Vec<&'a TraceEvent>>,
    server_runs: BTreeMap<ThreadKey, Vec<&'a TraceEvent>>,
    clock_ist_by_cpu: BTreeMap<u16, Vec<ClockIstRunning>>,
}

fn is_interrupt(event: &TraceEvent) -> bool {
    matches!(event.class.as_str(), "INT_ENTR" | "INT_EXIT")
        || (event.class == "INTERRUPT" && event.name == "INT_DELIVER")
}

impl<'a> ReadyContextIndex<'a> {
    pub fn new(events: &'a [TraceEvent]) -> Self {
        // Resolve names across the entire capture: the name event may be on
        // another CPU or earlier than the observed processing window.
        let clock_names: BTreeMap<ThreadKey, String> = events.iter()
            .filter(|event| event.class == "PROCESS" && event.name == "PROCTHREAD_NAME")
            .filter_map(|event| {
                let name = event.fields.iter().find(|(key, _)| key == "name")?.1.clone();
                name.starts_with("clock_cpu_").then_some((event.thread_key()?, name))
            })
            .collect();
        let mut last_clock_state: BTreeMap<ThreadKey, &TraceEvent> = BTreeMap::new();
        let mut index = Self {
            by_line: BTreeMap::new(),
            relevant_by_cpu: BTreeMap::new(),
            server_runs: BTreeMap::new(),
            clock_ist_by_cpu: BTreeMap::new(),
        };
        for event in events {
            index.by_line.insert(event.source_line, event);
            if event.class == "THREAD" && event.name.starts_with("TH") {
                if let Some(thread) = event.thread_key() {
                    if let Some(name) = clock_names.get(&thread) {
                        if let Some(previous) = last_clock_state.insert(thread, event) {
                            if previous.name == "THRUNNING"
                                && previous.cpu == event.cpu
                                && previous.clock_ticks < event.clock_ticks
                            {
                                index.clock_ist_by_cpu.entry(previous.cpu).or_default()
                                    .push(ClockIstRunning {
                                        thread,
                                        name: name.clone(),
                                        run_source_line: previous.source_line,
                                        end_source_line: event.source_line,
                                        start_ticks: previous.clock_ticks,
                                        end_ticks: event.clock_ticks,
                                    });
                            }
                        }
                    }
                }
            }
            if event.class == "THREAD" && event.name == "THRUNNING" {
                if let Some(thread) = event.thread_key() {
                    index.server_runs.entry(thread).or_default().push(event);
                    index.relevant_by_cpu.entry(event.cpu).or_default().push(event);
                }
            } else if is_interrupt(event) {
                index.relevant_by_cpu.entry(event.cpu).or_default().push(event);
            }
        }
        for events in index.server_runs.values_mut() {
            events.sort_by_key(|event| (event.clock_ticks, event.source_line));
        }
        for events in index.relevant_by_cpu.values_mut() {
            events.sort_by_key(|event| (event.clock_ticks, event.source_line));
        }
        for intervals in index.clock_ist_by_cpu.values_mut() {
            intervals.sort_by_key(|interval| (interval.start_ticks, interval.run_source_line));
        }
        index
    }

    pub fn describe(&self, server_pid: u32, window: &ServerProcessingWindow, hz: u64) -> Vec<ReadyContext> {
        let server = ThreadKey {pid: server_pid, tid: window.server_tid};
        let mut result = Vec::new();
        let lookback_ticks = (u128::from(hz) * u128::from(INTERRUPT_LOOKBACK_NS)
            / 1_000_000_000).min(u128::from(u64::MAX)) as u64;

        for slice in window.slices.iter().filter(|slice| slice.state == "ready") {
            let ready_event = slice.transition_line
                .and_then(|line| self.by_line.get(&line).copied())
                .filter(|event| event.class == "THREAD"
                    && event.name == "THREADY"
                    && event.thread_key() == Some(server)
                    && event.clock_ticks <= slice.start_ticks);

            // The event CPU is the CPU registering the event, not an
            // independent proof of a thread's physical placement. Require
            // agreement with the preceding observed server THRUNNING.
            let candidate_cpu = ready_event.and_then(|ready| {
                let runs = self.server_runs.get(&server)?;
                let count = runs.partition_point(|run| run.clock_ticks < ready.clock_ticks);
                let previous = runs.get(count.checked_sub(1)?)?;
                (previous.cpu == ready.cpu).then_some(ready.cpu)
            });

            let mut peer_running_events = Vec::new();
            let mut interrupt_events = Vec::new();
            let mut preceding_interrupt_events = Vec::new();
            let mut peer_running_event_count = 0;
            let mut interrupt_event_count = 0;
            let mut preceding_interrupt_event_count = 0;

            if let Some(cpu) = candidate_cpu {
                if let Some(events) = self.relevant_by_cpu.get(&cpu) {
                    let first = events.partition_point(|event| event.clock_ticks < slice.start_ticks);
                    let lookback_start = slice.start_ticks.saturating_sub(lookback_ticks);
                    let prior_first = events.partition_point(|event| event.clock_ticks < lookback_start);
                    for event in &events[prior_first..first] {
                        if is_interrupt(event) {
                            preceding_interrupt_event_count += 1;
                            if preceding_interrupt_events.len() < MAX_EVENTS_PER_KIND {
                                preceding_interrupt_events.push(ContextEvent::from_trace(event));
                            }
                        }
                    }
                    for event in &events[first..] {
                        if event.clock_ticks >= slice.end_ticks { break; }
                        if is_interrupt(event) {
                            interrupt_event_count += 1;
                            if interrupt_events.len() < MAX_EVENTS_PER_KIND {
                                interrupt_events.push(ContextEvent::from_trace(event));
                            }
                        } else if event.thread_key() != Some(server) {
                            peer_running_event_count += 1;
                            if peer_running_events.len() < MAX_EVENTS_PER_KIND {
                                peer_running_events.push(ContextEvent::from_trace(event));
                            }
                        }
                    }
                }
            }

            let mut clock_ist_running_intervals = Vec::new();
            let mut union_intervals = Vec::new();
            let mut clock_ist_interval_count = 0usize;
            if let Some(cpu) = candidate_cpu {
                for peer in self.clock_ist_by_cpu.get(&cpu).into_iter().flatten() {
                    let left = peer.start_ticks.max(slice.start_ticks);
                    let right = peer.end_ticks.min(slice.end_ticks);
                    if left < right {
                        union_intervals.push((left, right));
                        clock_ist_interval_count += 1;
                        if clock_ist_running_intervals.len() < MAX_EVENTS_PER_KIND {
                            clock_ist_running_intervals.push(ClockIstOverlap {
                                pid: peer.thread.pid,
                                tid: peer.thread.tid,
                                name: peer.name.clone(),
                                run_source_line: peer.run_source_line,
                                end_source_line: peer.end_source_line,
                                from_ticks: left,
                                to_ticks: right,
                            });
                        }
                    }
                }
            }
            let clock_ist_running_overlap_ticks = covered_ticks(union_intervals);
            debug_assert!(clock_ist_running_overlap_ticks <= slice.ticks());

            let classification = match (candidate_cpu, peer_running_event_count > 0,
                interrupt_event_count + preceding_interrupt_event_count > 0) {
                (None, _, _) => "cpu_context_unverified",
                (Some(_), true, true) => "peer_and_interrupt_events_observed",
                (Some(_), true, false) => "peer_running_event_observed",
                (Some(_), false, true) => "interrupt_event_observed",
                (Some(_), false, false) => "unresolved",
            };
            result.push(ReadyContext {
                from_ticks: slice.start_ticks,
                to_ticks: slice.end_ticks,
                state_transition_source_line: slice.transition_line,
                candidate_cpu,
                classification,
                peer_running_event_count,
                interrupt_event_count,
                preceding_interrupt_event_count,
                preceding_interrupt_lookback_ticks: lookback_ticks,
                clock_ist_running_overlap_ticks,
                clock_ist_interval_count,
                truncated: clock_ist_interval_count > clock_ist_running_intervals.len()
                    || peer_running_event_count > peer_running_events.len()
                    || interrupt_event_count > interrupt_events.len()
                    || preceding_interrupt_event_count > preceding_interrupt_events.len(),
                preceding_interrupt_events,
                clock_ist_running_intervals,
                peer_running_events,
                interrupt_events,
            });
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::server_sched::{ServerProcessingWindow, StateSlice};

    fn event(line: usize, ticks: u64, cpu: u16, class: &str, name: &str,
        pid: Option<u32>, tid: Option<u32>) -> TraceEvent {
        TraceEvent {
            source_line: line, clock_ticks: ticks, cpu, class: class.into(),
            name: name.into(), pid, tid, fields: vec![("priority".into(), "12".into())],
        }
    }

    fn ready_window(line: Option<usize>) -> ServerProcessingWindow {
        ServerProcessingWindow {
            server_tid: 1, receive_to_reply_ticks: 10,
            running_ticks: 0, ready_ticks: 10, blocked_ticks: 0,
            unobserved_ticks: 0,
            slices: vec![StateSlice {
                state: "ready", state_event: Some("THREADY".into()),
                transition_line: line, start_ticks: 110, end_ticks: 120,
            }],
        }
    }

    #[test]
    fn observes_peer_and_interrupt_without_claiming_causality() {
        let events = [
            event(1, 100, 1, "THREAD", "THRUNNING", Some(11), Some(1)),
            event(2, 110, 1, "THREAD", "THREADY", Some(11), Some(1)),
            event(3, 112, 0, "THREAD", "THRUNNING", Some(99), Some(1)),
            event(4, 113, 1, "THREAD", "THRUNNING", Some(20), Some(2)),
            event(5, 114, 1, "INT_ENTR", "0x20", None, None),
            event(6, 115, 1, "INT_EXIT", "0x20", None, None),
            event(7, 120, 1, "THREAD", "THRUNNING", Some(11), Some(1)),
        ];
        let index = ReadyContextIndex::new(&events);
        let output = index.describe(11, &ready_window(Some(2)), 1_000_000_000);
        let segment = &output[0];
        assert_eq!(segment.candidate_cpu, Some(1));
        assert_eq!(segment.classification, "peer_and_interrupt_events_observed");
        assert_eq!(segment.peer_running_event_count, 1);
        assert_eq!(segment.peer_running_events[0].source_line, 4);
        assert_eq!(segment.peer_running_events[0].priority, Some(12));
        assert_eq!(segment.interrupt_event_count, 2);
        assert_eq!(segment.interrupt_events[0].source_line, 5);
        assert!(!segment.truncated);
    }

    #[test]
    fn sparse_trace_does_not_claim_no_competition() {
        let events = [
            event(1, 100, 1, "THREAD", "THRUNNING", Some(11), Some(1)),
            event(2, 110, 1, "THREAD", "THREADY", Some(11), Some(1)),
            event(3, 120, 1, "THREAD", "THRUNNING", Some(11), Some(1)),
        ];
        let result = ReadyContextIndex::new(&events).describe(11, &ready_window(Some(2)), 1_000_000_000);
        assert_eq!(result[0].classification, "unresolved");
        assert_eq!(result[0].peer_running_event_count, 0);
    }

    #[test]
    fn cpu_mismatch_or_missing_transition_is_unverified() {
        let events = [
            event(1, 100, 0, "THREAD", "THRUNNING", Some(11), Some(1)),
            event(2, 110, 1, "THREAD", "THREADY", Some(11), Some(1)),
            event(3, 114, 1, "THREAD", "THRUNNING", Some(20), Some(2)),
        ];
        let index = ReadyContextIndex::new(&events);
        for line in [Some(2), None] {
            let r = index.describe(11, &ready_window(line), 1_000_000_000);
            assert_eq!(r[0].classification, "cpu_context_unverified");
            assert_eq!(r[0].peer_running_event_count, 0);
        }
    }

    #[test]
    fn qnx8_interrupt_delivery_preceding_ready_is_proximity_not_causality() {
        let events = [
            event(1, 95, 1, "THREAD", "THRUNNING", Some(11), Some(1)),
            event(2, 105, 1, "INTERRUPT", "INT_DELIVER", None, None),
            event(3, 110, 1, "THREAD", "THREADY", Some(11), Some(1)),
            event(4, 120, 1, "THREAD", "THRUNNING", Some(11), Some(1)),
        ];
        let index = ReadyContextIndex::new(&events);
        let result = index.describe(11, &ready_window(Some(3)), 1_000_000_000);
        let context = &result[0];
        assert_eq!(context.candidate_cpu, Some(1));
        assert_eq!(context.classification, "interrupt_event_observed");
        assert_eq!(context.interrupt_event_count, 0);
        assert_eq!(context.preceding_interrupt_event_count, 1);
        assert_eq!(context.preceding_interrupt_events[0].source_line, 2);
        assert_eq!(context.preceding_interrupt_lookback_ticks, 10_000);
    }

    #[test]
    fn bounded_clock_ist_running_overlaps_server_ready_without_adding_irq_causality() {
        let mut name = event(1, 90, 1, "PROCESS", "PROCTHREAD_NAME", Some(1), Some(6));
        name.fields = vec![("name".into(), "clock_cpu_1".into())];
        let events = [
            name,
            event(2, 100, 1, "THREAD", "THRUNNING", Some(11), Some(1)),
            event(3, 110, 1, "THREAD", "THREADY", Some(11), Some(1)),
            event(4, 112, 1, "THREAD", "THRUNNING", Some(1), Some(6)),
            event(5, 118, 1, "THREAD", "THINTR", Some(1), Some(6)),
            event(6, 120, 1, "THREAD", "THRUNNING", Some(11), Some(1)),
        ];
        let result = ReadyContextIndex::new(&events)
            .describe(11, &ready_window(Some(3)), 1_000_000_000);
        let context = &result[0];
        assert_eq!(context.clock_ist_running_overlap_ticks, 6);
        assert_eq!(context.clock_ist_interval_count, 1);
        assert_eq!(context.clock_ist_running_intervals[0].run_source_line, 4);
        assert_eq!(context.clock_ist_running_intervals[0].end_source_line, 5);
        assert_eq!(context.clock_ist_running_intervals[0].name, "clock_cpu_1");
        assert!(context.clock_ist_running_overlap_ticks < context.to_ticks - context.from_ticks);
    }

    #[test]
    fn unknown_clock_thread_state_closes_bounded_run() {
        let mut name = event(1, 90, 1, "PROCESS", "PROCTHREAD_NAME", Some(1), Some(6));
        name.fields = vec![("name".into(), "clock_cpu_1".into())];
        let events = [
            name,
            event(2, 100, 1, "THREAD", "THRUNNING", Some(11), Some(1)),
            event(3, 110, 1, "THREAD", "THREADY", Some(11), Some(1)),
            event(4, 111, 1, "THREAD", "THRUNNING", Some(1), Some(6)),
            event(5, 113, 1, "THREAD", "THFUTURE_STATE", Some(1), Some(6)),
            event(6, 120, 1, "THREAD", "THRUNNING", Some(11), Some(1)),
        ];
        let got = ReadyContextIndex::new(&events)
            .describe(11, &ready_window(Some(3)), 1_000_000_000);
        assert_eq!(got[0].clock_ist_running_overlap_ticks, 2);
        assert_eq!(got[0].clock_ist_running_intervals[0].end_source_line, 5);
    }

    #[test]
    fn uncovered_clock_run_or_wrong_cpu_does_not_fabricate_overlap() {
        let mut name = event(1, 90, 1, "PROCESS", "PROCTHREAD_NAME", Some(1), Some(6));
        name.fields = vec![("name".into(), "clock_cpu_1".into())];
        let events = [
            name,
            event(2, 100, 1, "THREAD", "THRUNNING", Some(11), Some(1)),
            event(3, 110, 1, "THREAD", "THREADY", Some(11), Some(1)),
            event(4, 112, 0, "THREAD", "THRUNNING", Some(1), Some(6)),
            event(5, 118, 0, "THREAD", "THINTR", Some(1), Some(6)),
            event(6, 120, 1, "THREAD", "THRUNNING", Some(11), Some(1)),
        ];
        let result = ReadyContextIndex::new(&events)
            .describe(11, &ready_window(Some(3)), 1_000_000_000);
        assert_eq!(result[0].clock_ist_running_overlap_ticks, 0);
        assert!(result[0].clock_ist_running_intervals.is_empty());
    }

}