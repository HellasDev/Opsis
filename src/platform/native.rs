//! Cross-platform facts from `sysinfo`. Native domain adapters can refine these
//! values later; this module stays entirely inside the platform boundary.

use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use sysinfo::{
    MINIMUM_CPU_UPDATE_INTERVAL, Networks, Pid, ProcessRefreshKind, ProcessesToUpdate, System,
    UpdateKind, Users,
};

use crate::core::{
    CpuSummary, ErrorKind, InterfaceAddress, InterfaceId, InterfaceInfo, LoadAverage, MemoryInfo,
    NetworkCapabilities, PlatformError, ProcessCapabilities, ProcessControlCapabilities,
    ProcessControlOutcome, ProcessInfo, ProcessState, ProcessTarget, Snapshot, SocketInfo, Support,
    SystemCapabilities, SystemSnapshot,
};

use super::traits::{NetworkProvider, ProcessControlProvider, ProcessProvider, SystemProvider};

pub struct NativeSystemProvider {
    system: Option<System>,
    last_cpu_refresh: Option<Instant>,
    cpu_ready: bool,
}

impl NativeSystemProvider {
    pub fn new() -> Self {
        Self {
            system: None,
            last_cpu_refresh: None,
            cpu_ready: false,
        }
    }
}

impl Default for NativeSystemProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemProvider for NativeSystemProvider {
    fn capabilities(&self) -> SystemCapabilities {
        SystemCapabilities {
            cpu: Support::Supported,
            memory: Support::Supported,
            swap: Support::Partial,
            load_average: if cfg!(target_os = "windows") {
                Support::Unavailable
            } else {
                Support::Supported
            },
        }
    }

    fn sample(&mut self) -> Result<SystemSnapshot, PlatformError> {
        let system = match &mut self.system {
            Some(system) => system,
            slot => slot.insert(
                System::new()
                    .map_err(|error| PlatformError::unavailable("system", error.to_string()))?,
            ),
        };

        system.refresh_memory();
        let now = Instant::now();
        system.refresh_cpu_usage();
        if let Some(previous) = self.last_cpu_refresh
            && now.duration_since(previous) >= MINIMUM_CPU_UPDATE_INTERVAL
        {
            self.cpu_ready = true;
        }
        self.last_cpu_refresh = Some(now);

        let usage = self.cpu_ready.then(|| system.global_cpu_usage());
        let cpu = Some(CpuSummary {
            logical_count: Some(system.cpus().len().try_into().unwrap_or(u32::MAX)),
            usage_percent: usage.filter(|value| value.is_finite()),
        });

        let total_memory = system.total_memory();
        let memory = (total_memory > 0).then(|| {
            let available = system.available_memory();
            let total_swap = system.total_swap();
            let used_swap = system.used_swap();
            MemoryInfo {
                total_bytes: total_memory,
                available_bytes: (available <= total_memory).then_some(available),
                swap_total_bytes: (total_swap > 0).then_some(total_swap),
                swap_used_bytes: (total_swap > 0).then_some(used_swap.min(total_swap)),
            }
        });

        let load_average = if cfg!(target_os = "windows") {
            None
        } else {
            System::load_average().ok().map(|value| LoadAverage {
                one: value.one,
                five: value.five,
                fifteen: value.fifteen,
            })
        };

        let os_display = System::long_os_version()
            .ok()
            .filter(|value| !value.trim().is_empty())
            .or_else(|| System::name().ok());

        Ok(SystemSnapshot {
            hostname: System::host_name()
                .ok()
                .filter(|value| !value.trim().is_empty()),
            os_display,
            uptime: System::uptime().ok().map(Duration::from_secs),
            load_average,
            cpu,
            memory,
            captured_at: SystemTime::now(),
        })
    }
}

#[derive(Clone, Copy)]
struct NetworkCounterSample {
    at: Instant,
    rx_total: u64,
    tx_total: u64,
}

pub struct NativeNetworkProvider {
    networks: Option<Networks>,
    previous: HashMap<InterfaceId, NetworkCounterSample>,
}

impl NativeNetworkProvider {
    pub fn new() -> Self {
        Self {
            networks: None,
            previous: HashMap::new(),
        }
    }
}

impl Default for NativeNetworkProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl NetworkProvider for NativeNetworkProvider {
    fn capabilities(&self) -> NetworkCapabilities {
        NetworkCapabilities {
            sockets: Support::Unavailable,
            ownership: Support::Unavailable,
            interfaces: Support::Partial,
            traffic: Support::Partial,
        }
    }

    fn sample_sockets(&mut self) -> Result<Snapshot<SocketInfo>, PlatformError> {
        Err(PlatformError::unavailable(
            "network sockets",
            "native socket tables are not implemented yet; interface data is available",
        ))
    }

    fn sample_interfaces(&mut self) -> Result<Snapshot<InterfaceInfo>, PlatformError> {
        let networks = match &mut self.networks {
            Some(networks) => networks,
            slot => slot.insert(Networks::new().map_err(|error| {
                PlatformError::unavailable("network interfaces", error.to_string())
            })?),
        };
        networks.refresh(true);
        let now = Instant::now();
        let mut next_previous = HashMap::with_capacity(networks.len());
        let mut items = Vec::with_capacity(networks.len());

        for (raw_name, data) in networks.iter() {
            let name = raw_name.to_string_lossy().into_owned();
            let id = InterfaceId::new(&name);
            let rx_total = data.total_received();
            let tx_total = data.total_transmitted();
            let previous = self.previous.get(&id).copied();
            let rx_rate =
                previous.and_then(|p| counter_rate(p.rx_total, rx_total, now.duration_since(p.at)));
            let tx_rate =
                previous.and_then(|p| counter_rate(p.tx_total, tx_total, now.duration_since(p.at)));
            next_previous.insert(
                id.clone(),
                NetworkCounterSample {
                    at: now,
                    rx_total,
                    tx_total,
                },
            );

            let mac = data.mac_address();
            let mac_address = (!mac.is_unspecified()).then(|| {
                mac.0
                    .iter()
                    .map(|byte| format!("{byte:02x}"))
                    .collect::<Vec<_>>()
                    .join(":")
            });
            let addresses = data
                .ip_networks()
                .iter()
                .map(|network| InterfaceAddress {
                    address: network.addr,
                    prefix_len: network.prefix,
                })
                .collect();
            let oper_up = match data.operational_state() {
                sysinfo::InterfaceOperationalState::Up => Some(true),
                sysinfo::InterfaceOperationalState::Down
                | sysinfo::InterfaceOperationalState::Testing
                | sysinfo::InterfaceOperationalState::Dormant
                | sysinfo::InterfaceOperationalState::NotPresent
                | sysinfo::InterfaceOperationalState::LowerLayerDown => Some(false),
                sysinfo::InterfaceOperationalState::Unknown => None,
                _ => None,
            };
            let lower_name = name.to_ascii_lowercase();
            let is_loopback = Some(
                lower_name == "lo"
                    || lower_name.starts_with("loopback")
                    || lower_name.contains("loopback pseudo"),
            );
            let mtu = u32::try_from(data.mtu()).ok();
            let link_speed_bps = data
                .transmit_link_speed()
                .or_else(|| data.receive_link_speed());

            items.push(InterfaceInfo {
                id,
                name,
                display_name: None,
                mac_address,
                addresses,
                admin_up: None,
                oper_up,
                is_loopback,
                mtu,
                link_speed_bps,
                rx_bytes_total: Some(rx_total),
                tx_bytes_total: Some(tx_total),
                rx_bytes_per_sec: rx_rate,
                tx_bytes_per_sec: tx_rate,
            });
        }
        items.sort_by_key(|interface| interface.name.to_lowercase());
        self.previous = next_previous;
        Ok(Snapshot::new(items, SystemTime::now(), 0))
    }
}

fn counter_rate(previous: u64, current: u64, elapsed: Duration) -> Option<f64> {
    if current < previous || elapsed.is_zero() {
        return None;
    }
    let value = current.saturating_sub(previous) as f64 / elapsed.as_secs_f64();
    value.is_finite().then_some(value)
}

pub struct NativeProcessProvider {
    system: Option<System>,
    users: Option<Users>,
    last_cpu_refresh: Option<Instant>,
    cpu_ready: bool,
}

impl NativeProcessProvider {
    pub fn new() -> Self {
        Self {
            system: None,
            users: None,
            last_cpu_refresh: None,
            cpu_ready: false,
        }
    }
}

impl Default for NativeProcessProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl ProcessProvider for NativeProcessProvider {
    fn capabilities(&self) -> ProcessCapabilities {
        ProcessCapabilities {
            list: Support::Supported,
            details: Support::Partial,
        }
    }

    fn sample(&mut self) -> Result<Snapshot<ProcessInfo>, PlatformError> {
        let system = match &mut self.system {
            Some(system) => system,
            slot => slot.insert(
                System::new()
                    .map_err(|error| PlatformError::unavailable("processes", error.to_string()))?,
            ),
        };
        if self.users.is_none() {
            self.users = Users::new_with_refreshed_list().ok();
        }

        let now = Instant::now();
        if let Some(previous) = self.last_cpu_refresh
            && now.duration_since(previous) >= MINIMUM_CPU_UPDATE_INTERVAL
        {
            self.cpu_ready = true;
        }
        self.last_cpu_refresh = Some(now);

        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing()
                .with_cpu()
                .with_memory()
                .with_user(UpdateKind::OnlyIfNotSet)
                .with_cmd(UpdateKind::OnlyIfNotSet)
                .with_exe(UpdateKind::OnlyIfNotSet)
                .without_tasks(),
        );
        let cpu_is_ready = self.cpu_ready;

        let items = system
            .processes()
            .iter()
            .map(|(pid, process)| {
                let command: Vec<String> = process
                    .cmd()
                    .iter()
                    .map(|part| part.to_string_lossy().into_owned())
                    .collect();
                let executable = process
                    .exe()
                    .filter(|path| !path.as_os_str().is_empty())
                    .map(ToOwned::to_owned);
                let user = self
                    .users
                    .as_ref()
                    .zip(process.user_id())
                    .and_then(|(users, uid)| users.get_user_by_id(uid))
                    .map(|user| user.name().to_owned());
                let start_seconds = process.start_time();
                let cpu = cpu_is_ready
                    .then(|| process.cpu_usage())
                    .filter(|value| value.is_finite());

                ProcessInfo {
                    pid: pid.as_u32(),
                    ppid: process.parent().map(Pid::as_u32),
                    start_time: (start_seconds > 0)
                        .then(|| UNIX_EPOCH + Duration::from_secs(start_seconds)),
                    name: process.name().to_string_lossy().into_owned(),
                    executable,
                    command: (!command.is_empty()).then_some(command),
                    user,
                    cpu_percent: cpu,
                    memory_rss_bytes: Some(process.memory()),
                    memory_vms_bytes: Some(process.virtual_memory()),
                    state: map_process_state(process.status()),
                    threads: None,
                    nice: None,
                }
            })
            .collect();

        Ok(Snapshot::new(items, SystemTime::now(), 0))
    }
}

fn map_process_state(status: sysinfo::ProcessStatus) -> ProcessState {
    match status {
        sysinfo::ProcessStatus::Run => ProcessState::Running,
        sysinfo::ProcessStatus::Sleep
        | sysinfo::ProcessStatus::Idle
        | sysinfo::ProcessStatus::UninterruptibleDiskSleep => ProcessState::Sleeping,
        sysinfo::ProcessStatus::Zombie => ProcessState::Zombie,
        sysinfo::ProcessStatus::Stop
        | sysinfo::ProcessStatus::Suspended
        | sysinfo::ProcessStatus::Tracing => ProcessState::Stopped,
        _ => ProcessState::Unknown,
    }
}

pub struct NativeProcessControlProvider {
    system: Option<System>,
}

impl NativeProcessControlProvider {
    pub fn new() -> Self {
        Self { system: None }
    }

    fn revalidate(
        &mut self,
        target: &ProcessTarget,
        operation: &'static str,
    ) -> Result<(), PlatformError> {
        if target.pid == std::process::id() {
            return Err(PlatformError::permission_denied(
                operation,
                "Opsis will not terminate its own process",
            ));
        }
        let Some(expected_start) = target.start_time else {
            return Err(PlatformError::invalid_data(
                operation,
                "process identity has no verified start time; refusing to act by PID alone",
            ));
        };
        let expected_seconds = expected_start
            .duration_since(UNIX_EPOCH)
            .ok()
            .map(|duration| duration.as_secs())
            .ok_or_else(|| {
                PlatformError::invalid_data(
                    operation,
                    "process start time is outside the supported epoch range",
                )
            })?;
        let system = match &mut self.system {
            Some(system) => system,
            slot => slot.insert(
                System::new()
                    .map_err(|error| PlatformError::unavailable(operation, error.to_string()))?,
            ),
        };
        let pid = Pid::from_u32(target.pid);
        system.refresh_processes_specifics(
            ProcessesToUpdate::Some(&[pid]),
            false,
            ProcessRefreshKind::nothing().with_memory(),
        );
        let Some(process) = system.process(pid) else {
            return Err(PlatformError::new(
                ErrorKind::NotFound,
                operation,
                "the selected process is no longer running",
            ));
        };
        if process.start_time() != expected_seconds {
            return Err(PlatformError::new(
                ErrorKind::NotFound,
                operation,
                "the original process has exited and its PID now belongs to another process",
            ));
        }
        Ok(())
    }
}

impl Default for NativeProcessControlProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl ProcessControlProvider for NativeProcessControlProvider {
    fn capabilities(&self) -> ProcessControlCapabilities {
        ProcessControlCapabilities {
            terminate: if cfg!(unix) {
                Support::Supported
            } else {
                Support::Unavailable
            },
            kill: Support::Supported,
        }
    }

    fn terminate(
        &mut self,
        target: &ProcessTarget,
    ) -> Result<ProcessControlOutcome, PlatformError> {
        #[cfg(unix)]
        {
            self.revalidate(target, "process termination")?;
            // SAFETY: kill(2) accepts a PID and signal number; PID identity was
            // revalidated against the captured start time immediately above.
            let result = unsafe { libc::kill(target.pid as libc::pid_t, libc::SIGTERM) };
            if result == 0 {
                return Ok(ProcessControlOutcome::TerminateSignalSent);
            }
            let error = std::io::Error::last_os_error();
            Err(match error.raw_os_error() {
                Some(libc::ESRCH) => PlatformError::new(
                    ErrorKind::NotFound,
                    "process termination",
                    "the selected process exited before SIGTERM was delivered",
                ),
                Some(libc::EPERM) => PlatformError::permission_denied(
                    "process termination",
                    "the operating system refused the graceful termination request",
                ),
                _ => PlatformError::unavailable("process termination", error.to_string()),
            })
        }
        #[cfg(not(unix))]
        {
            let _ = target;
            Err(PlatformError::unavailable(
                "process termination",
                "this platform has no graceful process termination API",
            ))
        }
    }

    fn kill(&mut self, target: &ProcessTarget) -> Result<ProcessControlOutcome, PlatformError> {
        self.revalidate(target, "process kill")?;
        let system = self.system.as_mut().ok_or_else(|| {
            PlatformError::internal("process kill", "process sampler was not retained")
        })?;
        let process = system.process(Pid::from_u32(target.pid)).ok_or_else(|| {
            PlatformError::new(
                ErrorKind::NotFound,
                "process kill",
                "the selected process is no longer running",
            )
        })?;
        if process.kill() {
            Ok(ProcessControlOutcome::KillSignalSent)
        } else {
            Err(PlatformError::permission_denied(
                "process kill",
                "the operating system refused the termination request; permission may be insufficient or the process may be protected",
            ))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Child, Command, Stdio};

    #[test]
    fn process_states_map_only_equivalent_meanings() {
        assert_eq!(
            map_process_state(sysinfo::ProcessStatus::Run),
            ProcessState::Running
        );
        assert_eq!(
            map_process_state(sysinfo::ProcessStatus::Sleep),
            ProcessState::Sleeping
        );
        assert_eq!(
            map_process_state(sysinfo::ProcessStatus::Zombie),
            ProcessState::Zombie
        );
        assert_eq!(
            map_process_state(sysinfo::ProcessStatus::Stop),
            ProcessState::Stopped
        );
        assert_eq!(
            map_process_state(sysinfo::ProcessStatus::Dead),
            ProcessState::Unknown
        );
    }

    #[test]
    fn interface_rates_need_a_monotonic_counter_delta() {
        assert_eq!(
            counter_rate(1_000, 3_000, Duration::from_secs(2)),
            Some(1_000.0)
        );
        assert_eq!(counter_rate(2_000, 1_000, Duration::from_secs(2)), None);
        assert_eq!(counter_rate(1_000, 2_000, Duration::ZERO), None);
        assert_eq!(
            counter_rate(500, 500, Duration::from_millis(500)),
            Some(0.0)
        );
    }

    fn spawn_sleeper() -> Child {
        #[cfg(target_os = "windows")]
        {
            Command::new("ping")
                .args(["-n", "30", "127.0.0.1"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .expect("spawn ping sleeper")
        }
        #[cfg(not(target_os = "windows"))]
        {
            Command::new("sleep")
                .arg("30")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .spawn()
                .expect("spawn sleep fixture")
        }
    }

    #[test]
    fn native_control_revalidates_identity_and_terminates_a_sacrificial_child() {
        let mut child = spawn_sleeper();
        let pid = child.id();
        let mut reader = NativeProcessProvider::new();
        let deadline = Instant::now() + Duration::from_secs(5);
        let target = loop {
            let snapshot = reader.sample().expect("sample process fixture");
            if let Some(process) = snapshot
                .items
                .into_iter()
                .find(|process| process.pid == pid)
            {
                break ProcessTarget::from(&process);
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                panic!("spawned process did not appear in native snapshot");
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        assert!(
            target.start_time.is_some(),
            "identity must include start time"
        );

        let mut control = NativeProcessControlProvider::new();
        let mut wrong_identity = target.clone();
        wrong_identity.start_time = target
            .start_time
            .and_then(|start| start.checked_add(Duration::from_secs(1)));
        let rejected = control
            .kill(&wrong_identity)
            .expect_err("a mismatched start time must be refused");
        assert_eq!(rejected.kind, ErrorKind::NotFound);
        assert!(child.try_wait().expect("check child").is_none());

        assert_eq!(
            control.kill(&target).expect("kill sacrificial child"),
            ProcessControlOutcome::KillSignalSent
        );
        let deadline = Instant::now() + Duration::from_secs(3);
        let status = loop {
            if let Some(status) = child.try_wait().expect("poll child") {
                break status;
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                panic!("sacrificial child did not exit after kill");
            }
            std::thread::sleep(Duration::from_millis(25));
        };
        assert!(
            !status.success(),
            "forced termination should not look like a clean exit"
        );
    }

    #[cfg(unix)]
    #[test]
    fn native_control_sends_graceful_sigterm_to_a_sacrificial_child() {
        let mut child = Command::new("/bin/sleep")
            .arg("30")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn sacrificial sleep");
        let pid = child.id();
        let mut reader = NativeProcessProvider::new();
        let deadline = Instant::now() + Duration::from_secs(5);
        let target = loop {
            let snapshot = reader.sample().expect("sample graceful fixture");
            if let Some(process) = snapshot
                .items
                .into_iter()
                .find(|process| process.pid == pid)
            {
                break ProcessTarget::from(&process);
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                panic!("spawned process did not appear in native snapshot");
            }
            std::thread::sleep(Duration::from_millis(50));
        };
        let mut control = NativeProcessControlProvider::new();
        assert_eq!(
            control.terminate(&target).expect("graceful termination"),
            ProcessControlOutcome::TerminateSignalSent
        );
        let deadline = Instant::now() + Duration::from_secs(3);
        loop {
            if child.try_wait().expect("poll graceful child").is_some() {
                break;
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                panic!("sacrificial child ignored SIGTERM");
            }
            std::thread::sleep(Duration::from_millis(25));
        }
    }
}
