//! Linux adapters. Phase 0 keeps each domain honest until its vertical slice lands.

mod logs;
mod network;
mod process;
mod service;
mod storage;
mod system;

pub(super) fn create_platform() -> super::Platform {
    let mut platform = super::unsupported::create_platform();
    platform.processes = Box::new(super::native::NativeProcessProvider::new());
    platform.process_control = Box::new(super::native::NativeProcessControlProvider::new());
    platform.network = Box::new(network::LinuxNetworkProvider::new());
    platform.services = Box::new(service::LinuxServiceProvider::new());
    platform.service_control = Box::new(service::LinuxServiceControlProvider::new());
    platform.logs = Box::new(logs::LinuxJournalProvider::new());
    platform.storage = Box::new(storage::LinuxStorageProvider::new());
    platform.system = Box::new(super::native::NativeSystemProvider::new());
    platform
}
