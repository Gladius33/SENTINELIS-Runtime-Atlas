#![forbid(unsafe_code)]
//! Typed QNX trace records with provenance and explicit time units.
//! Kernel clock ticks must never be mixed with CLOCK_MONOTONIC nanoseconds.

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct ThreadKey {
    pub pid: u32,
    pub tid: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TraceEvent {
    pub source_line: usize,
    pub clock_ticks: u64,
    pub cpu: u16,
    pub class: String,
    pub name: String,
    pub pid: Option<u32>,
    pub tid: Option<u32>,
    pub fields: Vec<(String, String)>,
}

impl TraceEvent {
    pub fn thread_key(&self) -> Option<ThreadKey> {
        Some(ThreadKey {
            pid: self.pid?,
            tid: self.tid?,
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TraceWarning {
    pub source_line: usize,
    pub explanation: String,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ThreadState {
    Running,
    Ready,
    SendBlocked,
    ReplyBlocked,
    ReceiveBlocked,
    Sleeping,
    OtherBlocked,
}

impl ThreadState {
    pub fn from_qnx_event(name: &str) -> Option<Self> {
        match name {
            "THRUNNING" => Some(Self::Running),
            "THREADY" => Some(Self::Ready),
            "THSEND" => Some(Self::SendBlocked),
            "THREPLY" => Some(Self::ReplyBlocked),
            "THRECEIVE" => Some(Self::ReceiveBlocked),
            "THSLEEP" | "THNANOSLEEP" => Some(Self::Sleeping),
            "THINTR" | "THSIGWAITINFO" | "THSIGSUSPEND" |
            "THTRACEBUFFER" | "THSEND_NOTIFY" => Some(Self::OtherBlocked),
            "THWAITTHREAD" | "THCONDVAR" | "THMUTEX" | "THSEM" | "THJOIN" => {
                Some(Self::OtherBlocked)
            }
            _ => None,
        }
    }
}

impl ThreadState {
    /// States that can reflect synchronous QNX message-passing waits.
    pub fn is_ipc_wait(self) -> bool {
        matches!(
            self,
            Self::SendBlocked | Self::ReplyBlocked | Self::ReceiveBlocked
        )
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ThreadInterval {
    pub thread: ThreadKey,
    pub state: ThreadState,
    pub start_ticks: u64,
    pub end_ticks: u64,
    pub start_line: usize,
    pub end_line: usize,
}

impl ThreadInterval {
    pub fn duration_ticks(&self) -> u64 {
        self.end_ticks - self.start_ticks
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DeadlineSample {
    pub cycle: u64,
    pub planned_ns: i64,
    pub started_ns: i64,
    pub finished_ns: i64,
    pub start_lag_ns: i64,
    pub execution_ns: i64,
    pub deadline_lateness_ns: i64,
    pub missed: bool,
}

impl DeadlineSample {
    pub fn margin_ns(&self) -> i128 {
        -i128::from(self.deadline_lateness_ns)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_thread_state_is_not_invented() {
        assert_eq!(
            ThreadState::from_qnx_event("THREPLY"),
            Some(ThreadState::ReplyBlocked)
        );
        assert_eq!(ThreadState::from_qnx_event("UNKNOWN"), None);
    }
}
