//! Aggregate the observed request path to a *specific* QNX receiving server.
//!
//! Evidence: COMM:SND_MESSAGE → COMM:REC_MESSAGE → entry into MSG_REPLYV.
//! Unverified reply caller context, MsgError outcomes, and open chains
//! are counted separately; none are fabricated into successful responses.

use crate::ipc::{IpcCorrelations, IpcExchange};

#[derive(Clone, Debug, PartialEq)]
pub struct TickDistribution {
    pub samples: usize,
    pub min_ticks: u64,
    pub p50_ticks: u64,
    pub p95_ticks: u64,
    pub p99_ticks: u64,
    pub max_ticks: u64,
    pub mean_ticks: f64,
}

impl TickDistribution {
    fn from_samples(samples: impl Iterator<Item = u64>) -> Option<Self> {
        let mut values: Vec<_> = samples.collect();
        if values.is_empty() {
            return None;
        }
        values.sort_unstable();
        let n = values.len();
        let nearest_rank = |percent: usize| -> u64 {
            values[(n * percent).div_ceil(100) - 1]
        };
        Some(Self {
            samples: n,
            min_ticks: values[0],
            p50_ticks: nearest_rank(50),
            p95_ticks: nearest_rank(95),
            p99_ticks: nearest_rank(99),
            max_ticks: values[n - 1],
            mean_ticks: values.iter().map(|v| *v as f64).sum::<f64>() / n as f64,
        })
    }

    /// Converts an interval between two kernel events using a trace header's
    /// declared clock frequency. This is NOT application-clock alignment.
    pub fn mean_ms(&self, cycles_per_second: u64) -> Option<f64> {
        (cycles_per_second > 0)
            .then(|| self.mean_ticks * 1000.0 / cycles_per_second as f64)
    }

    pub fn p95_ms(&self, cycles_per_second: u64) -> Option<f64> {
        (cycles_per_second > 0)
            .then(|| self.p95_ticks as f64 * 1000.0 / cycles_per_second as f64)
    }
}

#[derive(Clone, Debug)]
pub struct ServerIpcSummary {
    pub server_pid: u32,
    /// Verified = reply-call origin matched running thread with server PID.
    /// Does not imply that MsgReply completed successfully.
    pub verified_reply_calls: usize,
    pub unverified_reply_calls: usize,
    pub error_calls: usize,
    pub partial_chains: usize,
    pub send_to_receive: Option<TickDistribution>,
    pub receive_to_reply_call: Option<TickDistribution>,
    pub send_to_reply_call: Option<TickDistribution>,
    pub slowest_verified: Vec<IpcExchange>,
}

pub fn summarize_server_ipc(
    correlations: &IpcCorrelations,
    server_pid: u32,
    limit: usize,
) -> ServerIpcSummary {
    let mut verified: Vec<_> = correlations
        .reply_calls
        .iter()
        .filter(|reply| reply.server_pid == Some(server_pid) && reply.caller_pid_observed)
        .cloned()
        .collect();
    let unverified = correlations
        .reply_calls
        .iter()
        .filter(|reply| reply.server_pid == Some(server_pid) && !reply.caller_pid_observed)
        .count();
    let errors = correlations
        .error_calls
        .iter()
        .filter(|error| error.server_pid == Some(server_pid))
        .count();
    let partial = correlations
        .pending
        .iter()
        .filter(|pending| pending.server_pid == Some(server_pid))
        .count();

    let send_to_receive = TickDistribution::from_samples(
        verified.iter().map(IpcExchange::send_to_receive_ticks),
    );
    let receive_to_reply_call = TickDistribution::from_samples(
        verified.iter().map(IpcExchange::receive_to_reply_call_ticks),
    );
    let send_to_reply_call = TickDistribution::from_samples(
        verified
            .iter()
            .map(|reply| reply.reply_call_ticks - reply.send_ticks),
    );
    let count = verified.len();
    verified.sort_by_key(|reply| {
        (
            std::cmp::Reverse(reply.reply_call_ticks - reply.send_ticks),
            reply.sender_observation_line,
        )
    });
    verified.truncate(limit);

    ServerIpcSummary {
        server_pid,
        verified_reply_calls: count,
        unverified_reply_calls: unverified,
        error_calls: errors,
        partial_chains: partial,
        send_to_receive,
        receive_to_reply_call,
        send_to_reply_call,
        slowest_verified: verified,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ipc::reconstruct_ipc;
    use di_model::TraceEvent;
    use di_trace_adapter::parse_traceprinter;

    fn parse_reconstruct(input: &str) -> IpcCorrelations {
        let parsed = parse_traceprinter(input.as_bytes()).unwrap();
        assert!(parsed.warnings.is_empty());
        reconstruct_ipc(&parsed.events)
    }

    #[test]
    fn uses_selected_original_qnx_8_baseline_kernel_events() {
        let source = include_str!("../../../fixtures/traceprinter/qnx8-ipc-baseline.real-excerpt.txt");
        let ipc = parse_reconstruct(source);
        let focused = summarize_server_ipc(&ipc, 1789976, 2);
        assert_eq!(focused.verified_reply_calls, 4);
        assert_eq!(focused.unverified_reply_calls, 0);
        assert_eq!(focused.error_calls, 0);
        assert_eq!(focused.partial_chains, 0);
        let dist = focused.send_to_reply_call.as_ref().unwrap();
        let rate = 1_497_738_392;
        let mean = dist.mean_ms(rate).unwrap();
        assert!(mean > 0.5 && mean < 0.65);
        assert_eq!(focused.slowest_verified.len(), 2);
        assert!(focused
            .slowest_verified
            .iter()
            .all(|reply| reply.caller_pid_observed));
    }

    #[test]
    fn uses_selected_original_qnx_8_degraded_kernel_events() {
        let source = include_str!("../../../fixtures/traceprinter/qnx8-ipc-degraded.real-excerpt.txt");
        let ipc = parse_reconstruct(source);
        let focused = summarize_server_ipc(&ipc, 1789976, 2);
        assert_eq!(focused.verified_reply_calls, 4);
        assert_eq!(focused.error_calls, 0);
        assert_eq!(focused.partial_chains, 0);
        let mean = focused.send_to_reply_call.unwrap().mean_ms(1_497_738_392).unwrap();
        assert!(mean > 3.45 && mean < 3.65);
    }

    #[test]
    fn excludes_unverified_reply_caller_from_duration_stats() {
        let trace = [
            TraceEvent {
                source_line: 1, clock_ticks: 10, cpu: 0,
                class: "COMM".into(), name: "SND_MESSAGE".into(),
                pid: Some(18), tid: None,
                fields: vec![("rcvid".into(), "1".into())],
            },
            TraceEvent {
                source_line: 2, clock_ticks: 20, cpu: 0,
                class: "COMM".into(), name: "REC_MESSAGE".into(),
                pid: Some(18), tid: None,
                fields: vec![("rcvid".into(), "1".into())],
            },
            TraceEvent {
                source_line: 3, clock_ticks: 30, cpu: 0,
                class: "KER_CALL".into(), name: "MSG_REPLYV/15".into(),
                pid: None, tid: None,
                fields: vec![("rcvid".into(), "1".into())],
            },
        ];
        let ipc = reconstruct_ipc(&trace);
        let report = summarize_server_ipc(&ipc, 18, 5);
        assert_eq!(report.verified_reply_calls, 0);
        assert_eq!(report.unverified_reply_calls, 1);
        assert!(report.send_to_reply_call.is_none());
    }

    #[test]
    fn rejects_zero_kernel_frequency() {
        let stats = TickDistribution::from_samples([10, 20].into_iter()).unwrap();
        assert!(stats.mean_ms(0).is_none());
        assert_eq!(stats.p95_ticks, 20);
    }
}
