use crate::core::{
    FileSystemInfo, InterfaceInfo, LogCapabilities, LogCursor, LogPage, LogSource, LogSourceId,
    NetworkCapabilities, PlatformError, ProcessCapabilities, ProcessControlCapabilities,
    ProcessControlOutcome, ProcessInfo, ProcessTarget, ServiceAction, ServiceCapabilities,
    ServiceControlCapabilities, ServiceControlOutcome, ServiceId, ServiceInfo, Snapshot,
    SocketInfo, StorageCapabilities, SystemCapabilities, SystemSnapshot,
};

pub trait ProcessProvider {
    fn capabilities(&self) -> ProcessCapabilities;
    fn sample(&mut self) -> Result<Snapshot<ProcessInfo>, PlatformError>;
}

/// Mutations live outside the read provider and always require an explicit
/// user confirmation in the application layer.
pub trait ProcessControlProvider {
    fn capabilities(&self) -> ProcessControlCapabilities;
    fn terminate(&mut self, target: &ProcessTarget)
    -> Result<ProcessControlOutcome, PlatformError>;
    fn kill(&mut self, target: &ProcessTarget) -> Result<ProcessControlOutcome, PlatformError>;
}

pub trait NetworkProvider {
    fn capabilities(&self) -> NetworkCapabilities;
    fn sample_sockets(&mut self) -> Result<Snapshot<SocketInfo>, PlatformError>;
    fn sample_interfaces(&mut self) -> Result<Snapshot<InterfaceInfo>, PlatformError>;
}

pub trait ServiceProvider {
    fn capabilities(&self) -> ServiceCapabilities;
    fn sample(&mut self) -> Result<Snapshot<ServiceInfo>, PlatformError>;
}

pub trait ServiceControlProvider {
    fn capabilities(&self) -> ServiceControlCapabilities;
    fn control(
        &mut self,
        target: &ServiceId,
        action: ServiceAction,
    ) -> Result<ServiceControlOutcome, PlatformError>;
}

pub trait StorageProvider {
    fn capabilities(&self) -> StorageCapabilities;
    fn sample(&mut self) -> Result<Snapshot<FileSystemInfo>, PlatformError>;
}

pub trait LogProvider {
    fn capabilities(&self) -> LogCapabilities;
    fn list_sources(&mut self) -> Result<Vec<LogSource>, PlatformError>;
    fn read(
        &mut self,
        source: &LogSourceId,
        after: Option<&LogCursor>,
        max_lines: usize,
    ) -> Result<LogPage, PlatformError>;
}

pub trait SystemProvider {
    fn capabilities(&self) -> SystemCapabilities;
    fn sample(&mut self) -> Result<SystemSnapshot, PlatformError>;
}
