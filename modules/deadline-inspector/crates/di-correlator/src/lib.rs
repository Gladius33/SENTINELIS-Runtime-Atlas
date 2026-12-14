#![forbid(unsafe_code)]
//! Reconstructs only intervals bounded by observed transitions.
//! No last-state closure or clock conversion is inferred.

use di_model::{ThreadInterval, ThreadKey, ThreadState, TraceEvent, TraceWarning};
use std::collections::BTreeMap;

pub mod ipc;
pub mod server_ipc;
pub mod server_sched;
pub mod ready_context;

#[derive(Debug, Default)]
pub struct Timeline {
    pub intervals: Vec<ThreadInterval>,
    pub open_states: Vec<(ThreadKey, ThreadState, u64, usize)>,
    pub warnings: Vec<TraceWarning>,
    pub observed_transitions: usize,
}

pub fn reconstruct_thread_states(events: &[TraceEvent]) -> Timeline {
    let mut result = Timeline::default();
    let mut active: BTreeMap<ThreadKey, (ThreadState, u64, usize)> = BTreeMap::new();

    for event in events {
        if event.class != "THREAD" {
            continue;
        }
        let Some(state) = ThreadState::from_qnx_event(&event.name) else {
            continue;
        };
        let Some(thread) = event.thread_key() else {
            result.warnings.push(TraceWarning {
                source_line: event.source_line,
                explanation: format!("{} without pid/tid", event.name),
            });
            continue;
        };

        result.observed_transitions += 1;
        if let Some((previous, start, start_line)) = active.remove(&thread) {
            if event.clock_ticks < start {
                result.warnings.push(TraceWarning {
                    source_line: event.source_line,
                    explanation: format!(
                        "Clock regression on pid {} tid {}; interval discarded",
                        thread.pid, thread.tid
                    ),
                });
            } else {
                result.intervals.push(ThreadInterval {
                    thread,
                    state: previous,
                    start_ticks: start,
                    end_ticks: event.clock_ticks,
                    start_line,
                    end_line: event.source_line,
                });
            }
        }
        active.insert(thread, (state, event.clock_ticks, event.source_line));
    }

    result.open_states = active
        .into_iter()
        .map(|(key, (state, ticks, line))| (key, state, ticks, line))
        .collect();
    result
        .intervals
        .sort_by_key(|interval| (interval.start_ticks, interval.start_line));
    result
}

pub fn longest_ipc_waits(timeline: &Timeline, limit: usize) -> Vec<ThreadInterval> {
    let mut waits: Vec<_> = timeline
        .intervals
        .iter()
        .filter(|interval| interval.state.is_ipc_wait())
        .cloned()
        .collect();
    waits.sort_by_key(|interval| std::cmp::Reverse(interval.duration_ticks()));
    waits.truncate(limit);
    waits
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thread_event(line: usize, ticks: u64, name: &str, tid: Option<u32>) -> TraceEvent {
        TraceEvent {
            source_line: line,
            clock_ticks: ticks,
            cpu: 0,
            class: "THREAD".to_string(),
            name: name.to_string(),
            pid: Some(42),
            tid,
            fields: vec![],
        }
    }

    #[test]
    fn observes_bounded_intervals_without_guessing_the_last_end() {
        let events = [
            thread_event(1, 100, "THREADY", Some(1)),
            thread_event(2, 110, "THRUNNING", Some(1)),
            thread_event(3, 125, "THREPLY", Some(1)),
        ];
        let timeline = reconstruct_thread_states(&events);
        assert_eq!(timeline.intervals.len(), 2);
        assert_eq!(timeline.intervals[0].duration_ticks(), 10);
        assert_eq!(timeline.intervals[1].duration_ticks(), 15);
        assert_eq!(timeline.open_states.len(), 1);
    }

    #[test]
    fn ranks_only_observed_ipc_blocking_windows() {
        let events = [
            thread_event(1, 100, "THSEND", Some(1)),
            thread_event(2, 130, "THREADY", Some(1)),
            thread_event(3, 135, "THRUNNING", Some(1)),
        ];
        let timeline = reconstruct_thread_states(&events);
        let waits = longest_ipc_waits(&timeline, 3);
        assert_eq!(waits.len(), 1);
        assert_eq!(waits[0].duration_ticks(), 30);
        assert_eq!(waits[0].start_line, 1);
        assert_eq!(waits[0].end_line, 2);
    }

    #[test]
    fn skips_invalid_timing_and_missing_thread_ids() {
        let events = [
            thread_event(1, 100, "THREADY", Some(1)),
            thread_event(2, 90, "THRUNNING", Some(1)),
            thread_event(3, 110, "THREPLY", None),
        ];
        let timeline = reconstruct_thread_states(&events);
        assert!(timeline.intervals.is_empty());
        assert_eq!(timeline.warnings.len(), 2);
    }
}
