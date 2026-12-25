//! OS adapters. No native API or target-specific branch belongs outside this module.

#[cfg(unix)]
mod command;
mod native;
pub mod traits;
mod unsupported;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

use traits::{
    LogProvider, NetworkProvider, ProcessControlProvider, ProcessProvider, ServiceControlProvider,
    ServiceProvider, StorageProvider, SystemProvider,
};

/// One provider per domain. The value is created and owned by one collector thread.
pub struct Platform {
    pub processes: Box<dyn ProcessProvider>,
    pub process_control: Box<dyn ProcessControlProvider>,
    pub network: Box<dyn NetworkProvider>,
    pub services: Box<dyn ServiceProvider>,
    pub service_control: Box<dyn ServiceControlProvider>,
    pub storage: Box<dyn StorageProvider>,
    pub logs: Box<dyn LogProvider>,
    pub system: Box<dyn SystemProvider>,
}

/// Cheap construction with no blocking OS probe.
pub fn create_platform() -> Platform {
    #[cfg(target_os = "linux")]
    {
        linux::create_platform()
    }
    #[cfg(target_os = "macos")]
    {
        macos::create_platform()
    }
    #[cfg(target_os = "windows")]
    {
        windows::create_platform()
    }
}
