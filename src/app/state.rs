use std::collections::BTreeSet;
use std::time::{Instant, SystemTime};

use crate::config::{RefreshConfig, StartupTab, UiConfig};
use crate::core::{
    FileSystemInfo, InterfaceInfo, LogCapabilities, LogCursor, LogEntry, LogPage, LogSource,
    LogSourceId, NetworkCapabilities, PlatformError, ProcessCapabilities,
    ProcessControlCapabilities, ProcessInfo, ProcessKey, ProcessRef, ProcessTarget, ServiceAction,
    ServiceCapabilities, ServiceControlCapabilities, ServiceId, ServiceInfo, Snapshot, SocketInfo,
    StorageCapabilities, SystemCapabilities, SystemSnapshot,
};
use crate::terminal::DisplayProfile;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Overview,
    Processes,
    Network,
    Services,
    Storage,
    Logs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ListView {
    Attention,
    Processes,
    Interfaces,
    Sockets,
    Services,
    Storage,
}

impl ListView {
    fn index(self) -> usize {
        match self {
            Self::Attention => 0,
            Self::Processes => 1,
            Self::Interfaces => 2,
            Self::Sockets => 3,
            Self::Services => 4,
            Self::Storage => 5,
        }
    }
}

impl Tab {
    pub const ALL: [Tab; 6] = [
        Tab::Overview,
        Tab::Processes,
        Tab::Network,
        Tab::Services,
        Tab::Storage,
        Tab::Logs,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Overview => "Overview",
            Self::Processes => "Processes",
            Self::Network => "Network",
            Self::Services => "Services",
            Self::Storage => "Storage",
            Self::Logs => "Logs",
        }
    }

    pub fn from_startup(tab: StartupTab) -> Self {
        match tab {
            StartupTab::Overview => Self::Overview,
            StartupTab::Processes => Self::Processes,
            StartupTab::Network => Self::Network,
            StartupTab::Services => Self::Services,
            StartupTab::Storage => Self::Storage,
        }
    }

    pub fn from_index(index: usize) -> Option<Self> {
        Self::ALL.get(index).copied()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NetworkMode {
    #[default]
    Interfaces,
    ListeningBound,
    AllSockets,
}

impl NetworkMode {
    pub fn next(self) -> Self {
        match self {
            Self::Interfaces => Self::ListeningBound,
            Self::ListeningBound => Self::AllSockets,
            Self::AllSockets => Self::Interfaces,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StorageMode {
    #[default]
    Capacity,
    AllMounts,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProcessSort {
    #[default]
    Cpu,
    Memory,
    Pid,
    Name,
    State,
}

impl ProcessSort {
    pub const ALL: [ProcessSort; 5] = [Self::Cpu, Self::Memory, Self::Pid, Self::Name, Self::State];

    pub fn label(self) -> &'static str {
        match self {
            Self::Cpu => "CPU usage",
            Self::Memory => "Resident memory",
            Self::Pid => "Process ID",
            Self::Name => "Process name",
            Self::State => "State",
        }
    }

    pub fn default_descending(self) -> bool {
        matches!(self, Self::Cpu | Self::Memory)
    }

    pub fn index(self) -> usize {
        Self::ALL.iter().position(|sort| *sort == self).unwrap_or(0)
    }

    pub fn from_index(index: usize) -> Self {
        Self::ALL.get(index).copied().unwrap_or(Self::Cpu)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum NetworkSort {
    #[default]
    Name,
    Link,
    Address,
    RxRate,
    TxRate,
    Protocol,
    Local,
    Remote,
    State,
    Process,
}

impl NetworkSort {
    pub const INTERFACE_OPTIONS: [Self; 5] = [
        Self::Name,
        Self::Link,
        Self::Address,
        Self::RxRate,
        Self::TxRate,
    ];
    pub const SOCKET_OPTIONS: [Self; 5] = [
        Self::Protocol,
        Self::Local,
        Self::Remote,
        Self::State,
        Self::Process,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "Interface name",
            Self::Link => "Link state",
            Self::Address => "Address",
            Self::RxRate => "RX rate",
            Self::TxRate => "TX rate",
            Self::Protocol => "Protocol",
            Self::Local => "Local endpoint",
            Self::Remote => "Remote endpoint",
            Self::State => "Socket state",
            Self::Process => "Process owner",
        }
    }

    pub fn default_descending(self) -> bool {
        matches!(self, Self::RxRate | Self::TxRate)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ServiceSort {
    #[default]
    Name,
    State,
    Detail,
}

impl ServiceSort {
    pub const ALL: [Self; 3] = [Self::Name, Self::State, Self::Detail];
    pub fn label(self) -> &'static str {
        match self {
            Self::Name => "Service name",
            Self::State => "State",
            Self::Detail => "State detail",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StorageSort {
    #[default]
    Mount,
    FileSystem,
    Class,
    Usage,
    ReadOnly,
}

impl StorageSort {
    pub const ALL: [Self; 5] = [
        Self::Mount,
        Self::FileSystem,
        Self::Class,
        Self::Usage,
        Self::ReadOnly,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Mount => "Mount point",
            Self::FileSystem => "Filesystem type",
            Self::Class => "Filesystem class",
            Self::Usage => "Usage percent",
            Self::ReadOnly => "Read-only state",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LogSort {
    #[default]
    NativeOrder,
    Severity,
    Message,
}

impl LogSort {
    pub const ALL: [Self; 3] = [Self::NativeOrder, Self::Severity, Self::Message];

    pub fn label(self) -> &'static str {
        match self {
            Self::NativeOrder => "Time / native order",
            Self::Severity => "Severity",
            Self::Message => "Provider / message",
        }
    }

    pub fn default_descending(self) -> bool {
        self == Self::Severity
    }
}

impl StorageMode {
    pub fn toggle(self) -> Self {
        match self {
            Self::Capacity => Self::AllMounts,
            Self::AllMounts => Self::Capacity,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Overlay {
    Help {
        scroll: usize,
    },
    GoTo {
        query: String,
        selected: usize,
    },
    ConfirmKill {
        target: ProcessTarget,
    },
    ConfirmTerminate {
        target: ProcessTarget,
    },
    Sort {
        selected: usize,
    },
    ProcessDetails {
        process: ProcessInfo,
        ui: InspectorUi,
    },
    InterfaceDetails {
        interface: InterfaceInfo,
        ui: InspectorUi,
    },
    SocketDetails {
        socket: SocketInfo,
        ui: InspectorUi,
    },
    StorageDetails {
        filesystem: FileSystemInfo,
        ui: InspectorUi,
    },
    ServiceDetails {
        service: ServiceInfo,
        ui: InspectorUi,
    },
    AttentionDetails {
        item: AttentionItem,
        ui: InspectorUi,
    },
    ConfirmServiceAction {
        service: ServiceInfo,
        action: ServiceAction,
    },
    LogSources {
        selected: usize,
    },
    LogEntryDetails {
        source_label: String,
        entry: LogEntry,
        ui: InspectorUi,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InspectorUi {
    pub selected_action: usize,
    pub scroll: usize,
    pub present: bool,
}

impl Default for InspectorUi {
    fn default() -> Self {
        Self {
            selected_action: 0,
            scroll: 0,
            present: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InspectorAction {
    TerminateProcess(ProcessTarget),
    KillProcess(ProcessTarget),
    InspectSocketOwner(ProcessRef),
    OpenAllSockets,
    Service {
        service: ServiceInfo,
        action: ServiceAction,
    },
    OpenLogs(LogSourceId),
    StorageAllMounts,
    LogProvider(String),
    LogEventId(String),
    OpenAttention(AttentionTarget),
    Refresh,
}

impl InspectorAction {
    pub fn label(&self) -> String {
        match self {
            Self::TerminateProcess(target) => {
                format!(
                    "Terminate {} gracefully (PID {})...",
                    target.name, target.pid
                )
            }
            Self::KillProcess(target) => format!("Kill {} (PID {})...", target.name, target.pid),
            Self::InspectSocketOwner(owner) => {
                format!("Inspect owning process PID {}", owner.pid)
            }
            Self::OpenAllSockets => "Open all network sockets".to_owned(),
            Self::Service { action, .. } => format!("{} service...", action.verb()),
            Self::OpenLogs(_) => "Open related logs".to_owned(),
            Self::StorageAllMounts => "Show all mounted filesystems".to_owned(),
            Self::LogProvider(provider) => format!("Filter logs by {provider}"),
            Self::LogEventId(event_id) => format!("Filter logs by event {event_id}"),
            Self::OpenAttention(_) => "Open owning view".to_owned(),
            Self::Refresh => "Refresh selected view".to_owned(),
        }
    }

    pub fn is_destructive(&self) -> bool {
        match self {
            Self::TerminateProcess(_) | Self::KillProcess(_) => true,
            Self::Service { action, .. } => {
                matches!(action, ServiceAction::Stop | ServiceAction::Restart)
            }
            _ => false,
        }
    }
}

#[derive(Debug, Clone)]
pub struct PendingServiceAction {
    pub target: ServiceId,
    pub display_name: String,
    pub action: ServiceAction,
    pub submitted_mono: Instant,
    pub accepted_at: Option<SystemTime>,
    pub accepted_mono: Option<Instant>,
    pub left_prior_state: bool,
}

#[derive(Debug, Clone)]
pub struct PendingGracefulTermination {
    pub target: ProcessTarget,
    pub accepted_at: SystemTime,
    pub accepted_mono: Instant,
}

/// Last good data is kept when a newer collection fails.
#[derive(Debug)]
pub struct DataState<T> {
    pub value: Option<T>,
    pub last_success_at: Option<SystemTime>,
    pub last_success_mono: Option<Instant>,
    pub last_attempt_at: Option<SystemTime>,
    pub in_flight_since: Option<Instant>,
    pub error: Option<PlatformError>,
}

impl<T> Default for DataState<T> {
    fn default() -> Self {
        Self {
            value: None,
            last_success_at: None,
            last_success_mono: None,
            last_attempt_at: None,
            in_flight_since: None,
            error: None,
        }
    }
}

impl<T> DataState<T> {
    pub fn requested(&mut self, now: Instant) {
        self.in_flight_since = Some(now);
    }

    pub fn accepted(&mut self, value: T, now: SystemTime) {
        self.value = Some(value);
        self.last_success_at = Some(now);
        self.last_success_mono = Some(Instant::now());
        self.last_attempt_at = Some(now);
        self.in_flight_since = None;
        self.error = None;
    }

    pub fn failed(&mut self, error: PlatformError, now: SystemTime) {
        self.last_attempt_at = Some(now);
        self.in_flight_since = None;
        self.error = Some(error);
    }

    pub fn is_loading(&self) -> bool {
        self.value.is_none() && self.in_flight_since.is_some() && self.error.is_none()
    }
}

#[derive(Debug)]
pub struct LogsState {
    pub sources: DataState<Vec<LogSource>>,
    pub pending_source: Option<LogSourceId>,
    pub selected_source: Option<usize>,
    pub page: DataState<Vec<LogEntry>>,
    pub cursor: Option<LogCursor>,
    pub selected_entry: Option<usize>,
    pub following: bool,
    pub wrap: bool,
    /// Exclusive end of the frozen viewport while paused. New entries remain
    /// in the ring but cannot move the reader's existing viewport.
    pub paused_view_end: Option<usize>,
    pub view_start: usize,
    pub restricted_sources: BTreeSet<usize>,
}

impl Default for LogsState {
    fn default() -> Self {
        Self {
            sources: DataState::default(),
            pending_source: None,
            selected_source: None,
            page: DataState::default(),
            cursor: None,
            selected_entry: None,
            following: true,
            wrap: false,
            paused_view_end: None,
            view_start: 0,
            restricted_sources: BTreeSet::new(),
        }
    }
}

impl LogsState {
    pub const RETAINED_ENTRIES: usize = 2_000;

    pub fn select_source(&mut self, index: usize) {
        if self.selected_source == Some(index) {
            return;
        }
        self.selected_source = Some(index);
        self.page = DataState::default();
        self.cursor = None;
        self.selected_entry = None;
        self.following = true;
        self.paused_view_end = None;
        self.view_start = usize::MAX;
    }

    pub fn select_source_id(&mut self, source: LogSourceId) {
        if let Some(sources) = self.sources.value.as_mut() {
            let index = sources
                .iter()
                .position(|item| item.id == source)
                .unwrap_or_else(|| {
                    sources.push(LogSource {
                        label: log_source_label(&source),
                        id: source,
                    });
                    sources.len() - 1
                });
            self.pending_source = None;
            self.select_source(index);
        } else {
            self.pending_source = Some(source);
            self.selected_source = None;
            self.page = DataState::default();
            self.cursor = None;
            self.selected_entry = None;
            self.following = true;
            self.paused_view_end = None;
            self.view_start = usize::MAX;
        }
    }

    pub fn accept_sources(&mut self, mut sources: Vec<LogSource>, now: SystemTime) {
        let pending = self.pending_source.take();
        if let Some(pending) = &pending
            && !sources.iter().any(|item| &item.id == pending)
        {
            sources.push(LogSource {
                label: log_source_label(pending),
                id: pending.clone(),
            });
        }
        let source_count = sources.len();
        self.sources.accepted(sources, now);
        self.restricted_sources
            .retain(|index| *index < source_count);
        if let Some(index) = self.selected_source
            && index >= source_count
        {
            self.selected_source = None;
        }
        if let Some(pending) = pending {
            let index = self
                .sources
                .value
                .as_ref()
                .and_then(|sources| sources.iter().position(|item| item.id == pending))
                .unwrap_or(0);
            self.select_source(index);
        } else if self.selected_source.is_none() && source_count > 0 {
            self.select_source(0);
        }
    }

    pub fn accept_page(&mut self, page: LogPage, now: SystemTime) {
        let replace = page.reset || self.cursor.is_none();
        if replace {
            self.page.value = Some(page.entries);
            let len = self.page.value.as_ref().map_or(0, Vec::len);
            self.selected_entry = len.checked_sub(1);
            self.paused_view_end = if self.following { None } else { Some(len) };
        } else {
            let entries = self.page.value.get_or_insert_with(Vec::new);
            entries.extend(page.entries);
            let mut dropped = 0;
            if entries.len() > Self::RETAINED_ENTRIES {
                dropped = entries.len() - Self::RETAINED_ENTRIES;
                entries.drain(..dropped);
            }
            if entries.is_empty() {
                self.selected_entry = None;
            } else if let Some(selected) = &mut self.selected_entry {
                *selected = selected.saturating_sub(dropped).min(entries.len() - 1);
            }
            if let Some(end) = &mut self.paused_view_end {
                *end = end.saturating_sub(dropped).min(entries.len());
            }
            if self.following {
                self.selected_entry = entries.len().checked_sub(1);
                self.paused_view_end = None;
                self.view_start = usize::MAX;
            }
        }
        self.cursor = page
            .next_cursor
            .or_else(|| if replace { None } else { self.cursor.take() });
        self.page.last_success_at = Some(now);
        self.page.last_success_mono = Some(Instant::now());
        self.page.last_attempt_at = Some(now);
        self.page.in_flight_since = None;
        self.page.error = None;
    }

    pub fn move_selection(&mut self, delta: isize, filtered: &[usize]) {
        if filtered.is_empty() {
            self.selected_entry = None;
            return;
        }
        let current = self
            .selected_entry
            .and_then(|selected| filtered.iter().position(|index| *index == selected))
            .unwrap_or(filtered.len() - 1);
        let next = (current as isize + delta).clamp(0, filtered.len() as isize - 1) as usize;
        self.selected_entry = Some(filtered[next]);
        self.view_start = next;
        let raw_last = self
            .page
            .value
            .as_ref()
            .and_then(|entries| entries.len().checked_sub(1));
        if self.selected_entry != raw_last {
            if self.paused_view_end.is_none() {
                self.paused_view_end = Some(raw_last.map_or(0, |last| last + 1));
            }
            self.following = false;
        }
    }

    pub fn jump_to_oldest(&mut self, filtered: &[usize]) {
        if self.following {
            self.paused_view_end = Some(self.page.value.as_ref().map_or(0, Vec::len));
            self.following = false;
        }
        self.selected_entry = filtered.first().copied();
        self.view_start = 0;
        if filtered.len() > 1 {
            self.following = false;
        }
    }

    pub fn jump_to_tail(&mut self, filtered: &[usize]) {
        if !self.following {
            self.paused_view_end = Some(self.page.value.as_ref().map_or(0, Vec::len));
        }
        self.selected_entry = filtered.last().copied();
        self.view_start = usize::MAX;
    }

    pub fn pause_here(&mut self) {
        self.paused_view_end = Some(self.page.value.as_ref().map_or(0, Vec::len));
        self.following = false;
    }

    pub fn resume(&mut self) {
        self.following = true;
        self.paused_view_end = None;
    }

    pub fn visible_entry_limit(&self, total: usize) -> usize {
        if self.following {
            total
        } else {
            self.paused_view_end.unwrap_or(total).min(total)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttentionSeverity {
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AttentionTarget {
    Overview,
    Processes {
        filter: Option<String>,
    },
    Network {
        mode: NetworkMode,
        filter: Option<String>,
    },
    Services {
        filter: Option<String>,
    },
    Storage {
        mode: StorageMode,
        filter: Option<String>,
    },
    Logs,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttentionItem {
    pub severity: AttentionSeverity,
    pub source: &'static str,
    pub text: String,
    pub target: AttentionTarget,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AttentionReport {
    pub issues: Vec<AttentionItem>,
    /// Sources that were probed and could not be inspected. They are never
    /// treated as healthy and are reported beside the issues summary.
    pub not_inspected: Vec<&'static str>,
}

#[derive(Debug)]
pub struct AppState {
    pub ui_config: UiConfig,
    pub refresh: RefreshConfig,
    pub profile: DisplayProfile,
    pub tab: Tab,
    pub overlay: Option<Overlay>,
    pub should_quit: bool,
    pub selected: usize,
    pub filter: String,
    pub filter_editing: bool,
    filter_before_edit: String,
    pub network_mode: NetworkMode,
    pub storage_mode: StorageMode,
    pub process_sort: ProcessSort,
    pub process_sort_descending: bool,
    pub network_sort: NetworkSort,
    pub network_sort_descending: bool,
    pub service_sort: ServiceSort,
    pub service_sort_descending: bool,
    pub storage_sort: StorageSort,
    pub storage_sort_descending: bool,
    pub log_sort: LogSort,
    pub log_sort_descending: bool,
    view_starts: [usize; 6],

    pub system_caps: SystemCapabilities,
    pub process_caps: ProcessCapabilities,
    pub process_control_caps: ProcessControlCapabilities,
    pub process_control_checked: bool,
    pub process_control_pending: Option<ProcessTarget>,
    pub graceful_termination_pending: Option<PendingGracefulTermination>,
    pub network_caps: NetworkCapabilities,
    pub service_caps: ServiceCapabilities,
    pub service_control_caps: ServiceControlCapabilities,
    pub service_control_checked: bool,
    pub service_action_pending: Option<PendingServiceAction>,
    pub storage_caps: StorageCapabilities,
    pub log_caps: LogCapabilities,

    pub system: DataState<SystemSnapshot>,
    pub processes: DataState<Snapshot<ProcessInfo>>,
    pub sockets: DataState<Snapshot<SocketInfo>>,
    pub interfaces: DataState<Snapshot<InterfaceInfo>>,
    pub services: DataState<Snapshot<ServiceInfo>>,
    pub storage: DataState<Snapshot<FileSystemInfo>>,
    pub logs: LogsState,

    pub notice: Option<String>,
    pub slow_notice: Option<String>,
}

impl AppState {
    pub fn new(ui_config: UiConfig, refresh: RefreshConfig, profile: DisplayProfile) -> Self {
        let tab = Tab::from_startup(ui_config.startup_tab);
        Self {
            ui_config,
            refresh,
            profile,
            tab,
            overlay: None,
            should_quit: false,
            selected: 0,
            filter: String::new(),
            filter_editing: false,
            filter_before_edit: String::new(),
            network_mode: NetworkMode::default(),
            storage_mode: StorageMode::default(),
            process_sort: ProcessSort::Cpu,
            process_sort_descending: true,
            network_sort: NetworkSort::Name,
            network_sort_descending: false,
            service_sort: ServiceSort::Name,
            service_sort_descending: false,
            storage_sort: StorageSort::Mount,
            storage_sort_descending: false,
            log_sort: LogSort::NativeOrder,
            log_sort_descending: false,
            view_starts: [0; 6],
            system_caps: SystemCapabilities::default(),
            process_caps: ProcessCapabilities::default(),
            process_control_caps: ProcessControlCapabilities::default(),
            process_control_checked: false,
            process_control_pending: None,
            graceful_termination_pending: None,
            network_caps: NetworkCapabilities::default(),
            service_caps: ServiceCapabilities::default(),
            service_control_caps: ServiceControlCapabilities::default(),
            service_control_checked: false,
            service_action_pending: None,
            storage_caps: StorageCapabilities::default(),
            log_caps: LogCapabilities::default(),
            system: DataState::default(),
            processes: DataState::default(),
            sockets: DataState::default(),
            interfaces: DataState::default(),
            services: DataState::default(),
            storage: DataState::default(),
            logs: LogsState::default(),
            notice: None,
            slow_notice: None,
        }
    }

    pub fn set_tab(&mut self, tab: Tab) {
        if self.tab != tab {
            self.tab = tab;
            self.selected = 0;
            self.filter.clear();
            self.filter_editing = false;
        }
    }

    pub fn active_list_view(&self) -> Option<ListView> {
        match self.tab {
            Tab::Overview => Some(ListView::Attention),
            Tab::Processes => Some(ListView::Processes),
            Tab::Network if self.network_mode == NetworkMode::Interfaces => {
                Some(ListView::Interfaces)
            }
            Tab::Network => Some(ListView::Sockets),
            Tab::Services => Some(ListView::Services),
            Tab::Storage => Some(ListView::Storage),
            Tab::Logs => None,
        }
    }

    pub fn list_start(&self, view: ListView, total: usize, capacity: usize) -> usize {
        stable_view_start(
            self.view_starts[view.index()],
            self.selected,
            total,
            capacity,
        )
    }

    pub fn reconcile_list_view(&mut self, view: ListView, total: usize, capacity: usize) {
        let start = stable_view_start(
            self.view_starts[view.index()],
            self.selected,
            total,
            capacity,
        );
        self.view_starts[view.index()] = start;
    }

    pub fn set_list_start(&mut self, view: ListView, start: usize, total: usize, capacity: usize) {
        self.view_starts[view.index()] = start.min(total.saturating_sub(capacity));
    }

    pub fn begin_filter(&mut self) {
        self.filter_before_edit.clone_from(&self.filter);
        self.filter_editing = true;
        self.selected = 0;
    }

    pub fn finish_filter(&mut self) {
        self.filter_editing = false;
    }

    pub fn cancel_filter(&mut self) {
        self.filter.clone_from(&self.filter_before_edit);
        self.filter_editing = false;
        self.selected = 0;
    }

    pub fn clear_filter(&mut self) {
        self.filter.clear();
        self.filter_before_edit.clear();
        self.selected = 0;
    }

    pub fn move_selection(&mut self, delta: isize, count: usize) {
        if count == 0 {
            self.selected = 0;
        } else {
            let last = count.saturating_sub(1) as isize;
            self.selected = (self.selected as isize + delta).clamp(0, last) as usize;
        }
    }

    pub fn filtered_processes(&self) -> Vec<&ProcessInfo> {
        let mut rows: Vec<_> = self
            .processes
            .value
            .as_ref()
            .map(|snapshot| {
                snapshot
                    .items
                    .iter()
                    .filter(|p| process_matches(p, &self.filter))
                    .collect()
            })
            .unwrap_or_default();
        let descending = self.process_sort_descending;
        rows.sort_by(|a, b| {
            let primary = match self.process_sort {
                ProcessSort::Cpu => compare_optional_f32(a.cpu_percent, b.cpu_percent, descending),
                ProcessSort::Memory => {
                    compare_optional_u64(a.memory_rss_bytes, b.memory_rss_bytes, descending)
                }
                ProcessSort::Pid => ordered(a.pid.cmp(&b.pid), descending),
                ProcessSort::Name => ordered(
                    a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                    descending,
                ),
                ProcessSort::State => {
                    let a = format!("{:?}", a.state);
                    let b = format!("{:?}", b.state);
                    ordered(a.cmp(&b), descending)
                }
            };
            let secondary = if self.process_sort == ProcessSort::Cpu {
                compare_optional_u64(a.memory_rss_bytes, b.memory_rss_bytes, descending)
            } else {
                std::cmp::Ordering::Equal
            };
            primary.then(secondary).then_with(|| a.pid.cmp(&b.pid))
        });
        rows
    }

    pub fn filtered_sockets(&self) -> Vec<&SocketInfo> {
        let all = self.sockets.value.as_ref();
        let mut rows: Vec<&SocketInfo> = all
            .map(|snapshot| {
                snapshot
                    .items
                    .iter()
                    .filter(|s| {
                        (self.network_mode == NetworkMode::AllSockets
                            || matches!(
                                s.state,
                                crate::core::SocketState::Listen | crate::core::SocketState::Bound
                            ))
                            && socket_matches(s, &self.filter)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let descending = self.network_sort_descending;
        rows.sort_by(|a, b| {
            let primary = match self.network_sort {
                NetworkSort::Protocol => {
                    let key = |protocol: crate::core::TransportProtocol| match protocol {
                        crate::core::TransportProtocol::Tcp => 0u8,
                        crate::core::TransportProtocol::Udp => 1u8,
                    };
                    ordered(key(a.protocol).cmp(&key(b.protocol)), descending)
                }
                NetworkSort::Remote => ordered(
                    a.remote
                        .map(|value| value.to_string())
                        .cmp(&b.remote.map(|value| value.to_string())),
                    descending,
                ),
                NetworkSort::State => ordered(
                    format!("{:?}", a.state).cmp(&format!("{:?}", b.state)),
                    descending,
                ),
                NetworkSort::Process => ordered(
                    a.owner
                        .as_ref()
                        .map(|owner| owner.pid)
                        .cmp(&b.owner.as_ref().map(|owner| owner.pid)),
                    descending,
                ),
                _ => ordered(a.local.to_string().cmp(&b.local.to_string()), descending),
            };
            primary
                .then_with(|| a.local.to_string().cmp(&b.local.to_string()))
                .then_with(|| {
                    a.remote
                        .map(|r| r.to_string())
                        .cmp(&b.remote.map(|r| r.to_string()))
                })
                .then_with(|| {
                    a.owner
                        .as_ref()
                        .map(|o| o.pid)
                        .cmp(&b.owner.as_ref().map(|o| o.pid))
                })
        });
        rows
    }

    pub fn filtered_interfaces(&self) -> Vec<&InterfaceInfo> {
        let mut rows: Vec<&InterfaceInfo> = self
            .interfaces
            .value
            .as_ref()
            .map(|snapshot| {
                snapshot
                    .items
                    .iter()
                    .filter(|i| interface_matches(i, &self.filter))
                    .collect()
            })
            .unwrap_or_default();
        let descending = self.network_sort_descending;
        rows.sort_by(|a, b| {
            let primary = match self.network_sort {
                NetworkSort::Link => ordered(
                    a.oper_up.cmp(&b.oper_up).then(a.admin_up.cmp(&b.admin_up)),
                    descending,
                ),
                NetworkSort::Address => ordered(
                    interface_address_summary(a).cmp(&interface_address_summary(b)),
                    descending,
                ),
                NetworkSort::RxRate => {
                    compare_optional_f64(a.rx_bytes_per_sec, b.rx_bytes_per_sec, descending)
                }
                NetworkSort::TxRate => {
                    compare_optional_f64(a.tx_bytes_per_sec, b.tx_bytes_per_sec, descending)
                }
                _ => ordered(
                    a.name.to_lowercase().cmp(&b.name.to_lowercase()),
                    descending,
                ),
            };
            primary.then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        rows
    }

    pub fn filtered_services(&self) -> Vec<&ServiceInfo> {
        let mut rows: Vec<&ServiceInfo> = self
            .services
            .value
            .as_ref()
            .map(|snapshot| {
                snapshot
                    .items
                    .iter()
                    .filter(|s| service_matches(s, &self.filter))
                    .collect()
            })
            .unwrap_or_default();
        let descending = self.service_sort_descending;
        rows.sort_by(|a, b| {
            let primary = match self.service_sort {
                ServiceSort::State => ordered(
                    service_state_rank(a.state).cmp(&service_state_rank(b.state)),
                    descending,
                ),
                ServiceSort::Detail => ordered(
                    a.state_detail
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .cmp(&b.state_detail.as_deref().unwrap_or("").to_lowercase()),
                    descending,
                ),
                ServiceSort::Name => ordered(
                    a.display_name
                        .to_lowercase()
                        .cmp(&b.display_name.to_lowercase()),
                    descending,
                ),
            };
            primary
                .then_with(|| {
                    a.id.native_name
                        .to_lowercase()
                        .cmp(&b.id.native_name.to_lowercase())
                })
                .then_with(|| format!("{:?}", a.id.scope).cmp(&format!("{:?}", b.id.scope)))
        });
        rows
    }

    pub fn filtered_storage(&self) -> Vec<&FileSystemInfo> {
        let mut rows: Vec<_> = self
            .storage
            .value
            .as_ref()
            .map(|snapshot| {
                snapshot
                    .items
                    .iter()
                    .filter(|fs| {
                        (self.storage_mode == StorageMode::AllMounts
                            || fs.kind != crate::core::FileSystemKind::Pseudo)
                            && (self.storage_mode == StorageMode::AllMounts
                                || fs.total_bytes.is_some())
                            && storage_matches(fs, &self.filter)
                    })
                    .collect()
            })
            .unwrap_or_default();
        let descending = self.storage_sort_descending;
        rows.sort_by(|a, b| {
            let primary = match self.storage_sort {
                StorageSort::FileSystem => ordered(
                    a.fs_type
                        .as_deref()
                        .unwrap_or("")
                        .to_lowercase()
                        .cmp(&b.fs_type.as_deref().unwrap_or("").to_lowercase()),
                    descending,
                ),
                StorageSort::Class => ordered(
                    format!("{:?}", a.kind).cmp(&format!("{:?}", b.kind)),
                    descending,
                ),
                StorageSort::Usage => {
                    compare_optional_f64(filesystem_usage(a), filesystem_usage(b), descending)
                }
                StorageSort::ReadOnly => ordered(a.is_read_only.cmp(&b.is_read_only), descending),
                StorageSort::Mount => ordered(
                    a.mount_point
                        .to_string_lossy()
                        .to_lowercase()
                        .cmp(&b.mount_point.to_string_lossy().to_lowercase()),
                    descending,
                ),
            };
            primary.then_with(|| {
                a.mount_point
                    .to_string_lossy()
                    .cmp(&b.mount_point.to_string_lossy())
            })
        });
        rows
    }

    pub fn filtered_logs(&self) -> Vec<&LogEntry> {
        let Some(entries) = &self.logs.page.value else {
            return Vec::new();
        };
        self.filtered_log_indices()
            .into_iter()
            .filter_map(|index| entries.get(index))
            .collect()
    }

    pub fn filtered_log_indices(&self) -> Vec<usize> {
        let Some(entries) = self.logs.page.value.as_ref() else {
            return Vec::new();
        };
        let limit = self.logs.visible_entry_limit(entries.len());
        let mut indices = entries
            .iter()
            .enumerate()
            .take(limit)
            .filter(|(_, entry)| log_matches(entry, &self.filter))
            .map(|(index, _)| index)
            .collect::<Vec<_>>();
        let descending = self.log_sort_descending;
        match self.log_sort {
            LogSort::NativeOrder => {
                if descending {
                    indices.reverse();
                }
            }
            LogSort::Severity => indices.sort_by(|a, b| {
                let rank = |entry: &LogEntry| log_level_rank(entry.level);
                ordered(rank(&entries[*a]).cmp(&rank(&entries[*b])), descending)
                    .then_with(|| a.cmp(b))
            }),
            LogSort::Message => indices.sort_by(|a, b| {
                let key = |entry: &LogEntry| {
                    format!(
                        "{} {}",
                        entry.provider.as_deref().unwrap_or(""),
                        entry.message
                    )
                    .to_lowercase()
                };
                ordered(key(&entries[*a]).cmp(&key(&entries[*b])), descending)
                    .then_with(|| a.cmp(b))
            }),
        }
        indices
    }

    pub fn selected_log_entry(&self) -> Option<LogEntry> {
        let index = self.logs.selected_entry?;
        self.logs.page.value.as_ref()?.get(index).cloned()
    }

    pub fn selected_log_source_label(&self) -> String {
        self.logs
            .selected_source
            .and_then(|index| self.logs.sources.value.as_ref()?.get(index))
            .map(|source| source.label.clone())
            .unwrap_or_else(|| "Logs".to_owned())
    }

    pub fn select_last_filtered_log(&mut self) {
        self.logs.selected_entry = self.filtered_log_indices().last().copied();
        if self.logs.following {
            self.logs.view_start = usize::MAX;
        }
    }

    pub fn active_row_count(&self) -> usize {
        match self.tab {
            Tab::Overview => self.attention_report().issues.len(),
            Tab::Processes => self.filtered_processes().len(),
            Tab::Network if self.network_mode == NetworkMode::Interfaces => {
                self.filtered_interfaces().len()
            }
            Tab::Network => self.filtered_sockets().len(),
            Tab::Services => self.filtered_services().len(),
            Tab::Storage => self.filtered_storage().len(),
            Tab::Logs => self.filtered_logs().len(),
        }
    }

    pub fn sort_options(&self) -> Vec<&'static str> {
        match self.tab {
            Tab::Processes => ProcessSort::ALL.iter().map(|sort| sort.label()).collect(),
            Tab::Network if self.network_mode == NetworkMode::Interfaces => {
                NetworkSort::INTERFACE_OPTIONS
                    .iter()
                    .map(|sort| sort.label())
                    .collect()
            }
            Tab::Network => NetworkSort::SOCKET_OPTIONS
                .iter()
                .map(|sort| sort.label())
                .collect(),
            Tab::Services => ServiceSort::ALL.iter().map(|sort| sort.label()).collect(),
            Tab::Storage => StorageSort::ALL.iter().map(|sort| sort.label()).collect(),
            Tab::Logs => LogSort::ALL.iter().map(|sort| sort.label()).collect(),
            _ => Vec::new(),
        }
    }

    pub fn sort_option_index(&self) -> usize {
        match self.tab {
            Tab::Processes => self.process_sort.index(),
            Tab::Network if self.network_mode == NetworkMode::Interfaces => {
                NetworkSort::INTERFACE_OPTIONS
                    .iter()
                    .position(|sort| *sort == self.network_sort)
                    .unwrap_or(0)
            }
            Tab::Network => NetworkSort::SOCKET_OPTIONS
                .iter()
                .position(|sort| *sort == self.network_sort)
                .unwrap_or(0),
            Tab::Services => ServiceSort::ALL
                .iter()
                .position(|sort| *sort == self.service_sort)
                .unwrap_or(0),
            Tab::Storage => StorageSort::ALL
                .iter()
                .position(|sort| *sort == self.storage_sort)
                .unwrap_or(0),
            Tab::Logs => LogSort::ALL
                .iter()
                .position(|sort| *sort == self.log_sort)
                .unwrap_or(0),
            _ => 0,
        }
    }

    pub fn current_sort_descending(&self) -> bool {
        match self.tab {
            Tab::Processes => self.process_sort_descending,
            Tab::Network => self.network_sort_descending,
            Tab::Services => self.service_sort_descending,
            Tab::Storage => self.storage_sort_descending,
            Tab::Logs => self.log_sort_descending,
            _ => false,
        }
    }

    pub fn apply_sort_choice(&mut self, index: usize) {
        match self.tab {
            Tab::Processes => {
                self.process_sort = ProcessSort::from_index(index);
                self.process_sort_descending = self.process_sort.default_descending();
            }
            Tab::Network if self.network_mode == NetworkMode::Interfaces => {
                if let Some(sort) = NetworkSort::INTERFACE_OPTIONS.get(index) {
                    self.network_sort = *sort;
                    self.network_sort_descending = sort.default_descending();
                }
            }
            Tab::Network => {
                if let Some(sort) = NetworkSort::SOCKET_OPTIONS.get(index) {
                    self.network_sort = *sort;
                    self.network_sort_descending = sort.default_descending();
                }
            }
            Tab::Services => {
                if let Some(sort) = ServiceSort::ALL.get(index) {
                    self.service_sort = *sort;
                    self.service_sort_descending = false;
                }
            }
            Tab::Storage => {
                if let Some(sort) = StorageSort::ALL.get(index) {
                    self.storage_sort = *sort;
                    self.storage_sort_descending = false;
                }
            }
            Tab::Logs => {
                if let Some(sort) = LogSort::ALL.get(index) {
                    self.log_sort = *sort;
                    self.log_sort_descending = sort.default_descending();
                    self.logs.following = false;
                    self.logs.view_start = 0;
                    self.logs.selected_entry = self.filtered_log_indices().first().copied();
                }
            }
            _ => return,
        }
        if self.tab == Tab::Logs {
            self.logs.following = false;
            self.logs.view_start = 0;
            self.logs.selected_entry = self.filtered_log_indices().first().copied();
            return;
        }
        self.selected = 0;
        if let Some(view) = self.active_list_view() {
            self.set_list_start(view, 0, usize::MAX, 1);
        }
    }

    pub fn reverse_sort_direction(&mut self) {
        match self.tab {
            Tab::Processes => self.process_sort_descending = !self.process_sort_descending,
            Tab::Network => self.network_sort_descending = !self.network_sort_descending,
            Tab::Services => self.service_sort_descending = !self.service_sort_descending,
            Tab::Storage => self.storage_sort_descending = !self.storage_sort_descending,
            Tab::Logs => self.log_sort_descending = !self.log_sort_descending,
            _ => return,
        }
        self.selected = 0;
        if let Some(view) = self.active_list_view() {
            self.set_list_start(view, 0, usize::MAX, 1);
        }
    }

    pub fn open_attention_item(&mut self, index: usize) {
        let Some(item) = self.attention_report().issues.get(index).cloned() else {
            return;
        };
        self.open_attention_target(item.target);
    }

    fn open_attention_target(&mut self, target: AttentionTarget) {
        match target {
            AttentionTarget::Overview => {
                self.selected = self.selected.min(self.active_row_count().saturating_sub(1));
            }
            AttentionTarget::Processes { filter } => {
                self.set_tab(Tab::Processes);
                self.filter = filter.unwrap_or_default();
                self.selected = 0;
            }
            AttentionTarget::Network { mode, filter } => {
                self.set_tab(Tab::Network);
                self.network_mode = mode;
                self.filter = filter.unwrap_or_default();
                self.selected = 0;
            }
            AttentionTarget::Services { filter } => {
                self.set_tab(Tab::Services);
                self.filter = filter.unwrap_or_default();
                self.selected = 0;
            }
            AttentionTarget::Storage { mode, filter } => {
                self.set_tab(Tab::Storage);
                self.storage_mode = mode;
                self.filter = filter.unwrap_or_default();
                self.selected = 0;
            }
            AttentionTarget::Logs => {
                self.set_tab(Tab::Logs);
                self.selected = 0;
            }
        }
    }

    pub fn inspector_actions(&self) -> Vec<InspectorAction> {
        let mut actions = Vec::new();
        match &self.overlay {
            Some(Overlay::ProcessDetails { process, ui }) => {
                if ui.present {
                    let target = ProcessTarget::from(process);
                    if self.process_control_caps.terminate.is_available() {
                        actions.push(InspectorAction::TerminateProcess(target.clone()));
                    }
                    if self.process_control_caps.kill.is_available() {
                        actions.push(InspectorAction::KillProcess(target));
                    }
                }
            }
            Some(Overlay::InterfaceDetails { ui, .. }) => {
                if ui.present {
                    actions.push(InspectorAction::OpenAllSockets);
                }
            }
            Some(Overlay::SocketDetails { socket, ui }) => {
                if ui.present
                    && let Some(owner) = &socket.owner
                    && self.processes.value.as_ref().is_some_and(|snapshot| {
                        snapshot.items.iter().any(|process| {
                            process.pid == owner.pid
                                && owner
                                    .start_time
                                    .is_none_or(|start| process.start_time == Some(start))
                        })
                    })
                {
                    actions.push(InspectorAction::InspectSocketOwner(owner.clone()));
                }
            }
            Some(Overlay::ServiceDetails { service, ui }) => {
                if ui.present {
                    actions.extend(self.service_action_options(service).into_iter().map(
                        |action| InspectorAction::Service {
                            service: service.clone(),
                            action,
                        },
                    ));
                    if let Some(source) = &service.log_source {
                        actions.push(InspectorAction::OpenLogs(source.clone()));
                    }
                }
            }
            Some(Overlay::StorageDetails { ui, .. }) => {
                if ui.present && self.storage_mode != StorageMode::AllMounts {
                    actions.push(InspectorAction::StorageAllMounts);
                }
            }
            Some(Overlay::LogEntryDetails { entry, ui, .. }) => {
                if ui.present {
                    if let Some(provider) = &entry.provider {
                        actions.push(InspectorAction::LogProvider(provider.clone()));
                    }
                    if let Some(event_id) = &entry.event_id {
                        actions.push(InspectorAction::LogEventId(event_id.clone()));
                    }
                }
            }
            Some(Overlay::AttentionDetails { item, ui }) => {
                if ui.present && item.target != AttentionTarget::Overview {
                    actions.push(InspectorAction::OpenAttention(item.target.clone()));
                }
            }
            _ => return Vec::new(),
        }
        actions.push(InspectorAction::Refresh);
        actions
    }

    pub fn inspector_move(&mut self, delta: isize) {
        let count = self.inspector_actions().len();
        if count == 0 {
            return;
        }
        if let Some(ui) = inspector_ui_mut(&mut self.overlay) {
            ui.selected_action =
                (ui.selected_action as isize + delta).clamp(0, count as isize - 1) as usize;
        }
    }

    pub fn inspector_scroll(&mut self, delta: isize) {
        if let Some(ui) = inspector_ui_mut(&mut self.overlay) {
            ui.scroll = if delta < 0 {
                ui.scroll.saturating_sub(delta.unsigned_abs())
            } else {
                ui.scroll.saturating_add(delta as usize).min(128)
            };
        }
    }

    pub fn help_scroll(&mut self, delta: isize, max: usize) {
        if let Some(Overlay::Help { scroll }) = &mut self.overlay {
            *scroll = if delta < 0 {
                scroll.saturating_sub(delta.unsigned_abs())
            } else {
                scroll.saturating_add(delta as usize).min(max)
            };
        }
    }

    pub fn set_help_scroll(&mut self, position: usize, max: usize) {
        if let Some(Overlay::Help { scroll }) = &mut self.overlay {
            *scroll = position.min(max);
        }
    }

    pub fn select_inspector_action(&mut self, index: usize) {
        let count = self.inspector_actions().len();
        if count == 0 {
            return;
        }
        if let Some(ui) = inspector_ui_mut(&mut self.overlay) {
            ui.selected_action = index.min(count - 1);
        }
    }

    pub fn set_inspector_scroll_progress(&mut self, numerator: usize, denominator: usize) {
        let position = if denominator <= 1 {
            0
        } else {
            numerator.saturating_mul(128) / (denominator - 1)
        };
        if let Some(ui) = inspector_ui_mut(&mut self.overlay) {
            ui.scroll = position.min(128);
        }
    }

    /// Returns true when the accepted menu action requests an immediate refresh.
    pub fn accept_inspector_action(&mut self) -> bool {
        let actions = self.inspector_actions();
        let Some(selected) = inspector_ui(&self.overlay)
            .map(|ui| ui.selected_action.min(actions.len().saturating_sub(1)))
        else {
            return false;
        };
        let Some(action) = actions.get(selected).cloned() else {
            return false;
        };
        match action {
            InspectorAction::Refresh => {
                self.notice = Some("Refresh requested".to_owned());
                true
            }
            InspectorAction::TerminateProcess(target) => {
                if target.pid == std::process::id() {
                    self.notice = Some("Opsis will not terminate its own process".to_owned());
                } else {
                    self.overlay = Some(Overlay::ConfirmTerminate { target });
                }
                false
            }
            InspectorAction::KillProcess(target) => {
                if target.pid == std::process::id() {
                    self.notice = Some("Opsis will not terminate its own process".to_owned());
                } else {
                    self.overlay = Some(Overlay::ConfirmKill { target });
                }
                false
            }
            InspectorAction::InspectSocketOwner(owner) => {
                self.overlay = None;
                self.set_tab(Tab::Processes);
                self.filter = owner.pid.to_string();
                self.selected = self
                    .filtered_processes()
                    .iter()
                    .position(|process| {
                        process.pid == owner.pid
                            && owner
                                .start_time
                                .is_none_or(|start| process.start_time == Some(start))
                    })
                    .unwrap_or(0);
                false
            }
            InspectorAction::OpenAllSockets => {
                self.overlay = None;
                self.set_tab(Tab::Network);
                self.network_mode = NetworkMode::AllSockets;
                self.selected = 0;
                false
            }
            InspectorAction::Service { service, action } => {
                self.overlay = Some(Overlay::ConfirmServiceAction { service, action });
                false
            }
            InspectorAction::OpenLogs(source) => {
                self.overlay = None;
                self.set_tab(Tab::Logs);
                self.logs.select_source_id(source);
                true
            }
            InspectorAction::StorageAllMounts => {
                self.overlay = None;
                self.storage_mode = StorageMode::AllMounts;
                self.selected = 0;
                false
            }
            InspectorAction::LogProvider(provider) => {
                self.logs.pause_here();
                self.filter = provider;
                self.overlay = None;
                self.select_last_filtered_log();
                false
            }
            InspectorAction::LogEventId(event_id) => {
                self.logs.pause_here();
                self.filter = event_id;
                self.overlay = None;
                self.select_last_filtered_log();
                false
            }
            InspectorAction::OpenAttention(target) => {
                self.overlay = None;
                self.open_attention_target(target);
                false
            }
        }
    }

    pub fn sync_inspector(&mut self) {
        let attention_items = if matches!(self.overlay, Some(Overlay::AttentionDetails { .. })) {
            Some(self.attention_report().issues)
        } else {
            None
        };
        match &mut self.overlay {
            Some(Overlay::ProcessDetails { process, ui }) => {
                let key = ProcessKey::from_process(process);
                if let Some(current) = self.processes.value.as_ref().and_then(|snapshot| {
                    snapshot
                        .items
                        .iter()
                        .find(|item| ProcessKey::from_process(item) == key)
                }) {
                    *process = current.clone();
                    ui.present = true;
                } else {
                    ui.present = false;
                }
            }
            Some(Overlay::InterfaceDetails { interface, ui }) => {
                let id = interface.id.clone();
                if let Some(current) = self
                    .interfaces
                    .value
                    .as_ref()
                    .and_then(|snapshot| snapshot.items.iter().find(|item| item.id == id))
                {
                    *interface = current.clone();
                    ui.present = true;
                } else {
                    ui.present = false;
                }
            }
            Some(Overlay::SocketDetails { socket, ui }) => {
                let last = socket.clone();
                if let Some(current) = self.sockets.value.as_ref().and_then(|snapshot| {
                    snapshot
                        .items
                        .iter()
                        .find(|item| socket_identity(item, &last))
                }) {
                    *socket = current.clone();
                    ui.present = true;
                } else {
                    ui.present = false;
                }
            }
            Some(Overlay::StorageDetails { filesystem, ui }) => {
                let id = filesystem.id.clone();
                if let Some(current) = self
                    .storage
                    .value
                    .as_ref()
                    .and_then(|snapshot| snapshot.items.iter().find(|item| item.id == id))
                {
                    *filesystem = current.clone();
                    ui.present = true;
                } else {
                    ui.present = false;
                }
            }
            Some(Overlay::ServiceDetails { service, ui }) => {
                let id = service.id.clone();
                if let Some(current) = self
                    .services
                    .value
                    .as_ref()
                    .and_then(|snapshot| snapshot.items.iter().find(|item| item.id == id))
                {
                    *service = current.clone();
                    ui.present = true;
                } else {
                    ui.present = false;
                }
            }
            Some(Overlay::LogEntryDetails { entry, ui, .. }) => {
                let last = entry.clone();
                if let Some(current) = self.logs.page.value.as_ref().and_then(|entries| {
                    entries
                        .iter()
                        .rev()
                        .find(|item| log_entry_identity(item, &last))
                }) {
                    *entry = current.clone();
                    ui.present = true;
                } else {
                    ui.present = false;
                }
            }
            Some(Overlay::AttentionDetails { item, ui }) => {
                let target = item.target.clone();
                if let Some(current) = attention_items
                    .unwrap_or_default()
                    .into_iter()
                    .find(|candidate| candidate.target == target)
                {
                    *item = current;
                    ui.present = true;
                } else {
                    ui.present = false;
                }
            }
            _ => {}
        }
    }

    pub fn selected_process_target(&self) -> Option<ProcessTarget> {
        self.selected_process_info()
            .map(|process| ProcessTarget::from(&process))
    }

    pub fn selected_process_info(&self) -> Option<ProcessInfo> {
        let rows = self.filtered_processes();
        rows.get(self.selected.min(rows.len().saturating_sub(1)))
            .map(|process| (*process).clone())
    }

    pub fn restore_process_selection(&mut self, key: Option<ProcessKey>) {
        if self.tab != Tab::Processes {
            return;
        }
        if let Some(key) = key {
            let rows = self.filtered_processes();
            self.selected = rows
                .iter()
                .position(|process| ProcessKey::from_process(process) == key)
                .unwrap_or_else(|| self.selected.min(rows.len().saturating_sub(1)));
        }
    }

    pub fn selected_interface_info(&self) -> Option<InterfaceInfo> {
        let rows = self.filtered_interfaces();
        rows.get(self.selected.min(rows.len().saturating_sub(1)))
            .map(|interface| (*interface).clone())
    }

    pub fn restore_interface_selection(&mut self, id: Option<crate::core::InterfaceId>) {
        if self.tab != Tab::Network || self.network_mode != NetworkMode::Interfaces {
            return;
        }
        if let Some(id) = id {
            let rows = self.filtered_interfaces();
            self.selected = rows
                .iter()
                .position(|interface| interface.id == id)
                .unwrap_or_else(|| self.selected.min(rows.len().saturating_sub(1)));
        }
    }

    pub fn selected_socket_info(&self) -> Option<SocketInfo> {
        let rows = self.filtered_sockets();
        rows.get(self.selected.min(rows.len().saturating_sub(1)))
            .map(|socket| (*socket).clone())
    }

    pub fn selected_storage_info(&self) -> Option<FileSystemInfo> {
        let rows = self.filtered_storage();
        rows.get(self.selected.min(rows.len().saturating_sub(1)))
            .map(|filesystem| (*filesystem).clone())
    }

    pub fn restore_storage_selection(&mut self, id: Option<crate::core::FileSystemId>) {
        if self.tab != Tab::Storage {
            return;
        }
        if let Some(id) = id {
            let rows = self.filtered_storage();
            self.selected = rows
                .iter()
                .position(|filesystem| filesystem.id == id)
                .unwrap_or_else(|| self.selected.min(rows.len().saturating_sub(1)));
        }
    }

    pub fn selected_service_info(&self) -> Option<ServiceInfo> {
        let rows = self.filtered_services();
        rows.get(self.selected.min(rows.len().saturating_sub(1)))
            .map(|service| (*service).clone())
    }

    pub fn restore_service_selection(&mut self, id: Option<ServiceId>) {
        if self.tab != Tab::Services {
            return;
        }
        if let Some(id) = id {
            let rows = self.filtered_services();
            self.selected = rows
                .iter()
                .position(|service| service.id == id)
                .unwrap_or_else(|| self.selected.min(rows.len().saturating_sub(1)));
        }
    }

    pub fn service_action_options(&self, service: &ServiceInfo) -> Vec<ServiceAction> {
        let caps = self.service_control_caps;
        let mut actions = Vec::new();
        match service.state {
            crate::core::ServiceState::Active => {
                if caps.restart.is_available() {
                    actions.push(ServiceAction::Restart);
                }
                if caps.stop.is_available() {
                    actions.push(ServiceAction::Stop);
                }
            }
            crate::core::ServiceState::Inactive | crate::core::ServiceState::Failed
                if caps.start.is_available() =>
            {
                actions.push(ServiceAction::Start);
            }
            _ => {}
        }
        actions
    }

    pub fn attention_report(&self) -> AttentionReport {
        let mut report = AttentionReport::default();
        let system_supported = self.system_caps.cpu.is_available()
            || self.system_caps.memory.is_available()
            || self.system_caps.swap.is_available()
            || self.system_caps.load_average.is_available()
            || self.system.value.is_some();
        let process_supported =
            self.process_caps.list.is_available() || self.processes.value.is_some();
        let sockets_supported =
            self.network_caps.sockets.is_available() || self.sockets.value.is_some();
        let interfaces_supported =
            self.network_caps.interfaces.is_available() || self.interfaces.value.is_some();
        let services_supported =
            self.service_caps.list.is_available() || self.services.value.is_some();
        let storage_supported =
            self.storage_caps.filesystems.is_available() || self.storage.value.is_some();
        let logs_supported = self.log_caps.read.is_available() || self.logs.sources.value.is_some();

        add_source_issue(&mut report.issues, "system", &self.system, system_supported);
        add_source_issue(
            &mut report.issues,
            "processes",
            &self.processes,
            process_supported,
        );
        add_source_issue(
            &mut report.issues,
            "sockets",
            &self.sockets,
            sockets_supported,
        );
        add_source_issue(
            &mut report.issues,
            "interfaces",
            &self.interfaces,
            interfaces_supported,
        );
        add_source_issue(
            &mut report.issues,
            "services",
            &self.services,
            services_supported,
        );
        add_source_issue(
            &mut report.issues,
            "storage",
            &self.storage,
            storage_supported,
        );
        add_source_issue(
            &mut report.issues,
            "log sources",
            &self.logs.sources,
            logs_supported,
        );
        add_source_issue(&mut report.issues, "logs", &self.logs.page, logs_supported);

        if let Some(services) = &self.services.value {
            for service in services
                .items
                .iter()
                .filter(|service| service.state == crate::core::ServiceState::Failed)
            {
                report.issues.push(AttentionItem {
                    severity: AttentionSeverity::Error,
                    source: "Services",
                    text: format!("service {} failed", service.display_name),
                    target: AttentionTarget::Services {
                        filter: Some(service.id.native_name.clone()),
                    },
                });
            }
        }

        if let Some(processes) = &self.processes.value {
            let zombies = processes
                .items
                .iter()
                .filter(|process| process.state == crate::core::ProcessState::Zombie)
                .count();
            if zombies > 0 {
                report.issues.push(AttentionItem {
                    severity: AttentionSeverity::Warning,
                    source: "Processes",
                    text: format!(
                        "{zombies} zombie process{}",
                        if zombies == 1 { "" } else { "es" }
                    ),
                    target: AttentionTarget::Processes {
                        filter: Some("zombie".to_owned()),
                    },
                });
            }
        }

        if let Some(interfaces) = &self.interfaces.value {
            for interface in interfaces.items.iter().filter(|interface| {
                interface.oper_up == Some(false)
                    && interface.admin_up != Some(false)
                    && interface.is_loopback != Some(true)
            }) {
                report.issues.push(AttentionItem {
                    severity: AttentionSeverity::Warning,
                    source: "Network",
                    text: format!("interface {} is down", interface.name),
                    target: AttentionTarget::Network {
                        mode: NetworkMode::Interfaces,
                        filter: Some(interface.name.clone()),
                    },
                });
            }
        }

        if let Some(storage) = &self.storage.value {
            for filesystem in storage.items.iter().filter(|filesystem| {
                filesystem.kind != crate::core::FileSystemKind::Pseudo
                    && matches!(
                        (filesystem.total_bytes, filesystem.used_bytes),
                        (Some(total), Some(used)) if total > 0 && used >= total
                    )
            }) {
                let mount = filesystem.mount_point.to_string_lossy();
                report.issues.push(AttentionItem {
                    severity: AttentionSeverity::Error,
                    source: "Storage",
                    text: format!("filesystem {mount} is full"),
                    target: AttentionTarget::Storage {
                        mode: StorageMode::Capacity,
                        filter: Some(mount.into_owned()),
                    },
                });
            }
        }

        add_partial_issue(&mut report.issues, "processes", &self.processes);
        add_partial_issue(&mut report.issues, "sockets", &self.sockets);
        add_partial_issue(&mut report.issues, "interfaces", &self.interfaces);
        add_partial_issue(&mut report.issues, "services", &self.services);
        add_partial_issue(&mut report.issues, "filesystems", &self.storage);
        report.issues.sort_by_key(|item| match item.severity {
            AttentionSeverity::Error => 0,
            AttentionSeverity::Warning => 1,
        });

        add_source_gap(
            &mut report.not_inspected,
            "system",
            &self.system,
            system_supported,
        );
        add_source_gap(
            &mut report.not_inspected,
            "processes",
            &self.processes,
            process_supported,
        );
        add_source_gap(
            &mut report.not_inspected,
            "sockets",
            &self.sockets,
            sockets_supported,
        );
        add_source_gap(
            &mut report.not_inspected,
            "interfaces",
            &self.interfaces,
            interfaces_supported,
        );
        add_source_gap(
            &mut report.not_inspected,
            "services",
            &self.services,
            services_supported,
        );
        add_source_gap(
            &mut report.not_inspected,
            "storage",
            &self.storage,
            storage_supported,
        );
        add_source_gap(
            &mut report.not_inspected,
            "logs",
            &self.logs.sources,
            logs_supported,
        );

        report
    }
}

fn add_source_issue<T>(
    issues: &mut Vec<AttentionItem>,
    label: &'static str,
    data: &DataState<T>,
    supported: bool,
) {
    if supported && let Some(error) = &data.error {
        issues.push(AttentionItem {
            severity: if data.value.is_some() {
                AttentionSeverity::Warning
            } else {
                AttentionSeverity::Error
            },
            text: if data.value.is_some() {
                format!(
                    "{label} stale (last good {}): {}",
                    stale_age(data.last_success_mono),
                    error.message
                )
            } else {
                format!("{label}: {}", error.message)
            },
            source: collector_source(label),
            target: collector_target(label),
        });
    }
}

fn add_partial_issue<T>(
    issues: &mut Vec<AttentionItem>,
    label: &'static str,
    data: &DataState<Snapshot<T>>,
) {
    if let Some(snapshot) = &data.value
        && snapshot.skipped_items > 0
    {
        issues.push(AttentionItem {
            severity: AttentionSeverity::Warning,
            source: collector_source(label),
            text: format!("{label}: {} item(s) unreadable", snapshot.skipped_items),
            target: partial_target(label),
        });
    }
}

fn collector_source(label: &'static str) -> &'static str {
    match label {
        "system" => "System",
        "processes" => "Processes",
        "sockets" | "interfaces" => "Network",
        "services" => "Services",
        "storage" | "filesystems" => "Storage",
        "logs" | "log sources" => "Logs",
        _ => "Collector",
    }
}

fn collector_target(label: &'static str) -> AttentionTarget {
    match label {
        "processes" => AttentionTarget::Processes { filter: None },
        "sockets" => AttentionTarget::Network {
            mode: NetworkMode::AllSockets,
            filter: None,
        },
        "interfaces" => AttentionTarget::Network {
            mode: NetworkMode::Interfaces,
            filter: None,
        },
        "services" => AttentionTarget::Services { filter: None },
        "storage" => AttentionTarget::Storage {
            mode: StorageMode::Capacity,
            filter: None,
        },
        "logs" | "log sources" => AttentionTarget::Logs,
        _ => AttentionTarget::Overview,
    }
}

fn partial_target(label: &'static str) -> AttentionTarget {
    match label {
        "filesystems" => AttentionTarget::Storage {
            mode: StorageMode::Capacity,
            filter: None,
        },
        other => collector_target(other),
    }
}

fn add_source_gap<T>(
    gaps: &mut Vec<&'static str>,
    label: &'static str,
    data: &DataState<T>,
    supported: bool,
) {
    if data.last_attempt_at.is_some() && data.value.is_none() && !supported {
        gaps.push(label);
    }
}

fn ordered(ordering: std::cmp::Ordering, descending: bool) -> std::cmp::Ordering {
    if descending {
        ordering.reverse()
    } else {
        ordering
    }
}

fn stable_view_start(stored: usize, selected: usize, total: usize, capacity: usize) -> usize {
    if total == 0 || capacity == 0 {
        return 0;
    }
    let max_start = total.saturating_sub(capacity);
    let selected = selected.min(total - 1);
    let mut start = stored.min(max_start);
    if selected < start {
        start = selected;
    } else if selected >= start.saturating_add(capacity) {
        start = selected
            .saturating_add(1)
            .saturating_sub(capacity)
            .min(max_start);
    }
    start
}

fn compare_optional_f32(a: Option<f32>, b: Option<f32>, descending: bool) -> std::cmp::Ordering {
    match (a, b) {
        (Some(a), Some(b)) => {
            let ordering = a.total_cmp(&b);
            ordered(ordering, descending)
        }
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    }
}

fn compare_optional_u64(a: Option<u64>, b: Option<u64>, descending: bool) -> std::cmp::Ordering {
    match (a, b) {
        (Some(a), Some(b)) => ordered(a.cmp(&b), descending),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    }
}

fn compare_optional_f64(a: Option<f64>, b: Option<f64>, descending: bool) -> std::cmp::Ordering {
    match (a, b) {
        (Some(a), Some(b)) => ordered(a.total_cmp(&b), descending),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    }
}

fn interface_address_summary(interface: &InterfaceInfo) -> String {
    interface
        .addresses
        .first()
        .map(|address| address.address.to_string())
        .unwrap_or_default()
}

fn service_state_rank(state: crate::core::ServiceState) -> u8 {
    match state {
        crate::core::ServiceState::Failed => 0,
        crate::core::ServiceState::Active => 1,
        crate::core::ServiceState::Activating => 2,
        crate::core::ServiceState::Deactivating => 3,
        crate::core::ServiceState::Inactive => 4,
        crate::core::ServiceState::Unknown => 5,
    }
}

fn stale_age(at: Option<Instant>) -> String {
    at.map(|at| format!("{}s ago", at.elapsed().as_secs()))
        .unwrap_or_else(|| "unknown".to_owned())
}

fn filesystem_usage(filesystem: &FileSystemInfo) -> Option<f64> {
    let total = filesystem.total_bytes?;
    let used = filesystem.used_bytes?;
    (total > 0).then_some(used as f64 / total as f64 * 100.0)
}

fn contains(haystack: &str, needle: &str) -> bool {
    needle.is_empty() || haystack.to_lowercase().contains(&needle.to_lowercase())
}

fn log_matches(entry: &LogEntry, query: &str) -> bool {
    contains(&entry.message, query)
        || entry
            .provider
            .as_deref()
            .is_some_and(|value| contains(value, query))
        || entry
            .event_id
            .as_deref()
            .is_some_and(|value| contains(value, query))
        || entry
            .record_id
            .as_deref()
            .is_some_and(|value| contains(value, query))
        || contains(entry.level.label(), query)
}

fn log_level_rank(level: crate::core::LogLevel) -> u8 {
    match level {
        crate::core::LogLevel::Critical => 5,
        crate::core::LogLevel::Error => 4,
        crate::core::LogLevel::Warning => 3,
        crate::core::LogLevel::Information => 2,
        crate::core::LogLevel::Verbose => 1,
        crate::core::LogLevel::Unknown => 0,
    }
}

fn log_source_label(source: &LogSourceId) -> String {
    let value = source.as_str();
    if let Some(unit) = value.strip_prefix("journal:user-unit:") {
        return format!("User unit · {unit}");
    }
    if value == "journal:user-all" {
        return "User journal".to_owned();
    }
    value
        .strip_prefix("journal:unit:")
        .map(|unit| format!("Unit · {unit}"))
        .unwrap_or_else(|| value.to_owned())
}

fn inspector_ui(overlay: &Option<Overlay>) -> Option<&InspectorUi> {
    match overlay {
        Some(
            Overlay::ProcessDetails { ui, .. }
            | Overlay::InterfaceDetails { ui, .. }
            | Overlay::SocketDetails { ui, .. }
            | Overlay::StorageDetails { ui, .. }
            | Overlay::ServiceDetails { ui, .. }
            | Overlay::AttentionDetails { ui, .. }
            | Overlay::LogEntryDetails { ui, .. },
        ) => Some(ui),
        _ => None,
    }
}

fn inspector_ui_mut(overlay: &mut Option<Overlay>) -> Option<&mut InspectorUi> {
    match overlay {
        Some(
            Overlay::ProcessDetails { ui, .. }
            | Overlay::InterfaceDetails { ui, .. }
            | Overlay::SocketDetails { ui, .. }
            | Overlay::StorageDetails { ui, .. }
            | Overlay::ServiceDetails { ui, .. }
            | Overlay::AttentionDetails { ui, .. }
            | Overlay::LogEntryDetails { ui, .. },
        ) => Some(ui),
        _ => None,
    }
}

fn socket_identity(current: &SocketInfo, last: &SocketInfo) -> bool {
    if current.socket_id.is_some() && current.socket_id == last.socket_id {
        return true;
    }
    current.protocol == last.protocol
        && current.local == last.local
        && current.remote == last.remote
        && current.owner.as_ref().map(|owner| owner.pid)
            == last.owner.as_ref().map(|owner| owner.pid)
}

fn log_entry_identity(current: &LogEntry, last: &LogEntry) -> bool {
    if current.record_id.is_some() && current.record_id == last.record_id {
        return true;
    }
    current.timestamp == last.timestamp
        && current.provider == last.provider
        && current.event_id == last.event_id
        && current.message == last.message
}

fn process_matches(p: &ProcessInfo, query: &str) -> bool {
    contains(&p.name, query)
        || p.pid.to_string().contains(query)
        || p.user.as_deref().is_some_and(|u| contains(u, query))
        || p.command
            .as_ref()
            .is_some_and(|args| contains(&args.join(" "), query))
}

fn socket_matches(s: &SocketInfo, query: &str) -> bool {
    contains(&s.local.to_string(), query)
        || s.remote.is_some_and(|r| contains(&r.to_string(), query))
        || s.owner.as_ref().is_some_and(|o| {
            o.pid.to_string().contains(query)
                || o.name.as_deref().is_some_and(|n| contains(n, query))
        })
        || contains(&format!("{:?}", s.state), query)
}

fn interface_matches(i: &InterfaceInfo, query: &str) -> bool {
    contains(&i.name, query)
        || i.display_name
            .as_deref()
            .is_some_and(|n| contains(n, query))
        || i.addresses
            .iter()
            .any(|a| contains(&a.address.to_string(), query))
}

fn service_matches(s: &ServiceInfo, query: &str) -> bool {
    contains(&s.display_name, query)
        || contains(&s.id.native_name, query)
        || s.description.as_deref().is_some_and(|d| contains(d, query))
        || contains(&format!("{:?}", s.state), query)
}

fn storage_matches(fs: &FileSystemInfo, query: &str) -> bool {
    contains(&fs.mount_point.to_string_lossy(), query)
        || fs.source.as_deref().is_some_and(|s| contains(s, query))
        || fs.fs_type.as_deref().is_some_and(|t| contains(t, query))
}
