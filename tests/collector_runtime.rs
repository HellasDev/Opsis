use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, SyncSender};
use std::time::{Duration, Instant, SystemTime};

use opsis::app::App;
use opsis::app::refresh::PlatformFactory;
use opsis::config::{Config, RefreshConfig, UiConfig};
use opsis::core::{
    CpuSummary, FileSystemInfo, InterfaceInfo, LogCapabilities, LogCursor, LogPage, LogSource,
    LogSourceId, NetworkCapabilities, PlatformError, ProcessCapabilities,
    ProcessControlCapabilities, ProcessControlOutcome, ProcessInfo, ProcessTarget, ServiceAction,
    ServiceCapabilities, ServiceControlCapabilities, ServiceControlOutcome, ServiceId, ServiceInfo,
    Snapshot, SocketInfo, StorageCapabilities, Support, SystemCapabilities, SystemSnapshot,
};
use opsis::platform::Platform;
use opsis::platform::traits::{
    LogProvider, NetworkProvider, ProcessControlProvider, ProcessProvider, ServiceControlProvider,
    ServiceProvider, StorageProvider, SystemProvider,
};
use opsis::terminal::{CharacterSet, ColorLevel, DisplayProfile};

struct FakeProvider;

struct BlockingSystem {
    started: SyncSender<()>,
    release: Arc<AtomicBool>,
    calls: Arc<AtomicUsize>,
}

struct PanicSystem {
    calls: Arc<AtomicUsize>,
}

impl SystemProvider for PanicSystem {
    fn capabilities(&self) -> SystemCapabilities {
        SystemProvider::capabilities(&FakeProvider)
    }

    fn sample(&mut self) -> Result<SystemSnapshot, PlatformError> {
        self.calls.fetch_add(1, Ordering::AcqRel);
        panic!("provider exploded")
    }
}

impl SystemProvider for BlockingSystem {
    fn capabilities(&self) -> SystemCapabilities {
        SystemProvider::capabilities(&FakeProvider)
    }

    fn sample(&mut self) -> Result<SystemSnapshot, PlatformError> {
        self.calls.fetch_add(1, Ordering::AcqRel);
        let _ = self.started.try_send(());
        while !self.release.load(Ordering::Acquire) {
            std::thread::sleep(Duration::from_millis(2));
        }
        SystemProvider::sample(&mut FakeProvider)
    }
}

impl ProcessProvider for FakeProvider {
    fn capabilities(&self) -> ProcessCapabilities {
        ProcessCapabilities {
            list: Support::Supported,
            details: Support::Supported,
        }
    }

    fn sample(&mut self) -> Result<Snapshot<ProcessInfo>, PlatformError> {
        Ok(Snapshot::new(Vec::new(), SystemTime::now(), 0))
    }
}

impl ProcessControlProvider for FakeProvider {
    fn capabilities(&self) -> ProcessControlCapabilities {
        ProcessControlCapabilities {
            terminate: Support::Supported,
            kill: Support::Supported,
        }
    }

    fn terminate(
        &mut self,
        _target: &ProcessTarget,
    ) -> Result<ProcessControlOutcome, PlatformError> {
        Ok(ProcessControlOutcome::TerminateSignalSent)
    }

    fn kill(&mut self, _target: &ProcessTarget) -> Result<ProcessControlOutcome, PlatformError> {
        Ok(ProcessControlOutcome::KillSignalSent)
    }
}

impl NetworkProvider for FakeProvider {
    fn capabilities(&self) -> NetworkCapabilities {
        NetworkCapabilities {
            sockets: Support::Supported,
            ownership: Support::Partial,
            interfaces: Support::Supported,
            traffic: Support::Partial,
        }
    }

    fn sample_sockets(&mut self) -> Result<Snapshot<SocketInfo>, PlatformError> {
        Ok(Snapshot::new(Vec::new(), SystemTime::now(), 0))
    }

    fn sample_interfaces(&mut self) -> Result<Snapshot<InterfaceInfo>, PlatformError> {
        Ok(Snapshot::new(Vec::new(), SystemTime::now(), 0))
    }
}

impl ServiceProvider for FakeProvider {
    fn capabilities(&self) -> ServiceCapabilities {
        ServiceCapabilities {
            list: Support::Supported,
        }
    }

    fn sample(&mut self) -> Result<Snapshot<ServiceInfo>, PlatformError> {
        Ok(Snapshot::new(Vec::new(), SystemTime::now(), 0))
    }
}

impl ServiceControlProvider for FakeProvider {
    fn capabilities(&self) -> ServiceControlCapabilities {
        ServiceControlCapabilities {
            start: Support::Supported,
            stop: Support::Supported,
            restart: Support::Supported,
        }
    }

    fn control(
        &mut self,
        _target: &ServiceId,
        _action: ServiceAction,
    ) -> Result<ServiceControlOutcome, PlatformError> {
        Ok(ServiceControlOutcome::Requested)
    }
}

impl StorageProvider for FakeProvider {
    fn capabilities(&self) -> StorageCapabilities {
        StorageCapabilities {
            filesystems: Support::Supported,
        }
    }

    fn sample(&mut self) -> Result<Snapshot<FileSystemInfo>, PlatformError> {
        Ok(Snapshot::new(Vec::new(), SystemTime::now(), 0))
    }
}

impl LogProvider for FakeProvider {
    fn capabilities(&self) -> LogCapabilities {
        LogCapabilities {
            read: Support::Supported,
            follow: Support::Supported,
        }
    }

    fn list_sources(&mut self) -> Result<Vec<LogSource>, PlatformError> {
        Ok(Vec::new())
    }

    fn read(
        &mut self,
        source: &LogSourceId,
        _after: Option<&LogCursor>,
        _max_lines: usize,
    ) -> Result<LogPage, PlatformError> {
        Ok(LogPage {
            source: source.clone(),
            entries: Vec::new(),
            captured_at: SystemTime::now(),
            next_cursor: None,
            reset: false,
        })
    }
}

impl SystemProvider for FakeProvider {
    fn capabilities(&self) -> SystemCapabilities {
        SystemCapabilities {
            cpu: Support::Supported,
            memory: Support::Supported,
            swap: Support::Partial,
            load_average: Support::Supported,
        }
    }

    fn sample(&mut self) -> Result<SystemSnapshot, PlatformError> {
        Ok(SystemSnapshot {
            hostname: Some("fake-host".to_owned()),
            os_display: Some("FakeOS".to_owned()),
            uptime: Some(Duration::from_secs(120)),
            load_average: None,
            cpu: Some(CpuSummary {
                logical_count: Some(4),
                usage_percent: None,
            }),
            memory: None,
            captured_at: SystemTime::now(),
        })
    }
}

fn fake_platform() -> Platform {
    Platform {
        processes: Box::<FakeProvider>::default(),
        process_control: Box::<FakeProvider>::default(),
        network: Box::<FakeProvider>::default(),
        services: Box::<FakeProvider>::default(),
        service_control: Box::<FakeProvider>::default(),
        storage: Box::<FakeProvider>::default(),
        logs: Box::<FakeProvider>::default(),
        system: Box::<FakeProvider>::default(),
    }
}

impl Default for FakeProvider {
    fn default() -> Self {
        Self
    }
}

fn config() -> Config {
    Config {
        ui: UiConfig::default(),
        refresh: RefreshConfig::default(),
        source: None,
    }
}

#[test]
fn workers_return_fake_snapshots_without_blocking_the_main_thread() {
    let factory: PlatformFactory = Arc::new(fake_platform);
    let profile = DisplayProfile {
        color: ColorLevel::None,
        characters: CharacterSet::Ascii,
    };
    let mut app = App::new(config(), profile, factory).expect("start runtime");
    let deadline = Instant::now() + Duration::from_secs(2);
    while (app.state.system.value.is_none() || app.state.processes.value.is_none())
        && Instant::now() < deadline
    {
        app.tick(Instant::now());
        std::thread::sleep(Duration::from_millis(5));
    }
    app.tick(Instant::now());

    assert_eq!(
        app.state
            .system
            .value
            .as_ref()
            .and_then(|s| s.hostname.as_deref()),
        Some("fake-host")
    );
    assert!(app.state.processes.value.is_some());
    assert!(app.state.services.value.is_some());
    assert!(app.state.services.error.is_none());
    assert_eq!(app.state.system_caps.memory, Support::Supported);

    let quiet_deadline = Instant::now() + Duration::from_secs(2);
    let mut quiet = false;
    while Instant::now() < quiet_deadline {
        if !app.tick(Instant::now()) {
            quiet = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(quiet, "an unchanged idle tick must not request a redraw");
}

#[test]
fn slow_source_coalesces_schedule_ticks_until_its_request_finishes() {
    let (started_tx, started_rx) = mpsc::sync_channel(1);
    let release = Arc::new(AtomicBool::new(false));
    let calls = Arc::new(AtomicUsize::new(0));
    let worker_release = Arc::clone(&release);
    let worker_calls = Arc::clone(&calls);
    let factory: PlatformFactory = Arc::new(move || {
        let mut platform = fake_platform();
        platform.system = Box::new(BlockingSystem {
            started: started_tx.clone(),
            release: Arc::clone(&worker_release),
            calls: Arc::clone(&worker_calls),
        });
        platform
    });
    let profile = DisplayProfile {
        color: ColorLevel::None,
        characters: CharacterSet::Ascii,
    };
    let mut app = App::new(config(), profile, factory).expect("start runtime");
    let start = Instant::now();
    app.tick(start);
    started_rx
        .recv_timeout(Duration::from_secs(2))
        .expect("blocking provider started");

    // Cross every configured interval repeatedly while the first request is
    // still executing. Attempts must coalesce instead of queueing more work.
    for step in 1..=24u64 {
        app.tick(start + Duration::from_millis(step * 500));
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(calls.load(Ordering::Acquire), 1);
    assert!(
        app.state.processes.value.is_some(),
        "a blocked System provider must not delay the independent Process collector"
    );

    release.store(true, Ordering::Release);
    let deadline = Instant::now() + Duration::from_secs(2);
    while app.state.system.value.is_none() && Instant::now() < deadline {
        app.tick(start);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(app.state.system.value.is_some());
    assert_eq!(calls.load(Ordering::Acquire), 1);
}

#[test]
fn provider_panic_becomes_a_source_error_and_the_worker_remains_usable() {
    let calls = Arc::new(AtomicUsize::new(0));
    let worker_calls = Arc::clone(&calls);
    let factory: PlatformFactory = Arc::new(move || {
        let mut platform = fake_platform();
        platform.system = Box::new(PanicSystem {
            calls: Arc::clone(&worker_calls),
        });
        platform
    });
    let profile = DisplayProfile {
        color: ColorLevel::None,
        characters: CharacterSet::Ascii,
    };
    let mut app = App::new(config(), profile, factory).expect("start runtime");
    app.state.system_caps = SystemProvider::capabilities(&FakeProvider);
    let start = Instant::now();
    app.tick(start);
    let deadline = Instant::now() + Duration::from_secs(2);
    while app.state.system.error.is_none() && Instant::now() < deadline {
        app.tick(start);
        std::thread::sleep(Duration::from_millis(5));
    }
    let error = app.state.system.error.as_ref().expect("worker panic error");
    assert!(error.message.contains("provider exploded"));
    assert_eq!(calls.load(Ordering::Acquire), 1);
    let process_deadline = Instant::now() + Duration::from_secs(2);
    while app.state.processes.value.is_none() && Instant::now() < process_deadline {
        app.tick(start);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(app.state.processes.value.is_some());

    let retry = start + Duration::from_secs(3);
    app.tick(retry);
    let deadline = Instant::now() + Duration::from_secs(2);
    while calls.load(Ordering::Acquire) < 2 && Instant::now() < deadline {
        app.tick(retry);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(calls.load(Ordering::Acquire), 2);
    assert!(app.state.processes.value.is_some());
}
