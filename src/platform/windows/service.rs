use std::time::SystemTime;

use windows_sys::Win32::Foundation::ERROR_MORE_DATA;
use windows_sys::Win32::System::Services::{
    CloseServiceHandle, ControlService, ENUM_SERVICE_STATUS_PROCESSW, EnumServicesStatusExW,
    OpenSCManagerW, OpenServiceW, QueryServiceStatusEx, SC_ENUM_PROCESS_INFO, SC_HANDLE,
    SC_MANAGER_CONNECT, SC_MANAGER_ENUMERATE_SERVICE, SC_STATUS_PROCESS_INFO,
    SERVICE_CONTINUE_PENDING, SERVICE_CONTROL_STOP, SERVICE_PAUSE_PENDING, SERVICE_PAUSED,
    SERVICE_QUERY_STATUS, SERVICE_RUNNING, SERVICE_START, SERVICE_START_PENDING, SERVICE_STATE_ALL,
    SERVICE_STATUS, SERVICE_STATUS_PROCESS, SERVICE_STOP, SERVICE_STOP_PENDING, SERVICE_STOPPED,
    SERVICE_WIN32, StartServiceW,
};

use crate::core::{
    ErrorKind, PlatformError, ServiceAction, ServiceCapabilities, ServiceControlCapabilities,
    ServiceControlOutcome, ServiceId, ServiceInfo, ServiceScope, ServiceState, Snapshot, Support,
};

use super::super::traits::{ServiceControlProvider, ServiceProvider};

pub(super) struct WindowsServiceProvider;
pub(super) struct WindowsServiceControlProvider;

struct RawService {
    native_name: String,
    display_name: String,
    status: windows_sys::Win32::System::Services::SERVICE_STATUS_PROCESS,
}

impl WindowsServiceProvider {
    pub(super) fn new() -> Self {
        Self
    }
}

impl WindowsServiceControlProvider {
    pub(super) fn new() -> Self {
        Self
    }
}

struct ServiceHandle(SC_HANDLE);

impl Drop for ServiceHandle {
    fn drop(&mut self) {
        // SAFETY: Handle came from OpenSCManagerW and is closed exactly once.
        unsafe {
            CloseServiceHandle(self.0);
        }
    }
}

impl ServiceProvider for WindowsServiceProvider {
    fn capabilities(&self) -> ServiceCapabilities {
        ServiceCapabilities {
            list: Support::Supported,
        }
    }

    fn sample(&mut self) -> Result<Snapshot<ServiceInfo>, PlatformError> {
        let raw = enumerate_services()?;
        let mut items = Vec::with_capacity(raw.len());
        for row in raw {
            let native_name = row.native_name;
            let display_name = row.display_name;
            if native_name.is_empty() {
                continue;
            }
            let (state, native_state) = map_state(row.status.dwCurrentState);
            let last_exit = last_exit_code(row.status.dwCurrentState, row.status.dwWin32ExitCode);
            let pid = row.status.dwProcessId;
            let detail = if let Some(code) = last_exit {
                // SCM retains the last exit code after both failures and normal
                // stops. It is historical detail, not proof of a current failure.
                format!("stopped · last exit {code}")
            } else if pid > 0 {
                format!("{native_state} · PID {pid}")
            } else {
                native_state.to_owned()
            };
            items.push(ServiceInfo {
                id: ServiceId {
                    scope: ServiceScope::System,
                    native_name,
                },
                display_name: if display_name.is_empty() {
                    "(unnamed service)".to_owned()
                } else {
                    display_name
                },
                description: None,
                state,
                state_detail: Some(detail),
                log_source: None,
            });
        }
        items.sort_by_key(|service| service.display_name.to_lowercase());
        Ok(Snapshot::new(items, SystemTime::now(), 0))
    }
}

impl ServiceControlProvider for WindowsServiceControlProvider {
    fn capabilities(&self) -> ServiceControlCapabilities {
        ServiceControlCapabilities {
            start: Support::Supported,
            stop: Support::Supported,
            restart: Support::Supported,
        }
    }

    fn control(
        &mut self,
        target: &ServiceId,
        action: ServiceAction,
    ) -> Result<ServiceControlOutcome, PlatformError> {
        if target.scope != ServiceScope::System {
            return Err(PlatformError::unavailable(
                "service control",
                "Windows Service Control Manager only provides System scope",
            ));
        }
        // SAFETY: Null machine/database names select the local SCM.
        let manager =
            unsafe { OpenSCManagerW(std::ptr::null(), std::ptr::null(), SC_MANAGER_CONNECT) };
        if manager.is_null() {
            return Err(last_service_error("opening Service Control Manager"));
        }
        let _manager = ServiceHandle(manager);
        let access = match action {
            ServiceAction::Start => SERVICE_START | SERVICE_QUERY_STATUS,
            ServiceAction::Stop => SERVICE_STOP | SERVICE_QUERY_STATUS,
            ServiceAction::Restart => SERVICE_START | SERVICE_STOP | SERVICE_QUERY_STATUS,
        };
        let name = null_terminated_wide(&target.native_name);
        // SAFETY: manager is valid and name is a NUL-terminated UTF-16 service name.
        let service = unsafe { OpenServiceW(manager, name.as_ptr(), access) };
        if service.is_null() {
            return Err(last_service_error("opening service"));
        }
        let _service = ServiceHandle(service);
        let current = query_status(service)?.dwCurrentState;

        match action {
            ServiceAction::Start => request_start(service, current)?,
            ServiceAction::Stop => request_stop(service, current)?,
            ServiceAction::Restart => {
                request_stop(service, current)?;
                wait_for_state(service, SERVICE_STOPPED)?;
                request_start(service, SERVICE_STOPPED)?;
            }
        }
        Ok(ServiceControlOutcome::Requested)
    }
}

fn request_start(service: SC_HANDLE, current: u32) -> Result<(), PlatformError> {
    if current == SERVICE_RUNNING || current == SERVICE_START_PENDING {
        return Ok(());
    }
    // SAFETY: service is a valid handle opened with SERVICE_START.
    let ok = unsafe { StartServiceW(service, 0, std::ptr::null()) };
    if ok != 0 {
        return Ok(());
    }
    let error = std::io::Error::last_os_error();
    if error.raw_os_error() == Some(1056) {
        // ERROR_SERVICE_ALREADY_RUNNING: desired state already reached.
        Ok(())
    } else {
        Err(service_error("starting service", error))
    }
}

fn request_stop(service: SC_HANDLE, current: u32) -> Result<(), PlatformError> {
    if current == SERVICE_STOPPED {
        return Ok(());
    }
    // SAFETY: SERVICE_STATUS is plain output storage for ControlService.
    let mut status = unsafe { std::mem::zeroed::<SERVICE_STATUS>() };
    // SAFETY: service is valid and opened with SERVICE_STOP.
    let ok = unsafe { ControlService(service, SERVICE_CONTROL_STOP, &mut status) };
    if ok != 0 {
        Ok(())
    } else {
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() == Some(1062) {
            // ERROR_SERVICE_NOT_ACTIVE: already stopped.
            Ok(())
        } else {
            Err(service_error("stopping service", error))
        }
    }
}

fn query_status(service: SC_HANDLE) -> Result<SERVICE_STATUS_PROCESS, PlatformError> {
    // SAFETY: SERVICE_STATUS_PROCESS is plain output storage for QueryServiceStatusEx.
    let mut status = unsafe { std::mem::zeroed::<SERVICE_STATUS_PROCESS>() };
    let mut needed = 0u32;
    // SAFETY: service is valid; buffer size matches the output structure.
    let ok = unsafe {
        QueryServiceStatusEx(
            service,
            SC_STATUS_PROCESS_INFO,
            (&mut status as *mut SERVICE_STATUS_PROCESS).cast::<u8>(),
            std::mem::size_of::<SERVICE_STATUS_PROCESS>() as u32,
            &mut needed,
        )
    };
    if ok != 0 {
        Ok(status)
    } else {
        Err(last_service_error("querying service status"))
    }
}

fn wait_for_state(service: SC_HANDLE, expected: u32) -> Result<(), PlatformError> {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(15);
    loop {
        if query_status(service)?.dwCurrentState == expected {
            return Ok(());
        }
        if std::time::Instant::now() >= deadline {
            return Err(PlatformError::new(
                ErrorKind::TimedOut,
                "service control",
                "service did not reach the expected state within 15 seconds",
            ));
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

fn null_terminated_wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(std::iter::once(0)).collect()
}

fn last_service_error(operation: &'static str) -> PlatformError {
    service_error(operation, std::io::Error::last_os_error())
}

fn service_error(operation: &'static str, error: std::io::Error) -> PlatformError {
    match error.raw_os_error() {
        Some(5) => PlatformError::permission_denied(operation, error.to_string()),
        Some(1060) => PlatformError::new(ErrorKind::NotFound, operation, error.to_string()),
        _ => PlatformError::unavailable(operation, error.to_string()),
    }
}

fn enumerate_services() -> Result<Vec<RawService>, PlatformError> {
    let rights = SC_MANAGER_CONNECT | SC_MANAGER_ENUMERATE_SERVICE;
    // SAFETY: Null machine/database names select the local Service Control Manager.
    let manager = unsafe { OpenSCManagerW(std::ptr::null(), std::ptr::null(), rights) };
    if manager.is_null() {
        return Err(last_error("opening Service Control Manager"));
    }
    let _guard = ServiceHandle(manager);
    let mut needed = 0u32;
    let mut returned = 0u32;
    let mut resume = 0u32;
    // SAFETY: Null buffer is the documented size probe.
    let first = unsafe {
        EnumServicesStatusExW(
            manager,
            SC_ENUM_PROCESS_INFO,
            SERVICE_WIN32,
            SERVICE_STATE_ALL,
            std::ptr::null_mut(),
            0,
            &mut needed,
            &mut returned,
            &mut resume,
            std::ptr::null(),
        )
    };
    let first_error = if first == 0 {
        Some(std::io::Error::last_os_error().raw_os_error().unwrap_or(1) as u32)
    } else {
        None
    };
    if first == 0 && first_error != Some(ERROR_MORE_DATA) {
        return Err(last_error("probing services"));
    }
    if needed == 0 {
        return Ok(Vec::new());
    }

    for _ in 0..4 {
        let words = (needed as usize).div_ceil(8);
        let mut buffer = vec![0u64; words];
        let mut actual_needed = needed;
        let mut actual_returned = 0u32;
        let mut resume_handle = 0u32;
        // SAFETY: u64 storage supplies 8-byte alignment accepted by the API and
        // is sized to the API-provided byte requirement.
        let status = unsafe {
            EnumServicesStatusExW(
                manager,
                SC_ENUM_PROCESS_INFO,
                SERVICE_WIN32,
                SERVICE_STATE_ALL,
                buffer.as_mut_ptr().cast::<u8>(),
                (buffer.len() * 8).min(u32::MAX as usize) as u32,
                &mut actual_needed,
                &mut actual_returned,
                &mut resume_handle,
                std::ptr::null(),
            )
        };
        if status != 0 {
            // SAFETY: On success the buffer begins with actual_returned contiguous
            // ENUM_SERVICE_STATUS_PROCESSW records; pointer fields reference the same buffer.
            let rows = unsafe {
                std::slice::from_raw_parts(
                    buffer.as_ptr().cast::<ENUM_SERVICE_STATUS_PROCESSW>(),
                    actual_returned as usize,
                )
            };
            let owned = rows
                .iter()
                .map(|row| {
                    // SAFETY: The enumeration buffer is still live and each pointer
                    // names a NUL-terminated UTF-16 string owned by that buffer.
                    let native_name = unsafe { wide_ptr_to_string(row.lpServiceName) };
                    // SAFETY: Same ownership/lifetime argument as lpServiceName.
                    let display_name = unsafe { wide_ptr_to_string(row.lpDisplayName) };
                    RawService {
                        native_name,
                        display_name,
                        status: row.ServiceStatusProcess,
                    }
                })
                .collect();
            return Ok(owned);
        }
        let error = std::io::Error::last_os_error();
        if error.raw_os_error().unwrap_or_default() as u32 != ERROR_MORE_DATA {
            return Err(PlatformError::unavailable("services", error.to_string()));
        }
        needed = actual_needed;
    }
    Err(PlatformError::unavailable(
        "services",
        "Service Control Manager enumeration kept changing",
    ))
}

fn map_state(native: u32) -> (ServiceState, &'static str) {
    match native {
        SERVICE_RUNNING => (ServiceState::Active, "running"),
        SERVICE_STOPPED => (ServiceState::Inactive, "stopped"),
        SERVICE_START_PENDING | SERVICE_CONTINUE_PENDING => {
            (ServiceState::Activating, "start pending")
        }
        SERVICE_STOP_PENDING => (ServiceState::Deactivating, "stop pending"),
        SERVICE_PAUSED => (ServiceState::Unknown, "paused"),
        SERVICE_PAUSE_PENDING => (ServiceState::Deactivating, "pause pending"),
        _ => (ServiceState::Unknown, "unknown"),
    }
}

fn last_exit_code(current_state: u32, win32_exit_code: u32) -> Option<u32> {
    (current_state == SERVICE_STOPPED && win32_exit_code != 0 && win32_exit_code != 1062)
        .then_some(win32_exit_code)
}

unsafe fn wide_ptr_to_string(pointer: *const u16) -> String {
    if pointer.is_null() {
        return String::new();
    }
    let mut length = 0usize;
    // SAFETY: Caller guarantees pointer names a NUL-terminated UTF-16 string.
    while unsafe { *pointer.add(length) } != 0 {
        length += 1;
    }
    // SAFETY: length was measured up to the terminator within the same string.
    String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(pointer, length) })
}

fn last_error(operation: &'static str) -> PlatformError {
    PlatformError::unavailable(operation, std::io::Error::last_os_error().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_states_map_without_inventing_equivalence() {
        assert_eq!(
            map_state(SERVICE_RUNNING),
            (ServiceState::Active, "running")
        );
        assert_eq!(
            map_state(SERVICE_STOPPED),
            (ServiceState::Inactive, "stopped")
        );
        assert_eq!(map_state(SERVICE_START_PENDING).0, ServiceState::Activating);
        assert_eq!(
            map_state(SERVICE_STOP_PENDING).0,
            ServiceState::Deactivating
        );
        assert_eq!(map_state(SERVICE_PAUSED), (ServiceState::Unknown, "paused"));
        assert_eq!(map_state(999).0, ServiceState::Unknown);
        assert_eq!(last_exit_code(SERVICE_STOPPED, 1067), Some(1067));
        assert_eq!(last_exit_code(SERVICE_STOPPED, 1062), None);
        assert_eq!(last_exit_code(SERVICE_RUNNING, 1067), None);
    }
}
