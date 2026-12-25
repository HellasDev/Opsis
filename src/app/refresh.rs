use std::cell::Cell;
use std::collections::HashMap;
use std::panic::{self, AssertUnwindSafe, catch_unwind};
use std::sync::Arc;
use std::sync::Once;
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::thread;

use crate::core::{
    FileSystemInfo, InterfaceInfo, LogCapabilities, LogCursor, LogPage, LogSource, LogSourceId,
    NetworkCapabilities, PlatformError, ProcessCapabilities, ProcessControlCapabilities,
    ProcessControlOutcome, ProcessInfo, ProcessTarget, ServiceAction, ServiceCapabilities,
    ServiceControlCapabilities, ServiceControlOutcome, ServiceId, ServiceInfo, Snapshot,
    SocketInfo, StorageCapabilities, SystemCapabilities, SystemSnapshot,
};
use crate::platform::{self, Platform};

pub type PlatformFactory = Arc<dyn Fn() -> Platform + Send + Sync + 'static>;

thread_local! {
    static SILENCE_COLLECTOR_PANIC: Cell<bool> = const { Cell::new(false) };
}

static INSTALL_COLLECTOR_PANIC_HOOK: Once = Once::new();

fn install_collector_panic_hook() {
    INSTALL_COLLECTOR_PANIC_HOOK.call_once(|| {
        let previous = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            if !SILENCE_COLLECTOR_PANIC.with(Cell::get) {
                previous(info);
            }
        }));
    });
}

pub fn native_platform_factory() -> PlatformFactory {
    Arc::new(platform::create_platform)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Domain {
    System,
    Processes,
    ProcessControl,
    ServiceControl,
    Network,
    Services,
    Storage,
    Logs,
}

impl Domain {
    pub const ALL: [Domain; 8] = [
        Domain::System,
        Domain::Processes,
        Domain::ProcessControl,
        Domain::ServiceControl,
        Domain::Network,
        Domain::Services,
        Domain::Storage,
        Domain::Logs,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Processes => "processes",
            Self::ProcessControl => "process-control",
            Self::ServiceControl => "service-control",
            Self::Network => "network",
            Self::Services => "services",
            Self::Storage => "storage",
            Self::Logs => "logs",
        }
    }
}

#[derive(Debug)]
pub enum CollectorCommand {
    SampleSystem,
    SampleProcesses,
    QueryProcessControl,
    TerminateProcess {
        target: ProcessTarget,
    },
    KillProcess {
        target: ProcessTarget,
    },
    QueryServiceControl,
    ControlService {
        target: ServiceId,
        action: ServiceAction,
    },
    SampleSockets,
    SampleInterfaces,
    SampleServices,
    SampleStorage,
    ListLogSources,
    ReadLog {
        source: LogSourceId,
        after: Option<LogCursor>,
        max_lines: usize,
    },
}

#[derive(Debug)]
pub enum CollectorEvent {
    System {
        capabilities: SystemCapabilities,
        result: Result<SystemSnapshot, PlatformError>,
    },
    Processes {
        capabilities: ProcessCapabilities,
        result: Result<Snapshot<ProcessInfo>, PlatformError>,
    },
    ProcessControlCapabilities {
        capabilities: ProcessControlCapabilities,
    },
    ProcessKilled {
        capabilities: ProcessControlCapabilities,
        result: Result<ProcessControlOutcome, PlatformError>,
    },
    ProcessTerminated {
        capabilities: ProcessControlCapabilities,
        result: Result<ProcessControlOutcome, PlatformError>,
    },
    ServiceControlCapabilities {
        capabilities: ServiceControlCapabilities,
    },
    ServiceControlled {
        capabilities: ServiceControlCapabilities,
        result: Result<ServiceControlOutcome, PlatformError>,
    },
    Sockets {
        capabilities: NetworkCapabilities,
        result: Result<Snapshot<SocketInfo>, PlatformError>,
    },
    Interfaces {
        capabilities: NetworkCapabilities,
        result: Result<Snapshot<InterfaceInfo>, PlatformError>,
    },
    Services {
        capabilities: ServiceCapabilities,
        result: Result<Snapshot<ServiceInfo>, PlatformError>,
    },
    Storage {
        capabilities: StorageCapabilities,
        result: Result<Snapshot<FileSystemInfo>, PlatformError>,
    },
    LogSources {
        capabilities: LogCapabilities,
        result: Result<Vec<LogSource>, PlatformError>,
    },
    LogPage {
        source: LogSourceId,
        capabilities: LogCapabilities,
        result: Result<LogPage, PlatformError>,
    },
    Panicked {
        domain: Domain,
        message: String,
    },
}

impl CollectorEvent {
    pub fn domain(&self) -> Domain {
        match self {
            Self::System { .. } => Domain::System,
            Self::Processes { .. } => Domain::Processes,
            Self::ProcessControlCapabilities { .. }
            | Self::ProcessKilled { .. }
            | Self::ProcessTerminated { .. } => Domain::ProcessControl,
            Self::ServiceControlCapabilities { .. } | Self::ServiceControlled { .. } => {
                Domain::ServiceControl
            }
            Self::Sockets { .. } | Self::Interfaces { .. } => Domain::Network,
            Self::Services { .. } => Domain::Services,
            Self::Storage { .. } => Domain::Storage,
            Self::LogSources { .. } | Self::LogPage { .. } => Domain::Logs,
            Self::Panicked { domain, .. } => *domain,
        }
    }
}

/// Main-thread endpoint for the six collector threads.
pub struct CollectorRuntime {
    senders: HashMap<Domain, SyncSender<CollectorCommand>>,
    receiver: Receiver<CollectorEvent>,
}

impl CollectorRuntime {
    pub fn start(factory: PlatformFactory) -> std::io::Result<Self> {
        install_collector_panic_hook();
        // A worker has at most one outstanding request, so this cannot accumulate
        // an unbounded queue of snapshots. Multiple domains may finish together.
        let (event_tx, event_rx) = mpsc::sync_channel(32);
        let mut senders = HashMap::new();

        for domain in Domain::ALL {
            let (command_tx, command_rx) = mpsc::sync_channel(1);
            let worker_factory = Arc::clone(&factory);
            let worker_events = event_tx.clone();
            thread::Builder::new()
                .name(format!("opsis-{}", domain.name()))
                .spawn(move || worker(domain, worker_factory, command_rx, worker_events))?;
            senders.insert(domain, command_tx);
        }

        drop(event_tx);
        Ok(Self {
            senders,
            receiver: event_rx,
        })
    }

    /// Non-blocking. `false` means the worker already has an outstanding job.
    pub fn request(&self, domain: Domain, command: CollectorCommand) -> bool {
        self.senders
            .get(&domain)
            .is_some_and(|sender| sender.try_send(command).is_ok())
    }

    /// Non-blocking drain of completed jobs.
    pub fn drain(&self) -> Vec<CollectorEvent> {
        let mut events = Vec::new();
        while let Ok(event) = self.receiver.try_recv() {
            events.push(event);
        }
        events
    }
}

fn worker(
    domain: Domain,
    factory: PlatformFactory,
    commands: Receiver<CollectorCommand>,
    events: SyncSender<CollectorEvent>,
) {
    SILENCE_COLLECTOR_PANIC.with(|silent| silent.set(true));
    let mut platform = factory();
    while let Ok(command) = commands.recv() {
        let event = match catch_unwind(AssertUnwindSafe(|| execute(domain, &mut platform, command)))
        {
            Ok(event) => event,
            Err(payload) => {
                let message = payload
                    .downcast_ref::<&str>()
                    .map(|s| (*s).to_owned())
                    .or_else(|| payload.downcast_ref::<String>().cloned())
                    .unwrap_or_else(|| "collector panicked".to_owned());
                CollectorEvent::Panicked { domain, message }
            }
        };
        if events.send(event).is_err() {
            break;
        }
    }
}

fn execute(_domain: Domain, platform: &mut Platform, command: CollectorCommand) -> CollectorEvent {
    match command {
        CollectorCommand::SampleSystem => {
            let capabilities = platform.system.capabilities();
            CollectorEvent::System {
                capabilities,
                result: platform.system.sample(),
            }
        }
        CollectorCommand::SampleProcesses => {
            let capabilities = platform.processes.capabilities();
            CollectorEvent::Processes {
                capabilities,
                result: platform.processes.sample(),
            }
        }
        CollectorCommand::QueryProcessControl => CollectorEvent::ProcessControlCapabilities {
            capabilities: platform.process_control.capabilities(),
        },
        CollectorCommand::KillProcess { target } => {
            let capabilities = platform.process_control.capabilities();
            CollectorEvent::ProcessKilled {
                capabilities,
                result: platform.process_control.kill(&target),
            }
        }
        CollectorCommand::TerminateProcess { target } => {
            let capabilities = platform.process_control.capabilities();
            CollectorEvent::ProcessTerminated {
                capabilities,
                result: platform.process_control.terminate(&target),
            }
        }
        CollectorCommand::QueryServiceControl => CollectorEvent::ServiceControlCapabilities {
            capabilities: platform.service_control.capabilities(),
        },
        CollectorCommand::ControlService { target, action } => {
            let capabilities = platform.service_control.capabilities();
            CollectorEvent::ServiceControlled {
                capabilities,
                result: platform.service_control.control(&target, action),
            }
        }
        CollectorCommand::SampleSockets => {
            let capabilities = platform.network.capabilities();
            CollectorEvent::Sockets {
                capabilities,
                result: platform.network.sample_sockets(),
            }
        }
        CollectorCommand::SampleInterfaces => {
            let capabilities = platform.network.capabilities();
            CollectorEvent::Interfaces {
                capabilities,
                result: platform.network.sample_interfaces(),
            }
        }
        CollectorCommand::SampleServices => {
            let capabilities = platform.services.capabilities();
            CollectorEvent::Services {
                capabilities,
                result: platform.services.sample(),
            }
        }
        CollectorCommand::SampleStorage => {
            let capabilities = platform.storage.capabilities();
            CollectorEvent::Storage {
                capabilities,
                result: platform.storage.sample(),
            }
        }
        CollectorCommand::ListLogSources => {
            let capabilities = platform.logs.capabilities();
            CollectorEvent::LogSources {
                capabilities,
                result: platform.logs.list_sources(),
            }
        }
        CollectorCommand::ReadLog {
            source,
            after,
            max_lines,
        } => {
            let capabilities = platform.logs.capabilities();
            let result = platform.logs.read(&source, after.as_ref(), max_lines);
            CollectorEvent::LogPage {
                source,
                capabilities,
                result,
            }
        }
    }
}
