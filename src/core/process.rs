use std::path::PathBuf;
use std::time::SystemTime;

#[derive(Debug, Clone, PartialEq)]
pub struct ProcessInfo {
    pub pid: u32,
    pub ppid: Option<u32>,
    pub start_time: Option<SystemTime>,
    pub name: String,
    pub executable: Option<PathBuf>,
    /// `None` means unreadable; `Some(vec![])` is a genuinely empty argv.
    pub command: Option<Vec<String>>,
    pub user: Option<String>,
    /// `100.0` is one fully used logical CPU; a multithreaded process may exceed it.
    pub cpu_percent: Option<f32>,
    pub memory_rss_bytes: Option<u64>,
    pub memory_vms_bytes: Option<u64>,
    pub state: ProcessState,
    pub threads: Option<u32>,
    pub nice: Option<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessState {
    Running,
    Sleeping,
    Zombie,
    Stopped,
    Unknown,
}

/// Process identity survives PID reuse when the start time is available.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ProcessKey {
    pub pid: u32,
    pub start_time: Option<SystemTime>,
}

/// Exact process identity captured when the user chose what to terminate.
/// The controller revalidates `start_time` immediately before sending a signal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProcessTarget {
    pub pid: u32,
    pub start_time: Option<SystemTime>,
    pub name: String,
}

impl From<&ProcessInfo> for ProcessTarget {
    fn from(process: &ProcessInfo) -> Self {
        Self {
            pid: process.pid,
            start_time: process.start_time,
            name: process.name.clone(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProcessControlOutcome {
    /// A graceful termination request was delivered; the process must still
    /// exit on its own and is verified by a later process snapshot.
    TerminateSignalSent,
    /// The OS accepted the forceful termination request. The process may take
    /// a moment to disappear from the next snapshot.
    KillSignalSent,
}

impl ProcessKey {
    pub fn from_process(process: &ProcessInfo) -> Self {
        Self {
            pid: process.pid,
            start_time: process.start_time,
        }
    }
}
