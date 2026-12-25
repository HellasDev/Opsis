//! Operating-system-neutral domain contracts used by every layer.

mod capability;
mod error;
mod log;
mod network;
mod process;
mod service;
mod storage;
mod system;

pub use capability::{
    LogCapabilities, NetworkCapabilities, PlatformCapabilities, ProcessCapabilities,
    ProcessControlCapabilities, ServiceCapabilities, ServiceControlCapabilities,
    StorageCapabilities, Support, SystemCapabilities,
};
pub use error::{ErrorKind, PlatformError};
pub use log::{LogCursor, LogEntry, LogLevel, LogPage, LogSource, LogSourceId};
pub use network::{
    InterfaceAddress, InterfaceId, InterfaceInfo, ProcessRef, SocketInfo, SocketState,
    TransportProtocol,
};
pub use process::{ProcessControlOutcome, ProcessInfo, ProcessKey, ProcessState, ProcessTarget};
pub use service::{
    ServiceAction, ServiceControlOutcome, ServiceId, ServiceInfo, ServiceScope, ServiceState,
};
pub use storage::{FileSystemId, FileSystemInfo, FileSystemKind};
pub use system::{CpuSummary, LoadAverage, MemoryInfo, SystemSnapshot};

use std::time::SystemTime;

/// A successful list collection. Unreadable entries are counted, not invented.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot<T> {
    pub items: Vec<T>,
    pub captured_at: SystemTime,
    pub skipped_items: usize,
}

impl<T> Snapshot<T> {
    pub fn new(items: Vec<T>, captured_at: SystemTime, skipped_items: usize) -> Self {
        Self {
            items,
            captured_at,
            skipped_items,
        }
    }
}
