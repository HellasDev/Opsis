use crate::core::{
    ErrorKind, FileSystemInfo, InterfaceInfo, LogCapabilities, LogCursor, LogPage, LogSource,
    LogSourceId, NetworkCapabilities, PlatformError, ProcessCapabilities,
    ProcessControlCapabilities, ProcessControlOutcome, ProcessInfo, ProcessTarget, ServiceAction,
    ServiceCapabilities, ServiceControlCapabilities, ServiceControlOutcome, ServiceId, ServiceInfo,
    Snapshot, SocketInfo, StorageCapabilities, SystemCapabilities, SystemSnapshot,
};

use super::Platform;
use super::traits::{
    LogProvider, NetworkProvider, ProcessControlProvider, ProcessProvider, ServiceControlProvider,
    ServiceProvider, StorageProvider, SystemProvider,
};

/// An honest provider used until a platform implements the relevant domain.
#[derive(Debug, Default)]
pub(super) struct Unsupported;

fn unavailable<T>(operation: &'static str) -> Result<T, PlatformError> {
    Err(PlatformError::new(
        ErrorKind::Unavailable,
        operation,
        "this data source is not available yet",
    ))
}

impl ProcessProvider for Unsupported {
    fn capabilities(&self) -> ProcessCapabilities {
        ProcessCapabilities::default()
    }

    fn sample(&mut self) -> Result<Snapshot<ProcessInfo>, PlatformError> {
        unavailable("processes")
    }
}

impl ProcessControlProvider for Unsupported {
    fn capabilities(&self) -> ProcessControlCapabilities {
        ProcessControlCapabilities::default()
    }

    fn terminate(
        &mut self,
        _target: &ProcessTarget,
    ) -> Result<ProcessControlOutcome, PlatformError> {
        unavailable("process termination")
    }

    fn kill(&mut self, _target: &ProcessTarget) -> Result<ProcessControlOutcome, PlatformError> {
        unavailable("process kill")
    }
}

impl NetworkProvider for Unsupported {
    fn capabilities(&self) -> NetworkCapabilities {
        NetworkCapabilities::default()
    }

    fn sample_sockets(&mut self) -> Result<Snapshot<SocketInfo>, PlatformError> {
        unavailable("network sockets")
    }

    fn sample_interfaces(&mut self) -> Result<Snapshot<InterfaceInfo>, PlatformError> {
        unavailable("network interfaces")
    }
}

impl ServiceProvider for Unsupported {
    fn capabilities(&self) -> ServiceCapabilities {
        ServiceCapabilities::default()
    }

    fn sample(&mut self) -> Result<Snapshot<ServiceInfo>, PlatformError> {
        unavailable("services")
    }
}

impl ServiceControlProvider for Unsupported {
    fn capabilities(&self) -> ServiceControlCapabilities {
        ServiceControlCapabilities::default()
    }

    fn control(
        &mut self,
        _target: &ServiceId,
        _action: ServiceAction,
    ) -> Result<ServiceControlOutcome, PlatformError> {
        unavailable("service control")
    }
}

impl StorageProvider for Unsupported {
    fn capabilities(&self) -> StorageCapabilities {
        StorageCapabilities::default()
    }

    fn sample(&mut self) -> Result<Snapshot<FileSystemInfo>, PlatformError> {
        unavailable("storage")
    }
}

impl LogProvider for Unsupported {
    fn capabilities(&self) -> LogCapabilities {
        LogCapabilities::default()
    }

    fn list_sources(&mut self) -> Result<Vec<LogSource>, PlatformError> {
        unavailable("log sources")
    }

    fn read(
        &mut self,
        _source: &LogSourceId,
        _after: Option<&LogCursor>,
        _max_lines: usize,
    ) -> Result<LogPage, PlatformError> {
        unavailable("logs")
    }
}

impl SystemProvider for Unsupported {
    fn capabilities(&self) -> SystemCapabilities {
        SystemCapabilities::default()
    }

    fn sample(&mut self) -> Result<SystemSnapshot, PlatformError> {
        unavailable("system")
    }
}

pub(super) fn create_platform() -> Platform {
    Platform {
        processes: Box::<Unsupported>::default(),
        process_control: Box::<Unsupported>::default(),
        network: Box::<Unsupported>::default(),
        services: Box::<Unsupported>::default(),
        service_control: Box::<Unsupported>::default(),
        storage: Box::<Unsupported>::default(),
        logs: Box::<Unsupported>::default(),
        system: Box::<Unsupported>::default(),
    }
}
