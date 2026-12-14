//! Observed server thread state during a QNX IPC receive-to-reply window.
//!
//! This is a *state accounting* module, not a priority inversion detector.
//! Only observed QNX THREAD transitions can establish RUNNING/READY/BLOCKED.
//! Gaps before the first observed state are explicitly UNOBSERVED.

use crate::ipc::IpcExchange;
use di_model::{ThreadKey, ThreadState, TraceEvent};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct StateSlice {
    pub state: &'static str,
    pub state_event: Option<String>,
    pub transition_line: Option<usize>,
    pub start_ticks: u64,
    pub end_ticks: u64,
}

impl StateSlice {
    pub fn ticks(&self) -> u64 {
        self.end_ticks - self.start_ticks
    }
}

#[derive(Clone, Debug)]
pub struct ServerProcessingWindow {
    pub server_tid: u32,
    pub receive_to_reply_ticks: u64,
    pub running_ticks: u64,
    pub ready_ticks: u64,
    pub blocked_ticks: u64,
    pub unobserved_ticks: u64,
    pub slices: Vec<StateSlice>,
}

impl ServerProcessingWindow {
    pub fn fully_observed(&self) -> bool {
        self.unobserved_ticks == 0
    }
}

#[derive(Clone, Debug)]
struct Transition {
    tick: u64,
    state: Option<ThreadState>,
    name: String,
    line: usize,
}

pub struct SchedulerIndex {
    transitions: BTreeMap<ThreadKey, Vec<Transition>>,
    reply_callers: BTreeMap<usize, ThreadKey>,
}

fn state_category(state: Option<ThreadState>) -> &'static str {
    match state {
        Some(ThreadState::Running) => "running",
        Some(ThreadState::Ready) => "ready",
        Some(ThreadState::SendBlocked)
        | Some(ThreadState::ReplyBlocked)
        | Some(ThreadState::ReceiveBlocked)
        | Some(ThreadState::Sleeping)
        | Some(ThreadState::OtherBlocked) => "blocked",
        None => "unobserved",
    }
}

impl SchedulerIndex {
    pub fn new(events: &[TraceEvent]) -> Result<Self, String> {
        let mut transitions: BTreeMap<ThreadKey, Vec<Transition>> = BTreeMap::new();
        let mut reply_callers = BTreeMap::new();
        let mut running_by_cpu: BTreeMap<u16, ThreadKey> = BTreeMap::new();
        let mut previous_tick = None;

        for event in events {
            if previous_tick.is_some_and(|previous| event.clock_ticks < previous) {
                return Err(format!(
                    "kernel trace timestamps out of order at line {}",
                    event.source_line
                ));
            }
            previous_tick = Some(event.clock_ticks);

            if event.class == "THREAD" && event.name.starts_with("TH") {
                if let Some(key) = event.thread_key() {
                    let state = ThreadState::from_qnx_event(&event.name);
                    // A different or unknown thread transition invalidates
                    // the old RUNNING assumption. Never carry it forward.
                    if state == Some(ThreadState::Running) {
                        running_by_cpu.insert(event.cpu, key);
                    } else if running_by_cpu.get(&event.cpu) == Some(&key) {
                        running_by_cpu.remove(&event.cpu);
                    }
                    transitions.entry(key).or_default().push(Transition {
                        tick: event.clock_ticks,
                        state,
                        name: event.name.clone(),
                        line: event.source_line,
                    });
                }
            } else if event.class == "KER_CALL" && event.name.starts_with("MSG_REPLYV/") {
                if let Some(thread) = running_by_cpu.get(&event.cpu).copied() {
                    reply_callers.insert(event.source_line, thread);
                }
            }
        }

        Ok(Self {
            transitions,
            reply_callers,
        })
    }

    pub fn processing_window(
        &self,
        exchange: &IpcExchange,
    ) -> Result<ServerProcessingWindow, String> {
        if !exchange.caller_pid_observed {
            return Err("reply caller process was not independently observed".to_owned());
        }
        let server_pid = exchange
            .server_pid
            .ok_or("exchange has no receiving server PID")?;
        let caller = self
            .reply_callers
            .get(&exchange.reply_call_line)
            .ok_or("no observed running thread for reply syscall")?;

        if caller.pid != server_pid {
            return Err(format!(
                "reply caller PID {} disagrees with receiving server PID {}",
                caller.pid, server_pid
            ));
        }
        if exchange.reply_call_ticks < exchange.receive_ticks {
            return Err("reply syscall preceded receive".to_owned());
        }

        let changes = self
            .transitions
            .get(caller)
            .ok_or("server thread has no observed state transitions")?;
        let begin = exchange.receive_ticks;
        let end = exchange.reply_call_ticks;

        let mut index = changes.partition_point(|transition| transition.tick <= begin);
        let mut current = if index > 0 {
            Some(&changes[index - 1])
        } else {
            None
        };
        let mut cursor = begin;
        let mut window = ServerProcessingWindow {
            server_tid: caller.tid,
            receive_to_reply_ticks: end - begin,
            running_ticks: 0,
            ready_ticks: 0,
            blocked_ticks: 0,
            unobserved_ticks: 0,
            slices: Vec::new(),
        };

        while cursor < end {
            let boundary = changes.get(index).map_or(end, |transition| transition.tick.min(end));
            if boundary > cursor {
                let (category, name, line) = match current {
                    Some(transition) => (
                        state_category(transition.state),
                        Some(transition.name.clone()),
                        Some(transition.line),
                    ),
                    None => ("unobserved", None, None),
                };
                let duration = boundary - cursor;
                match category {
                    "running" => window.running_ticks += duration,
                    "ready" => window.ready_ticks += duration,
                    "blocked" => window.blocked_ticks += duration,
                    _ => window.unobserved_ticks += duration,
                }
                window.slices.push(StateSlice {
                    state: category,
                    state_event: name,
                    transition_line: line,
                    start_ticks: cursor,
                    end_ticks: boundary,
                });
            }
            cursor = boundary;
            if let Some(transition) = changes.get(index) {
                if transition.tick <= cursor {
                    current = Some(transition);
                    index += 1;
                }
            }
        }
        debug_assert_eq!(
            window.running_ticks + window.ready_ticks + window.blocked_ticks + window.unobserved_ticks,
            window.receive_to_reply_ticks
        );
        Ok(window)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::reconstruct_ipc;
    use di_trace_adapter::parse_traceprinter;

    fn event(line: usize, tick: u64, class: &str, name: &str, pid: Option<u32>, tid: Option<u32>) -> TraceEvent {
        TraceEvent {
            source_line: line,
            clock_ticks: tick,
            cpu: 0,
            class: class.into(),
            name: name.into(),
            pid,
            tid,
            fields: if class == "COMM" || class == "KER_CALL" {
                vec![("rcvid".into(), "0x1".into())]
            } else {
                Vec::new()
            },
        }
    }

    #[test]
    fn ready_time_is_not_misclassified_as_running() {
        let events = [
            event(1, 10, "COMM", "SND_MESSAGE", Some(11), None),
            event(2, 12, "THREAD", "THRUNNING", Some(11), Some(3)),
            event(3, 15, "COMM", "REC_MESSAGE", Some(11), None),
            event(4, 20, "THREAD", "THREADY", Some(11), Some(3)),
            event(5, 30, "THREAD", "THRUNNING", Some(11), Some(3)),
            event(6, 50, "KER_CALL", "MSG_REPLYV/15", None, None),
        ];
        let ipc = reconstruct_ipc(&events);
        let index = SchedulerIndex::new(&events).unwrap();
        let window = index.processing_window(&ipc.reply_calls[0]).unwrap();
        assert_eq!(window.server_tid, 3);
        assert_eq!(window.receive_to_reply_ticks, 35);
        assert_eq!(window.running_ticks, 25);
        assert_eq!(window.ready_ticks, 10);
        assert_eq!(window.blocked_ticks, 0);
        assert_eq!(window.unobserved_ticks, 0);
        assert!(window.fully_observed());
        assert_eq!(window.slices[1].transition_line, Some(4));
    }

    #[test]
    fn no_initial_state_means_unobserved_not_running() {
        let events = [
            event(1, 10, "COMM", "SND_MESSAGE", Some(11), None),
            event(2, 15, "COMM", "REC_MESSAGE", Some(11), None),
            event(3, 35, "THREAD", "THRUNNING", Some(11), Some(3)),
            event(4, 50, "KER_CALL", "MSG_REPLYV/15", None, None),
        ];
        let ipc = reconstruct_ipc(&events);
        let index = SchedulerIndex::new(&events).unwrap();
        let window = index.processing_window(&ipc.reply_calls[0]).unwrap();
        assert_eq!(window.unobserved_ticks, 20);
        assert_eq!(window.running_ticks, 15);
        assert!(!window.fully_observed());
    }

    #[test]
    fn unknown_thread_transition_marks_uncertainty_not_cpu_work() {
        let events = [
            event(1, 10, "COMM", "SND_MESSAGE", Some(11), None),
            event(2, 12, "THREAD", "THRUNNING", Some(11), Some(3)),
            event(3, 15, "COMM", "REC_MESSAGE", Some(11), None),
            event(4, 20, "THREAD", "THFUTURE_STATE", Some(11), Some(3)),
            event(5, 35, "THREAD", "THRUNNING", Some(11), Some(3)),
            event(6, 50, "KER_CALL", "MSG_REPLYV/15", None, None),
        ];
        let ipc = reconstruct_ipc(&events);
        let index = SchedulerIndex::new(&events).unwrap();
        let window = index.processing_window(&ipc.reply_calls[0]).unwrap();
        assert_eq!(window.running_ticks, 20);
        assert_eq!(window.unobserved_ticks, 15);
        assert_eq!(window.slices[1].state, "unobserved");
        assert!(!window.fully_observed());
    }

    #[test]
    fn rejects_out_of_order_kernel_events() {
        let events = [
            event(1, 20, "THREAD", "THREADY", Some(11), Some(3)),
            event(2, 10, "THREAD", "THRUNNING", Some(11), Some(3)),
        ];
        assert!(SchedulerIndex::new(&events).is_err());
    }

    #[test]
    fn real_qnx_capture_excerpts_preserve_ready_transitions() {
        let nominal = parse_traceprinter(
            include_str!("../../../fixtures/clock-validation-20261119/baseline.real-excerpt.txt").as_bytes(),
        ).unwrap();
        let degraded = parse_traceprinter(
            include_str!("../../../fixtures/scheduler-20261119/degraded-first-four.real-excerpt.txt").as_bytes(),
        ).unwrap();
        let mut normal_ready = 0u64;
        let mut slow_ready = 0u64;

        for (degraded_run, trace) in [(false, &nominal), (true, &degraded)] {
            let index = SchedulerIndex::new(&trace.events).unwrap();
            let ipc = reconstruct_ipc(&trace.events);
            let replies: Vec<_> = ipc.reply_calls.iter()
                .filter(|reply| reply.server_pid == Some(1_032_216))
                .collect();
            assert_eq!(replies.len(), 4);
            for reply in replies {
                let window = index.processing_window(reply).unwrap();
                assert!(window.fully_observed());
                assert_eq!(
                    window.running_ticks + window.ready_ticks + window.blocked_ticks,
                    window.receive_to_reply_ticks
                );
                if !degraded_run {
                    normal_ready += window.ready_ticks;
                } else {
                    slow_ready += window.ready_ticks;
                }
            }
        }
        assert!(slow_ready > normal_ready);
    }
}