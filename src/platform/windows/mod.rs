//! Windows adapters arrive after the Linux vertical slices.

mod logs;
mod network;
mod service;
mod storage;

pub(super) fn create_platform() -> super::Platform {
    let mut platform = super::unsupported::create_platform();
    platform.processes = Box::new(super::native::NativeProcessProvider::new());
    platform.process_control = Box::new(super::native::NativeProcessControlProvider::new());
    platform.network = Box::new(network::WindowsNetworkProvider::new());
    platform.services = Box::new(service::WindowsServiceProvider::new());
    platform.service_control = Box::new(service::WindowsServiceControlProvider::new());
    platform.logs = Box::new(logs::WindowsEventLogProvider::new());
    platform.storage = Box::new(storage::WindowsStorageProvider::new());
    platform.system = Box::new(super::native::NativeSystemProvider::new());
    platform
}
