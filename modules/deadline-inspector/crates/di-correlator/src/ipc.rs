#![forbid(unsafe_code)]
//! QNX IPC correlation backed by observed server PID + receiver ID.
//!
//! QNX rcvid is **not globally unique** across servers. A receiver can also
//! complete an exchange with MsgError() instead of MsgReply().
//! A trace event is evidence of an observed kernel action, not proof that
//! a reply reached an application or that a deadline was met.

use di_model::{ThreadKey, TraceEvent, TraceWarning};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
struct ScopedId {
    server_pid: Option<u32>,
    rcvid: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IpcExchange {
    pub server_pid: Option<u32>,
    pub rcvid: u32,
    pub sender_observation_line: usize,
    pub receiver_observation_line: usize,
    pub reply_call_line: usize,
    pub send_ticks: u64,
    pub receive_ticks: u64,
    pub reply_call_ticks: u64,
    /// The process executing the syscall was previously observed running
    /// on this CPU with the same PID as the receiving server.
    pub caller_pid_observed: bool,
}

impl IpcExchange {
    pub fn send_to_receive_ticks(&self) -> u64 {
        self.receive_ticks - self.send_ticks
    }

    pub fn receive_to_reply_call_ticks(&self) -> u64 {
        self.reply_call_ticks - self.receive_ticks
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IpcErrorCompletion {
    pub server_pid: Option<u32>,
    pub rcvid: u32,
    pub send_line: usize,
    pub receive_line: usize,
    pub error_call_line: usize,
    pub error_code: Option<u32>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PendingExchange {
    pub server_pid: Option<u32>,
    pub rcvid: u32,
    pub send_line: usize,
    pub receive_line: Option<usize>,
}

#[derive(Default, Debug)]
pub struct IpcCorrelations {
    /// Complete chain through *entry* into MsgReplyv(), not delivery proof.
    pub reply_calls: Vec<IpcExchange>,
    /// A received message answered with MsgError(), not a successful reply.
    pub error_calls: Vec<IpcErrorCompletion>,
    pub pending: Vec<PendingExchange>,
    pub warnings: Vec<TraceWarning>,
    pub discarded_ambiguous: usize,
    /// Reply syscalls whose server PID could not be confirmed from THRUNNING.
    pub unverified_caller_context: usize,
}

#[derive(Clone, Debug)]
struct Partial {
    send_line: usize,
    send_ticks: u64,
    receive: Option<(usize, u64)>,
}

fn numeric_field(event: &TraceEvent, key: &str) -> Option<u32> {
    let raw = event
        .fields
        .iter()
        .find(|(field, _)| field == key)?
        .1
        .as_str();
    if let Some(hex) = raw.strip_prefix("0x") {
        u32::from_str_radix(hex, 16).ok()
    } else {
        raw.parse::<u32>().ok()
    }
}

fn warn(result: &mut IpcCorrelations, source_line: usize, explanation: String) {
    result.warnings.push(TraceWarning {
        source_line,
        explanation,
    });
}

fn find_terminal_key(
    rcvid: u32,
    running: Option<ThreadKey>,
    active: &BTreeMap<ScopedId, Partial>,
    ambiguous: &BTreeSet<ScopedId>,
) -> Result<Option<ScopedId>, ()> {
    if let Some(thread) = running {
        let exact = ScopedId {
            server_pid: Some(thread.pid),
            rcvid,
        };
        if active.contains_key(&exact) || ambiguous.contains(&exact) {
            return Ok(Some(exact));
        }
        // Allows older synthetic fixtures that omit COMM pid, but does not
        // guess a different named server when the observed PID disagrees.
        let no_pid = ScopedId {
            server_pid: None,
            rcvid,
        };
        return Ok(
            (active.contains_key(&no_pid) || ambiguous.contains(&no_pid))
                .then_some(no_pid),
        );
    }

    let mut candidates = active
        .keys()
        .chain(ambiguous.iter())
        .filter(|key| key.rcvid == rcvid)
        .copied();
    let first = candidates.next();
    if candidates.next().is_some() {
        Err(())
    } else {
        Ok(first)
    }
}

pub fn reconstruct_ipc(events: &[TraceEvent]) -> IpcCorrelations {
    let mut result = IpcCorrelations::default();
    let mut active: BTreeMap<ScopedId, Partial> = BTreeMap::new();
    let mut ambiguous: BTreeSet<ScopedId> = BTreeSet::new();
    let mut running_by_cpu: BTreeMap<u16, ThreadKey> = BTreeMap::new();

    for event in events {
        if event.class == "THREAD" && event.name == "THRUNNING" {
            if let Some(thread) = event.thread_key() {
                running_by_cpu.insert(event.cpu, thread);
            }
        }

        let is_send = event.class == "COMM" && event.name == "SND_MESSAGE";
        let is_receive = event.class == "COMM" && event.name == "REC_MESSAGE";
        let is_reply = event.class == "KER_CALL" && event.name.starts_with("MSG_REPLYV/");
        let is_error = event.class == "KER_CALL" && event.name.starts_with("MSG_ERROR/");

        if !is_send && !is_receive && !is_reply && !is_error {
            continue;
        }

        let Some(id) = numeric_field(event, "rcvid").filter(|id| *id > 0) else {
            warn(
                &mut result,
                event.source_line,
                format!("{} without a usable nonzero rcvid", event.name),
            );
            continue;
        };

        if is_send || is_receive {
            let key = ScopedId {
                server_pid: event.pid,
                rcvid: id,
            };

            if ambiguous.contains(&key) {
                // The key stays quarantined until its terminal syscall.
                continue;
            }

            if is_send {
                if active.remove(&key).is_some() {
                    ambiguous.insert(key);
                    result.discarded_ambiguous += 1;
                    warn(
                        &mut result,
                        event.source_line,
                        format!(
                            "duplicate send before completion for server {:?}, rcvid 0x{id:x}",
                            key.server_pid
                        ),
                    );
                } else {
                    active.insert(
                        key,
                        Partial {
                            send_line: event.source_line,
                            send_ticks: event.clock_ticks,
                            receive: None,
                        },
                    );
                }
                continue;
            }

            let mut invalid = None;
            match active.get_mut(&key) {
                Some(partial) if partial.receive.is_some() => {
                    invalid = Some("duplicate receive");
                }
                Some(partial) if event.clock_ticks < partial.send_ticks => {
                    invalid = Some("receive precedes send");
                }
                Some(partial) => {
                    partial.receive = Some((event.source_line, event.clock_ticks));
                }
                None => {
                    warn(
                        &mut result,
                        event.source_line,
                        format!(
                            "receive without an observed send for server {:?}, rcvid 0x{id:x}",
                            key.server_pid
                        ),
                    );
                }
            }
            if let Some(reason) = invalid {
                active.remove(&key);
                ambiguous.insert(key);
                result.discarded_ambiguous += 1;
                warn(
                    &mut result,
                    event.source_line,
                    format!(
                        "{reason} for server {:?}, rcvid 0x{id:x}",
                        key.server_pid
                    ),
                );
            }
            continue;
        }

        let running = running_by_cpu.get(&event.cpu).copied();
        let selected = find_terminal_key(id, running, &active, &ambiguous);
        let key = match selected {
            Ok(Some(key)) => key,
            Ok(None) => {
                warn(
                    &mut result,
                    event.source_line,
                    format!("terminal syscall without matching send for rcvid 0x{id:x}"),
                );
                continue;
            }
            Err(()) => {
                warn(
                    &mut result,
                    event.source_line,
                    format!(
                        "ambiguous terminal syscall: multiple servers use rcvid 0x{id:x}"
                    ),
                );
                continue;
            }
        };

        if ambiguous.remove(&key) {
            continue;
        }
        let Some(partial) = active.remove(&key) else {
            continue;
        };

        let Some((receive_line, receive_ticks)) = partial.receive else {
            warn(
                &mut result,
                event.source_line,
                format!("terminal syscall before observed receive for rcvid 0x{id:x}"),
            );
            continue;
        };

        if receive_ticks > event.clock_ticks {
            warn(
                &mut result,
                event.source_line,
                format!("clock regression before terminal syscall for rcvid 0x{id:x}"),
            );
            continue;
        }

        let confirmed_pid = running
            .is_some_and(|thread| Some(thread.pid) == key.server_pid);
        if is_reply {
            if !confirmed_pid {
                result.unverified_caller_context += 1;
            }
            result.reply_calls.push(IpcExchange {
                server_pid: key.server_pid,
                rcvid: id,
                sender_observation_line: partial.send_line,
                receiver_observation_line: receive_line,
                reply_call_line: event.source_line,
                send_ticks: partial.send_ticks,
                receive_ticks,
                reply_call_ticks: event.clock_ticks,
                caller_pid_observed: confirmed_pid,
            });
        } else {
            result.error_calls.push(IpcErrorCompletion {
                server_pid: key.server_pid,
                rcvid: id,
                send_line: partial.send_line,
                receive_line,
                error_call_line: event.source_line,
                error_code: numeric_field(event, "err"),
            });
        }
    }

    result.pending = active
        .into_iter()
        .map(|(key, partial)| PendingExchange {
            server_pid: key.server_pid,
            rcvid: key.rcvid,
            send_line: partial.send_line,
            receive_line: partial.receive.map(|(line, _)| line),
        })
        .collect();
    for key in ambiguous {
        warn(
            &mut result,
            0,
            format!(
                "ambiguous chain never safely closed: server {:?}, rcvid 0x{:x}",
                key.server_pid, key.rcvid
            ),
        );
    }
    result.reply_calls.sort_by_key(|call| call.reply_call_line);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(
        line: usize,
        tick: u64,
        cpu: u16,
        class: &str,
        name: &str,
        pid: Option<u32>,
        id: Option<&str>,
    ) -> TraceEvent {
        let fields = id.map_or_else(Vec::new, |value| {
            vec![("rcvid".to_string(), value.to_string())]
        });
        TraceEvent {
            source_line: line,
            clock_ticks: tick,
            cpu,
            class: class.to_owned(),
            name: name.to_owned(),
            pid,
            tid: if class == "THREAD" { Some(1) } else { None },
            fields,
        }
    }

    #[test]
    fn pairs_a_complete_unscoped_synthetic_exchange() {
        let events = [
            event(1, 100, 0, "COMM", "SND_MESSAGE", None, Some("0x4f")),
            event(2, 115, 0, "COMM", "REC_MESSAGE", None, Some("0x4f")),
            event(3, 160, 0, "KER_CALL", "MSG_REPLYV/15", None, Some("0x4f")),
        ];
        let result = reconstruct_ipc(&events);
        assert_eq!(result.reply_calls.len(), 1);
        assert_eq!(result.reply_calls[0].send_to_receive_ticks(), 15);
        assert_eq!(result.reply_calls[0].receive_to_reply_call_ticks(), 45);
        assert!(!result.reply_calls[0].caller_pid_observed);
        assert_eq!(result.unverified_caller_context, 1);
    }

    #[test]
    fn separate_servers_can_use_same_rcvid_concurrently() {
        let events = [
            event(1, 100, 0, "COMM", "SND_MESSAGE", Some(10), Some("9")),
            event(2, 101, 1, "COMM", "SND_MESSAGE", Some(20), Some("9")),
            event(3, 110, 0, "COMM", "REC_MESSAGE", Some(10), Some("9")),
            event(4, 111, 1, "COMM", "REC_MESSAGE", Some(20), Some("9")),
            event(5, 112, 1, "THREAD", "THRUNNING", Some(20), None),
            event(6, 120, 1, "KER_CALL", "MSG_REPLYV/15", None, Some("9")),
            event(7, 122, 0, "THREAD", "THRUNNING", Some(10), None),
            event(8, 130, 0, "KER_CALL", "MSG_REPLYV/15", None, Some("9")),
        ];
        let result = reconstruct_ipc(&events);
        assert_eq!(result.reply_calls.len(), 2);
        assert_eq!(result.discarded_ambiguous, 0);
        assert!(result.reply_calls.iter().all(|x| x.caller_pid_observed));
        assert_eq!(result.reply_calls[0].server_pid, Some(20));
        assert_eq!(result.reply_calls[1].server_pid, Some(10));
    }

    #[test]
    fn message_error_closes_a_chain_without_a_successful_reply() {
        let events = [
            event(1, 10, 0, "COMM", "SND_MESSAGE", Some(20), Some("3")),
            event(2, 20, 0, "COMM", "REC_MESSAGE", Some(20), Some("3")),
            event(3, 25, 0, "THREAD", "THRUNNING", Some(20), None),
            event(4, 30, 0, "KER_CALL", "MSG_ERROR/13", None, Some("3")),
            event(5, 40, 0, "COMM", "SND_MESSAGE", Some(20), Some("3")),
            event(6, 50, 0, "COMM", "REC_MESSAGE", Some(20), Some("3")),
            event(7, 60, 0, "KER_CALL", "MSG_REPLYV/15", None, Some("3")),
        ];
        let result = reconstruct_ipc(&events);
        assert_eq!(result.error_calls.len(), 1);
        assert_eq!(result.reply_calls.len(), 1);
        assert_eq!(result.discarded_ambiguous, 0);
        assert!(result.pending.is_empty());
    }

    #[test]
    fn ambiguous_rcvid_with_no_context_is_not_guessed() {
        let events = [
            event(1, 10, 0, "COMM", "SND_MESSAGE", Some(10), Some("9")),
            event(2, 11, 1, "COMM", "SND_MESSAGE", Some(20), Some("9")),
            event(3, 20, 0, "COMM", "REC_MESSAGE", Some(10), Some("9")),
            event(4, 21, 1, "COMM", "REC_MESSAGE", Some(20), Some("9")),
            event(5, 30, 0, "KER_CALL", "MSG_REPLYV/15", None, Some("9")),
        ];
        let result = reconstruct_ipc(&events);
        assert!(result.reply_calls.is_empty());
        assert_eq!(result.pending.len(), 2);
        assert_eq!(result.warnings.len(), 1);
    }

    #[test]
    fn duplicate_server_key_is_quarantined() {
        let events = [
            event(1, 10, 0, "COMM", "SND_MESSAGE", Some(10), Some("9")),
            event(2, 15, 0, "COMM", "SND_MESSAGE", Some(10), Some("9")),
            event(3, 20, 0, "COMM", "REC_MESSAGE", Some(10), Some("9")),
            event(4, 30, 0, "KER_CALL", "MSG_REPLYV/15", None, Some("9")),
        ];
        let result = reconstruct_ipc(&events);
        assert!(result.reply_calls.is_empty());
        assert_eq!(result.discarded_ambiguous, 1);
    }

    #[test]
    fn clipped_chain_remains_pending() {
        let events = [
            event(1, 10, 0, "COMM", "SND_MESSAGE", Some(42), Some("9")),
            event(2, 20, 0, "COMM", "REC_MESSAGE", Some(42), Some("9")),
        ];
        let result = reconstruct_ipc(&events);
        assert!(result.reply_calls.is_empty());
        assert_eq!(result.pending.len(), 1);
        assert_eq!(result.pending[0].receive_line, Some(2));
    }

    #[test]
    fn real_qnx_trace_extract_covers_parallel_servers_and_msgerror() {
        use di_trace_adapter::parse_traceprinter;
        let text = include_str!("../../../fixtures/traceprinter/qnx8-20261119-reduced.txt");
        let parsed = parse_traceprinter(text.as_bytes()).expect("fixture readable");
        assert!(parsed.warnings.is_empty());
        let result = reconstruct_ipc(&parsed.events);
        assert_eq!(result.reply_calls.len(), 2);
        assert_eq!(result.error_calls.len(), 1);
        assert!(result.pending.is_empty());
        assert_eq!(result.discarded_ambiguous, 0);
    }
}
