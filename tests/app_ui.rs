use std::time::{Duration, Instant, SystemTime};

use opsis::app::action::{Action, apply};
use opsis::app::state::{AppState, NetworkMode, Overlay, ProcessSort, StorageMode, Tab};
use opsis::config::{RefreshConfig, StartupTab, UiConfig};
use opsis::core::{
    CpuSummary, ErrorKind, FileSystemId, FileSystemInfo, FileSystemKind, InterfaceAddress,
    InterfaceId, InterfaceInfo, LoadAverage, LogCursor, LogEntry, LogLevel, LogPage, LogSource,
    LogSourceId, MemoryInfo, PlatformError, ProcessInfo, ProcessKey, ProcessRef, ProcessState,
    ServiceAction, ServiceControlCapabilities, ServiceId, ServiceInfo, ServiceScope, ServiceState,
    Snapshot, SocketInfo, SocketState, Support, SystemSnapshot, TransportProtocol,
};
use opsis::terminal::{CharacterSet, ColorLevel, DisplayProfile};
use opsis::ui;
use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::layout::Rect;

fn profile() -> DisplayProfile {
    DisplayProfile {
        color: ColorLevel::None,
        characters: CharacterSet::Unicode,
    }
}

fn state(startup_tab: StartupTab) -> AppState {
    AppState::new(
        UiConfig {
            startup_tab,
            ..UiConfig::default()
        },
        RefreshConfig::default(),
        profile(),
    )
}

fn render(state: &AppState, width: u16, height: u16) -> String {
    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend).expect("test backend");
    terminal
        .draw(|frame| ui::draw(frame, state))
        .expect("draw frame");
    let buffer = terminal.backend().buffer();
    let w = buffer.area.width as usize;
    let mut output = String::new();
    for (index, cell) in buffer.content().iter().enumerate() {
        output.push_str(cell.symbol());
        if (index + 1) % w == 0 {
            output.push('\n');
        }
    }
    output
}

fn scrollbar_thumb_row(frame: &str, column: usize) -> Option<usize> {
    frame
        .lines()
        .enumerate()
        .find_map(|(row, line)| (line.chars().nth(column) == Some('█')).then_some(row))
}

#[test]
fn unsupported_opening_is_truthful_and_keeps_the_shell_usable() {
    let mut state = state(StartupTab::Overview);
    state.system.last_attempt_at = Some(SystemTime::UNIX_EPOCH);
    let frame = render(&state, 80, 24);
    assert!(frame.contains("Overview"));
    assert!(frame.contains("Unsupported on this host."));
    assert!(frame.contains("NO DATA"));
    assert!(frame.contains("1-6 tabs"));
    assert!(frame.contains("No issues in inspected sources."));
    assert!(frame.contains("Not inspected: system."));
}

#[test]
fn fake_snapshots_render_without_any_os_provider() {
    let now = SystemTime::UNIX_EPOCH;
    let mut state = state(StartupTab::Processes);
    state.profile = DisplayProfile {
        color: ColorLevel::Ansi16,
        characters: CharacterSet::Unicode,
    };
    state.system_caps.cpu = Support::Supported;
    state.system.accepted(
        SystemSnapshot {
            hostname: Some("atlas-01".to_owned()),
            os_display: Some("Fake Linux".to_owned()),
            uptime: Some(std::time::Duration::from_secs(90_000)),
            load_average: Some(LoadAverage {
                one: 0.42,
                five: 0.31,
                fifteen: 0.28,
            }),
            cpu: Some(CpuSummary {
                logical_count: Some(8),
                usage_percent: Some(23.4),
            }),
            memory: Some(MemoryInfo {
                total_bytes: 16 * 1024 * 1024 * 1024,
                available_bytes: Some(9 * 1024 * 1024 * 1024),
                swap_total_bytes: None,
                swap_used_bytes: None,
            }),
            captured_at: now,
        },
        now,
    );
    state.process_caps.list = Support::Supported;
    state.processes.accepted(
        Snapshot::new(
            vec![
                ProcessInfo {
                    pid: 4242,
                    ppid: Some(1),
                    start_time: None,
                    name: "api".to_owned(),
                    executable: None,
                    command: Some(
                        vec!["/srv/api", "--serve"]
                            .into_iter()
                            .map(str::to_owned)
                            .collect(),
                    ),
                    user: Some("deploy".to_owned()),
                    cpu_percent: Some(12.5),
                    memory_rss_bytes: Some(128 * 1024 * 1024),
                    memory_vms_bytes: None,
                    state: ProcessState::Running,
                    threads: Some(4),
                    nice: Some(0),
                },
                ProcessInfo {
                    pid: 7,
                    ppid: None,
                    start_time: None,
                    name: "kthreadd".to_owned(),
                    executable: None,
                    command: Some(Vec::new()),
                    user: None,
                    cpu_percent: None,
                    memory_rss_bytes: None,
                    memory_vms_bytes: None,
                    state: ProcessState::Sleeping,
                    threads: None,
                    nice: None,
                },
            ],
            now,
            0,
        ),
        now,
    );

    let frame = render(&state, 100, 24);
    assert!(frame.contains("atlas-01"));
    assert!(frame.contains("4242"));
    assert!(frame.contains("/srv/api --serve"));
    assert!(frame.contains("12.5"));
    assert!(frame.contains("kthreadd"));
    assert!(frame.contains("LIVE"));
    assert!(frame.contains("c kill"));
    assert!(!frame.contains("F5 or r"));

    state.process_control_caps.kill = Support::Supported;
    let target = state
        .selected_process_target()
        .expect("selected fake process");
    assert_eq!(target.pid, 4242);
    state.overlay = Some(Overlay::ConfirmKill {
        target: target.clone(),
    });
    let confirm = render(&state, 80, 24);
    assert!(confirm.contains("Confirm process termination"));
    assert!(confirm.contains("Kill PID 4242"));
    assert!(confirm.contains("Enter / y"));
    assert!(confirm.contains("immediate, forceful"));
    apply(&mut state, Action::CancelKill, 2);
    assert!(state.overlay.is_none());

    state.overlay = Some(Overlay::ConfirmTerminate {
        target: target.clone(),
    });
    let graceful = render(&state, 80, 24);
    assert!(graceful.contains("Confirm graceful termination"));
    assert!(graceful.contains("SIGTERM"));
    assert!(graceful.contains("separate force kill"));
    apply(&mut state, Action::CancelTerminate, 2);
    assert!(state.overlay.is_none());

    state.overlay = Some(Overlay::ProcessDetails {
        process: state
            .selected_process_info()
            .expect("selected process details"),
        ui: Default::default(),
    });
    let details = render(&state, 80, 24);
    assert!(details.contains("Process 4242"));
    assert!(details.contains("COMMAND"));
    assert!(details.contains("/srv/api --serve"));
    assert!(details.contains("Resident memory"));
    assert!(details.contains("LIVE"));
    assert!(details.contains("ACTIONS"));
    assert!(details.contains("Kill api (PID 4242)"));
    assert!(details.contains("Refresh selected view"));
    assert!(details.contains("menu"));
    assert!(details.contains("run"));
    assert!(details.contains("close"));
    let mut updated = state
        .selected_process_info()
        .expect("selected process for live update");
    updated.cpu_percent = Some(55.5);
    state
        .processes
        .accepted(Snapshot::new(vec![updated], now, 0), now);
    state.sync_inspector();
    let refreshed = render(&state, 80, 24);
    assert!(refreshed.contains("55.5%"));
    assert!(refreshed.contains("LIVE"));
    assert!(!state.accept_inspector_action());
    assert!(matches!(state.overlay, Some(Overlay::ConfirmKill { .. })));

    state.overlay = Some(Overlay::Help { scroll: 0 });
    let help = render(&state, 80, 24);
    assert!(help.contains("All keybinds"));
    assert!(help.contains("h/l or Left/Right"));
    assert!(help.contains("Filter: type | Enter apply | Esc cancel"));
    assert!(!help.contains("q or Ctrl+C quit app"));

    let max_scroll = ui::help_max_scroll(Rect::new(0, 0, 80, 24));
    assert!(max_scroll > 0);
    state.help_scroll(128, max_scroll);
    let lower_help = render(&state, 80, 24);
    assert!(!help.contains("Shift+F6 or S"));
    assert!(lower_help.contains("Shift+F6 or S"));
    assert!(lower_help.contains("kill process"));
    assert!(lower_help.contains("F3/f follow"));
    assert!(lower_help.contains("double-click opens; drag scrollbar"));
    assert!(lower_help.contains("q or Ctrl+C quit app"));

    let compact_max = ui::help_max_scroll(Rect::new(0, 0, 60, 16));
    assert!(compact_max > max_scroll);
    state.help_scroll(128, compact_max);
    let compact_help = render(&state, 60, 16);
    assert!(compact_help.contains("double-click opens; drag scrollbar"));
    assert!(compact_help.contains("q or Ctrl+C quit app"));
    assert!(compact_help.contains("j/k scroll"));

    state.help_scroll(-128, compact_max);
    let wide_help = render(&state, 120, 36);
    assert!(wide_help.contains("double-click opens; drag scrollbar"));
    assert!(wide_help.contains("All keybinds | Esc or F1 closes"));
}

#[test]
fn small_terminal_message_preserves_quit_instructions() {
    let frame = render(&state(StartupTab::Overview), 40, 10);
    assert!(frame.contains("Terminal too small"));
    assert!(frame.contains("Ctrl+C"));
}

#[test]
fn ascii_profile_renders_ascii_chrome_and_separators() {
    let mut state = state(StartupTab::Overview);
    state.profile = DisplayProfile {
        color: ColorLevel::None,
        characters: CharacterSet::Ascii,
    };
    let frame = render(&state, 80, 24);
    assert!(frame.contains("+-"), "ASCII border was not used");
    assert!(
        frame.is_ascii(),
        "ASCII profile leaked non-ASCII glyphs: {:?}",
        frame
            .chars()
            .filter(|ch| !ch.is_ascii())
            .collect::<String>()
    );
}

#[test]
fn keyboard_actions_navigate_and_filter_without_os_calls() {
    let mut state = state(StartupTab::Overview);
    apply(&mut state, Action::GoTo, 0);
    assert!(matches!(state.overlay, Some(Overlay::GoTo { .. })));
    for ch in "net".chars() {
        apply(&mut state, Action::GoToInput(ch), 0);
    }
    apply(&mut state, Action::GoToAccept, 0);
    assert_eq!(state.tab, Tab::Network);
    assert!(state.overlay.is_none());

    apply(&mut state, Action::NetworkModeNext, 0);
    assert_eq!(state.network_mode, NetworkMode::ListeningBound);
    apply(&mut state, Action::NetworkModeNext, 0);
    assert_eq!(state.network_mode, NetworkMode::AllSockets);

    apply(&mut state, Action::NextTab, 0);
    assert_eq!(state.tab, Tab::Services);
    apply(&mut state, Action::BeginFilter, 0);
    apply(&mut state, Action::InputFilter('n'), 0);
    apply(&mut state, Action::InputFilter('g'), 0);
    apply(&mut state, Action::CancelFilter, 0);
    assert_eq!(state.filter, "");
    assert!(!state.filter_editing);
}

#[test]
fn interface_table_summarizes_addresses_and_details_lists_the_full_inventory() {
    let now = SystemTime::UNIX_EPOCH;
    let mut state = state(StartupTab::Network);
    assert_eq!(state.network_mode, NetworkMode::Interfaces);
    state.network_caps.interfaces = Support::Partial;
    let interface = InterfaceInfo {
        id: InterfaceId::new("Wi-Fi"),
        name: "Wi-Fi".to_owned(),
        display_name: None,
        mac_address: Some("aa:bb:cc:dd:ee:ff".to_owned()),
        addresses: vec![
            InterfaceAddress {
                address: "172.20.0.101".parse().expect("IPv4"),
                prefix_len: 24,
            },
            InterfaceAddress {
                address: "2a14:6700:108:d6::1".parse().expect("IPv6"),
                prefix_len: 64,
            },
        ],
        admin_up: None,
        oper_up: Some(true),
        is_loopback: Some(false),
        mtu: Some(1500),
        link_speed_bps: Some(866_000_000),
        rx_bytes_total: Some(5_000_000),
        tx_bytes_total: Some(2_000_000),
        rx_bytes_per_sec: Some(200.0),
        tx_bytes_per_sec: Some(157.0),
    };
    state
        .interfaces
        .accepted(Snapshot::new(vec![interface.clone()], now, 0), now);

    let table = render(&state, 80, 24);
    assert!(table.contains("Wi-Fi"));
    assert!(table.contains("172.20.0.101/24 +1"));
    assert!(table.contains("RX/s"));
    assert!(table.contains("TX/s"));
    assert!(table.contains("200 B/s"));
    assert!(table.contains("157 B/s"));
    assert!(!table.contains("2a14:6700:108:d6::1"));

    state.overlay = Some(Overlay::InterfaceDetails {
        interface,
        ui: Default::default(),
    });
    let details = render(&state, 80, 24);
    assert!(details.contains("Interface Wi-Fi"));
    assert!(details.contains("LIVE"));
    assert!(details.contains("ACTIONS"));
    assert!(details.contains("Open all network sockets"));
    assert!(details.contains("Refresh selected view"));
    assert!(details.contains("172.20.0.101/24"));
    assert!(details.contains("aa:bb:cc:dd:ee:ff"));
    assert!(details.contains("866.0 Mb/s"));
    assert!(details.contains("RX total"));
    apply(&mut state, Action::InspectorScroll(10), 1);
    let scrolled = render(&state, 80, 24);
    assert!(scrolled.contains("2a14:6700:108:d6::1/64"));
}

#[test]
fn socket_table_keeps_ipv6_ports_visible_and_details_show_full_endpoints() {
    let now = SystemTime::UNIX_EPOCH;
    let mut state = state(StartupTab::Network);
    state.network_mode = NetworkMode::AllSockets;
    state.network_caps.sockets = Support::Supported;
    let socket = SocketInfo {
        protocol: TransportProtocol::Tcp,
        local: "[2a14:6700:108:d600:30a4:1234:5678:90ab]:54321"
            .parse()
            .expect("local IPv6 socket"),
        remote: Some(
            "[2603:1020:705:8::400]:443"
                .parse()
                .expect("remote IPv6 socket"),
        ),
        state: SocketState::Established,
        owner: Some(ProcessRef {
            pid: 17036,
            start_time: None,
            name: Some("chrome.exe".to_owned()),
        }),
        socket_id: None,
    };
    state
        .sockets
        .accepted(Snapshot::new(vec![socket.clone()], now, 0), now);

    let table = render(&state, 80, 24);
    assert!(table.contains("ESTABLISHED"));
    assert!(table.contains("]:443"), "remote port must stay visible");
    assert!(table.contains("]:54321"), "local port must stay visible");
    assert!(table.contains("17036 chrome.exe"));
    assert!(!table.contains("2a14:6700:108:d600:30a4:1234:5678:90ab"));

    state.overlay = Some(Overlay::SocketDetails {
        socket,
        ui: Default::default(),
    });
    state.process_caps.list = Support::Supported;
    state.processes.accepted(
        Snapshot::new(
            vec![ProcessInfo {
                pid: 17_036,
                ppid: None,
                start_time: None,
                name: "chrome.exe".to_owned(),
                executable: None,
                command: None,
                user: None,
                cpu_percent: None,
                memory_rss_bytes: None,
                memory_vms_bytes: None,
                state: ProcessState::Running,
                threads: None,
                nice: None,
            }],
            now,
            0,
        ),
        now,
    );
    let details = render(&state, 80, 24);
    assert!(details.contains("[2a14:6700:108:d600:30a4:1234:5678:90ab]:54321"));
    assert!(details.contains("[2603:1020:705:8::400]:443"));
    assert!(details.contains("17036"));
    assert!(details.contains("chrome.exe"));
    assert!(details.contains("ESTABLISHED"));
    assert!(details.contains("Inspect owning process PID 17036"));
}

#[test]
fn large_socket_list_scrolls_to_keep_the_selected_row_visible() {
    let now = SystemTime::UNIX_EPOCH;
    let mut state = state(StartupTab::Network);
    state.network_mode = NetworkMode::AllSockets;
    state.network_caps.sockets = Support::Supported;
    let sockets = (0..40u32)
        .map(|index| SocketInfo {
            protocol: TransportProtocol::Tcp,
            local: format!("127.0.0.1:{}", 8_000 + index)
                .parse()
                .expect("loopback socket"),
            remote: None,
            state: SocketState::Listen,
            owner: Some(ProcessRef {
                pid: 20_000 + index,
                start_time: None,
                name: Some(format!("worker{index}")),
            }),
            socket_id: None,
        })
        .collect();
    state.sockets.accepted(Snapshot::new(sockets, now, 0), now);
    state.selected = 37;

    let frame = render(&state, 80, 24);
    assert!(frame.contains("of 40"));
    assert!(frame.contains("127.0.0.1:8037"));
    assert!(frame.contains("20037 worker37"));
    assert!(!frame.contains("127.0.0.1:8000"));
    assert!(
        frame.contains('█'),
        "overflowing socket lists need a scrollbar thumb"
    );
    let lower_thumb = scrollbar_thumb_row(&frame, 78).expect("scrollbar thumb");
    state.selected = 0;
    let upper = render(&state, 80, 24);
    let upper_thumb = scrollbar_thumb_row(&upper, 78).expect("scrollbar thumb");
    assert!(
        lower_thumb > upper_thumb,
        "scrollbar thumb must move with the visible row window"
    );
}

#[test]
fn huge_lists_stay_bounded_and_keep_the_selected_row_visible() {
    let started = Instant::now();
    let now = SystemTime::UNIX_EPOCH;

    let mut processes = state(StartupTab::Processes);
    processes.process_caps.list = Support::Supported;
    processes.process_sort = ProcessSort::Pid;
    processes.process_sort_descending = false;
    processes.processes.accepted(
        Snapshot::new(
            (0..50_000u32)
                .map(|index| ProcessInfo {
                    pid: 100_000 + index,
                    ppid: None,
                    start_time: None,
                    name: format!("proc-{index:05}"),
                    executable: None,
                    command: Some(vec![format!("proc-{index:05}")]),
                    user: None,
                    cpu_percent: Some(0.0),
                    memory_rss_bytes: Some(1024),
                    memory_vms_bytes: None,
                    state: ProcessState::Running,
                    threads: None,
                    nice: None,
                })
                .collect(),
            now,
            0,
        ),
        now,
    );
    processes.selected = 49_999;
    let frame = render(&processes, 80, 24);
    assert!(frame.contains("of 50000"));
    assert!(frame.contains("proc-49999"));
    assert!(!frame.contains("proc-00000"));

    let mut sockets = state(StartupTab::Network);
    sockets.network_mode = NetworkMode::AllSockets;
    sockets.network_caps.sockets = Support::Supported;
    sockets.sockets.accepted(
        Snapshot::new(
            (0..50_000u32)
                .map(|index| SocketInfo {
                    protocol: TransportProtocol::Tcp,
                    local: format!("127.0.0.1:{}", 10_000 + index)
                        .parse()
                        .expect("stress socket"),
                    remote: None,
                    state: SocketState::Listen,
                    owner: None,
                    socket_id: Some(u64::from(index)),
                })
                .collect(),
            now,
            0,
        ),
        now,
    );
    sockets.selected = 49_999;
    let frame = render(&sockets, 80, 24);
    assert!(frame.contains("of 50000"));
    assert!(frame.contains(":59999"));
    assert!(!frame.contains(":10000"));

    let mut interfaces = state(StartupTab::Network);
    interfaces.network_caps.interfaces = Support::Supported;
    interfaces.interfaces.accepted(
        Snapshot::new(
            (0..20_000u32)
                .map(|index| InterfaceInfo {
                    id: InterfaceId::new(format!("if{index:05}")),
                    name: format!("if{index:05}"),
                    display_name: None,
                    mac_address: None,
                    addresses: Vec::new(),
                    admin_up: Some(true),
                    oper_up: Some(true),
                    is_loopback: Some(false),
                    mtu: None,
                    link_speed_bps: None,
                    rx_bytes_total: None,
                    tx_bytes_total: None,
                    rx_bytes_per_sec: None,
                    tx_bytes_per_sec: None,
                })
                .collect(),
            now,
            0,
        ),
        now,
    );
    interfaces.selected = 19_999;
    let frame = render(&interfaces, 80, 24);
    assert!(frame.contains("of 20000"));
    assert!(frame.contains("if19999"));
    assert!(!frame.contains("if00000"));

    let mut services = state(StartupTab::Services);
    services.service_caps.list = Support::Supported;
    services.services.accepted(
        Snapshot::new(
            (0..20_000u32)
                .map(|index| ServiceInfo {
                    id: ServiceId {
                        scope: ServiceScope::System,
                        native_name: format!("svc-{index:05}.service"),
                    },
                    display_name: format!("svc-{index:05}.service"),
                    description: None,
                    state: ServiceState::Active,
                    state_detail: None,
                    log_source: None,
                })
                .collect(),
            now,
            0,
        ),
        now,
    );
    services.selected = 19_999;
    let frame = render(&services, 80, 24);
    assert!(frame.contains("of 20000"));
    assert!(frame.contains("svc-19999.service"));
    assert!(!frame.contains("svc-00000.service"));

    let mut storage = state(StartupTab::Storage);
    storage.storage_caps.filesystems = Support::Supported;
    storage.storage.accepted(
        Snapshot::new(
            (0..20_000u32)
                .map(|index| FileSystemInfo {
                    id: FileSystemId::new(format!("stress-{index:05}")),
                    mount_point: format!("/mnt/vol-{index:05}").into(),
                    source: None,
                    fs_type: Some("ext4".to_owned()),
                    kind: FileSystemKind::Local,
                    is_read_only: Some(false),
                    total_bytes: Some(8 * 1024 * 1024 * 1024),
                    used_bytes: Some(1024 * 1024 * 1024),
                    free_bytes: None,
                    available_bytes: Some(7 * 1024 * 1024 * 1024),
                })
                .collect(),
            now,
            0,
        ),
        now,
    );
    storage.selected = 19_999;
    let frame = render(&storage, 80, 24);
    assert!(frame.contains("of 20000"));
    assert!(frame.contains("/mnt/vol-19999"));
    assert!(!frame.contains("/mnt/vol-00000"));

    let mut logs = state(StartupTab::Overview);
    apply(&mut logs, Action::SelectTab(Tab::Logs), 0);
    logs.log_caps.read = Support::Supported;
    logs.logs.sources.accepted(
        vec![LogSource {
            id: LogSourceId::new("stress"),
            label: "Stress".to_owned(),
        }],
        now,
    );
    logs.logs.selected_source = Some(0);
    logs.logs.accept_page(
        log_page(
            "stress",
            (0..2_000u32)
                .map(|index| log_entry(&format!("line-{index:04}")))
                .collect(),
            Some("1999"),
            false,
        ),
        now,
    );
    let frame = render(&logs, 80, 24);
    assert!(frame.contains("2000 retained entries"));
    assert!(frame.contains("line-1999"));
    assert!(!frame.contains("line-0000"));

    let elapsed = started.elapsed();
    eprintln!("huge-list stress rendered all tabs in {elapsed:?}");
    assert!(
        elapsed < Duration::from_secs(10),
        "huge-list rendering exceeded the generous debug-build limit: {elapsed:?}"
    );
}

#[test]
fn storage_table_and_details_keep_capacity_semantics_honest() {
    let now = SystemTime::UNIX_EPOCH;
    let mut state = state(StartupTab::Storage);
    state.storage_caps.filesystems = Support::Partial;
    let filesystem = FileSystemInfo {
        id: FileSystemId::new("C:\\|System"),
        mount_point: "C:\\".into(),
        source: Some("System".to_owned()),
        fs_type: Some("NTFS".to_owned()),
        kind: FileSystemKind::Local,
        is_read_only: Some(false),
        total_bytes: Some(100 * 1024 * 1024 * 1024),
        used_bytes: Some(40 * 1024 * 1024 * 1024),
        free_bytes: None,
        available_bytes: Some(60 * 1024 * 1024 * 1024),
    };
    state
        .storage
        .accepted(Snapshot::new(vec![filesystem.clone()], now, 0), now);

    let table = render(&state, 80, 24);
    assert!(table.contains("40.0 GiB / 100.0 GiB"));
    assert!(table.contains("40.0%"));
    assert!(table.contains("NTFS"));

    state.overlay = Some(Overlay::StorageDetails {
        filesystem,
        ui: Default::default(),
    });
    let details = render(&state, 80, 24);
    assert!(details.contains("Filesystem · C:\\"));
    assert!(details.contains("Available"));
    assert!(details.contains("60.0 GiB"));
    assert!(details.contains("Free"));
    assert!(
        details.contains("—"),
        "unknown free space stays unavailable"
    );
    assert!(details.contains("Show all mounted filesystems"));
}

#[test]
fn overview_uses_aligned_bars_and_structured_activity_columns() {
    let now = SystemTime::UNIX_EPOCH;
    let mut state = state(StartupTab::Overview);
    state.system_caps.cpu = Support::Supported;
    state.system_caps.memory = Support::Supported;
    state.system.accepted(
        SystemSnapshot {
            hostname: Some("atlas-01".to_owned()),
            os_display: Some("Linux 6.12".to_owned()),
            uptime: Some(std::time::Duration::from_secs(90_061)),
            load_average: Some(LoadAverage {
                one: 0.42,
                five: 0.31,
                fifteen: 0.28,
            }),
            cpu: Some(CpuSummary {
                logical_count: Some(8),
                usage_percent: Some(23.4),
            }),
            memory: Some(MemoryInfo {
                total_bytes: 16 * 1024 * 1024 * 1024,
                available_bytes: Some(9 * 1024 * 1024 * 1024),
                swap_total_bytes: Some(4 * 1024 * 1024 * 1024),
                swap_used_bytes: Some(512 * 1024 * 1024),
            }),
            captured_at: now,
        },
        now,
    );
    state.storage_caps.filesystems = Support::Partial;
    state.storage.accepted(
        Snapshot::new(
            vec![FileSystemInfo {
                id: FileSystemId::new("root"),
                mount_point: "/".into(),
                source: Some("/dev/nvme0n1p2".to_owned()),
                fs_type: Some("ext4".to_owned()),
                kind: FileSystemKind::Local,
                is_read_only: Some(false),
                total_bytes: Some(100 * 1024 * 1024 * 1024),
                used_bytes: Some(40 * 1024 * 1024 * 1024),
                free_bytes: Some(60 * 1024 * 1024 * 1024),
                available_bytes: Some(55 * 1024 * 1024 * 1024),
            }],
            now,
            0,
        ),
        now,
    );

    let frame = render(&state, 80, 24);
    let bar_column = |needle: &str| {
        frame
            .lines()
            .find(|line| line.contains(needle) && line.contains('['))
            .and_then(|line| line.find('['))
            .unwrap_or_else(|| panic!("missing bar for {needle}"))
    };
    assert_eq!(bar_column("CPU"), bar_column("Memory"));
    assert_eq!(bar_column("CPU"), bar_column("Swap"));
    assert_eq!(bar_column("CPU"), bar_column("Storage"));
    assert!(frame.contains("Processes"));
    assert!(frame.contains("Filesystems"));
}

#[test]
fn overview_attention_is_an_actionable_list_that_opens_the_matching_view() {
    let now = SystemTime::UNIX_EPOCH;
    let mut state = state(StartupTab::Overview);
    state.service_caps.list = Support::Supported;
    state.service_control_caps.start = Support::Supported;
    state.services.accepted(
        Snapshot::new(
            vec![ServiceInfo {
                id: ServiceId {
                    scope: ServiceScope::System,
                    native_name: "demo-api".to_owned(),
                },
                display_name: "Demo API".to_owned(),
                description: None,
                state: ServiceState::Failed,
                state_detail: Some("stopped · exit code 1".to_owned()),
                log_source: None,
            }],
            now,
            0,
        ),
        now,
    );
    state.storage_caps.filesystems = Support::Partial;
    state.storage.accepted(
        Snapshot::new(
            vec![FileSystemInfo {
                id: FileSystemId::new("root"),
                mount_point: "C:\\".into(),
                source: None,
                fs_type: Some("NTFS".to_owned()),
                kind: FileSystemKind::Local,
                is_read_only: Some(false),
                total_bytes: Some(100),
                used_bytes: Some(100),
                free_bytes: Some(0),
                available_bytes: Some(0),
            }],
            now,
            0,
        ),
        now,
    );
    state.network_caps.interfaces = Support::Partial;
    state.interfaces.accepted(
        Snapshot::new(
            vec![InterfaceInfo {
                id: InterfaceId::new("uplink0"),
                name: "uplink0".to_owned(),
                display_name: None,
                mac_address: None,
                addresses: Vec::new(),
                admin_up: Some(true),
                oper_up: Some(false),
                is_loopback: Some(false),
                mtu: None,
                link_speed_bps: None,
                rx_bytes_total: None,
                tx_bytes_total: None,
                rx_bytes_per_sec: None,
                tx_bytes_per_sec: None,
            }],
            now,
            0,
        ),
        now,
    );

    let frame = render(&state, 80, 24);
    assert!(frame.contains("ATTENTION"));
    assert!(frame.contains("LEVEL"));
    assert!(frame.contains("SOURCE"));
    assert!(frame.contains("DETAIL"));
    assert!(frame.contains("service Demo API failed"));
    assert!(frame.contains("filesystem C:\\ is full"));
    assert!(frame.contains("interface uplink0 is down"));

    apply(&mut state, Action::Move(1), 3);
    assert_eq!(state.selected, 1);
    apply(&mut state, Action::OpenAttentionItem, 3);
    assert_eq!(state.tab, Tab::Storage);
    assert_eq!(state.storage_mode, StorageMode::Capacity);
    assert_eq!(state.filter, "C:\\");
    assert_eq!(state.filtered_storage().len(), 1);

    state.set_tab(Tab::Overview);
    state.filter.clear();
    state.selected = 0;
    apply(&mut state, Action::OpenAttentionItem, 3);
    assert_eq!(state.tab, Tab::Services);
    assert_eq!(state.filter, "demo-api");
    assert_eq!(state.filtered_services().len(), 1);
    assert_eq!(state.filtered_services()[0].state, ServiceState::Failed);
    apply(&mut state, Action::OpenServiceDetails, 1);
    let actions = render(&state, 80, 24);
    assert!(actions.contains("Start service..."));
}

#[test]
fn overview_attention_scrollbar_follows_selection_on_a_short_terminal() {
    let now = SystemTime::UNIX_EPOCH;
    let mut state = state(StartupTab::Overview);
    state.network_caps.interfaces = Support::Partial;
    state.interfaces.accepted(
        Snapshot::new(
            (0..20)
                .map(|index| InterfaceInfo {
                    id: InterfaceId::new(format!("down{index}")),
                    name: format!("down{index}"),
                    display_name: None,
                    mac_address: None,
                    addresses: Vec::new(),
                    admin_up: Some(true),
                    oper_up: Some(false),
                    is_loopback: Some(false),
                    mtu: None,
                    link_speed_bps: None,
                    rx_bytes_total: None,
                    tx_bytes_total: None,
                    rx_bytes_per_sec: None,
                    tx_bytes_per_sec: None,
                })
                .collect(),
            now,
            0,
        ),
        now,
    );
    let top = render(&state, 60, 16);
    assert!(top.contains("down0"));
    assert!(!top.contains("down19"));
    assert!(top.contains('█'));
    let upper_thumb = scrollbar_thumb_row(&top, 58).expect("Overview scrollbar thumb");

    apply(&mut state, Action::Move(15), 20);
    let lower = render(&state, 60, 16);
    assert!(lower.contains("down15"));
    let lower_thumb = scrollbar_thumb_row(&lower, 58).expect("Overview scrollbar thumb");
    assert!(lower_thumb > upper_thumb);
}

#[test]
fn background_list_restoration_never_moves_the_overview_selection() {
    let mut state = state(StartupTab::Overview);
    state.selected = 4;
    state.restore_process_selection(Some(ProcessKey {
        pid: 42,
        start_time: None,
    }));
    assert_eq!(state.selected, 4);
    state.restore_interface_selection(Some(InterfaceId::new("uplink0")));
    assert_eq!(state.selected, 4);
    state.restore_storage_selection(Some(FileSystemId::new("root")));
    assert_eq!(state.selected, 4);
    state.restore_service_selection(Some(ServiceId {
        scope: ServiceScope::System,
        native_name: "demo-api".to_owned(),
    }));
    assert_eq!(
        state.selected, 4,
        "background list refreshes must not reinterpret the Overview row as a domain row"
    );
}

fn buffer_rows(state: &AppState, width: u16, height: u16) -> Vec<String> {
    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend).expect("test backend");
    terminal
        .draw(|frame| ui::draw(frame, state))
        .expect("draw frame");
    let buffer = terminal.backend().buffer();
    let width = buffer.area.width as usize;
    let symbols = buffer
        .content()
        .iter()
        .map(|cell| cell.symbol())
        .collect::<Vec<_>>();
    symbols.chunks(width).map(|row| row.concat()).collect()
}

#[test]
fn rendered_tab_and_row_positions_match_mouse_hit_testing() {
    let area = ratatui::layout::Rect::new(0, 0, 100, 24);
    let mut overview = state(StartupTab::Overview);
    let rows = buffer_rows(&overview, area.width, area.height);
    let screen = opsis::ui::layout::screen_areas(area, &overview).expect("screen geometry");
    let tab_row = &rows[screen.tabs.y as usize];
    let byte_column = tab_row.find("3 Network").expect("rendered Network tab");
    let column = tab_row[..byte_column].chars().count() as u16;
    assert_eq!(
        opsis::ui::layout::tab_index_at(screen.tabs, &overview, column, screen.tabs.y),
        Some(2),
        "clicking the rendered Network label must select Network"
    );
    let labels = Tab::ALL.map(|tab| {
        let index = Tab::ALL.iter().position(|item| *item == tab).unwrap() + 1;
        format!("{index} {}", tab.label())
    });
    let initial_positions = labels
        .iter()
        .map(|label| tab_row.find(label).expect("rendered tab label"))
        .collect::<Vec<_>>();
    for tab in Tab::ALL {
        overview.set_tab(tab);
        let active_rows = buffer_rows(&overview, area.width, area.height);
        let active_tab_row = &active_rows[screen.tabs.y as usize];
        let positions = labels
            .iter()
            .map(|label| {
                active_tab_row
                    .find(label)
                    .expect("stable rendered tab label")
            })
            .collect::<Vec<_>>();
        assert_eq!(
            positions, initial_positions,
            "tabs must not shift when {tab:?} activates"
        );
    }
    overview.set_tab(Tab::Overview);

    let now = SystemTime::UNIX_EPOCH;
    let mut processes = state(StartupTab::Processes);
    processes.process_caps.list = Support::Supported;
    processes.processes.accepted(
        Snapshot::new(
            (0..40u32)
                .map(|index| ProcessInfo {
                    pid: 2000 + index,
                    ppid: None,
                    start_time: None,
                    name: format!("mouseproc-{index:02}"),
                    executable: None,
                    command: Some(vec![format!("mouseproc-{index:02}")]),
                    user: None,
                    cpu_percent: Some(index as f32),
                    memory_rss_bytes: Some(u64::from(index) * 1024),
                    memory_vms_bytes: None,
                    state: ProcessState::Running,
                    threads: None,
                    nice: None,
                })
                .collect(),
            now,
            0,
        ),
        now,
    );
    processes.selected = 20;
    let process_screen =
        opsis::ui::layout::screen_areas(area, &processes).expect("process screen geometry");
    let capacity = process_screen.body.height.saturating_sub(4) as usize;
    processes.reconcile_list_view(
        opsis::app::state::ListView::Processes,
        processes.filtered_processes().len(),
        capacity,
    );
    let rendered = buffer_rows(&processes, area.width, area.height);
    let rendered_process_rows = rendered
        .iter()
        .enumerate()
        .filter(|(_, row)| row.contains("mouseproc-"))
        .collect::<Vec<_>>();
    assert!(rendered_process_rows.len() >= 3);
    for pick in [
        0,
        rendered_process_rows.len() / 2,
        rendered_process_rows.len() - 1,
    ] {
        let (row_index, rendered_row) = rendered_process_rows[pick];
        let hit = opsis::ui::mouse::row_at(area, &processes, 8, row_index as u16)
            .expect("rendered process row is clickable");
        let opsis::ui::mouse::RowHit::Primary(selected) = hit else {
            panic!("process row produced a non-primary hit");
        };
        let selected_process = processes.filtered_processes()[selected];
        assert!(
            rendered_row.contains(&selected_process.name),
            "click at rendered row {row_index} selected {}",
            selected_process.name
        );
        let selected_name = selected_process.name.clone();
        processes.selected = selected;
        processes.reconcile_list_view(
            opsis::app::state::ListView::Processes,
            processes.filtered_processes().len(),
            capacity,
        );
        let redrawn = buffer_rows(&processes, area.width, area.height);
        assert!(
            redrawn[row_index].contains(&selected_name),
            "selecting row {row_index} must not move {selected_name} away from the pointer"
        );
        processes.selected = 20;
        processes.reconcile_list_view(
            opsis::app::state::ListView::Processes,
            processes.filtered_processes().len(),
            capacity,
        );
    }

    let compact = ratatui::layout::Rect::new(0, 0, 60, 16);
    let compact_rows = buffer_rows(&processes, compact.width, compact.height);
    let compact_screen =
        opsis::ui::layout::screen_areas(compact, &processes).expect("compact screen geometry");
    let compact_tabs = &compact_rows[compact_screen.tabs.y as usize];
    let network_column = compact_tabs
        .find("3 Network")
        .expect("compact rendered Network tab");
    assert_eq!(
        opsis::ui::layout::tab_index_at(
            compact_screen.tabs,
            &overview,
            network_column as u16,
            compact_screen.tabs.y,
        ),
        Some(2)
    );
    let compact_process_rows = compact_rows
        .iter()
        .enumerate()
        .filter(|(_, row)| row.contains("mouseproc-"))
        .collect::<Vec<_>>();
    assert!(compact_process_rows.len() >= 3);
    for pick in [
        0,
        compact_process_rows.len() / 2,
        compact_process_rows.len() - 1,
    ] {
        let (row_index, rendered_row) = compact_process_rows[pick];
        let hit = opsis::ui::mouse::row_at(compact, &processes, 4, row_index as u16)
            .expect("compact rendered process row is clickable");
        let opsis::ui::mouse::RowHit::Primary(selected) = hit else {
            panic!("compact process row produced a non-primary hit");
        };
        assert!(rendered_row.contains(&processes.filtered_processes()[selected].name));
    }
}

#[test]
fn data_tabs_sort_by_their_visible_columns_with_stable_ties() {
    use opsis::app::state::{NetworkSort, ServiceSort, StorageSort};
    let now = SystemTime::UNIX_EPOCH;

    let mut network = state(StartupTab::Network);
    network.network_sort = NetworkSort::RxRate;
    network.network_sort_descending = true;
    network.interfaces.accepted(
        Snapshot::new(
            [("slow0", 10.0), ("fast0", 500.0), ("slow1", 10.0)]
                .into_iter()
                .map(|(name, rate)| InterfaceInfo {
                    id: InterfaceId::new(name),
                    name: name.to_owned(),
                    display_name: None,
                    mac_address: None,
                    addresses: Vec::new(),
                    admin_up: Some(true),
                    oper_up: Some(true),
                    is_loopback: Some(false),
                    mtu: None,
                    link_speed_bps: None,
                    rx_bytes_total: None,
                    tx_bytes_total: None,
                    rx_bytes_per_sec: Some(rate),
                    tx_bytes_per_sec: None,
                })
                .collect(),
            now,
            0,
        ),
        now,
    );
    assert_eq!(
        network
            .filtered_interfaces()
            .iter()
            .map(|row| row.name.as_str())
            .collect::<Vec<_>>(),
        vec!["fast0", "slow0", "slow1"]
    );

    let mut services = state(StartupTab::Services);
    services.service_sort = ServiceSort::State;
    services.service_sort_descending = false;
    services.services.accepted(
        Snapshot::new(
            [
                ("active", ServiceState::Active),
                ("failed", ServiceState::Failed),
            ]
            .into_iter()
            .map(|(name, state)| ServiceInfo {
                id: ServiceId {
                    scope: ServiceScope::System,
                    native_name: name.to_owned(),
                },
                display_name: name.to_owned(),
                description: None,
                state,
                state_detail: None,
                log_source: None,
            })
            .collect(),
            now,
            0,
        ),
        now,
    );
    assert_eq!(services.filtered_services()[0].display_name, "failed");

    let mut storage = state(StartupTab::Storage);
    storage.storage_mode = StorageMode::AllMounts;
    storage.storage_sort = StorageSort::Usage;
    storage.storage_sort_descending = true;
    storage.storage.accepted(
        Snapshot::new(
            [("/low", 10u64), ("/high", 90u64)]
                .into_iter()
                .map(|(mount, used)| FileSystemInfo {
                    id: FileSystemId::new(mount),
                    mount_point: mount.into(),
                    source: None,
                    fs_type: Some("ext4".to_owned()),
                    kind: FileSystemKind::Local,
                    is_read_only: Some(false),
                    total_bytes: Some(100),
                    used_bytes: Some(used),
                    free_bytes: None,
                    available_bytes: Some(100 - used),
                })
                .collect(),
            now,
            0,
        ),
        now,
    );
    assert_eq!(
        storage.filtered_storage()[0].mount_point,
        std::path::PathBuf::from("/high")
    );
}

#[test]
fn logs_sort_by_severity_and_follow_resumes_native_time_order() {
    let now = SystemTime::UNIX_EPOCH;
    let mut state = state(StartupTab::Overview);
    state.log_caps.read = Support::Supported;
    state.logs.sources.accepted(
        vec![LogSource {
            id: LogSourceId::new("System"),
            label: "System".to_owned(),
        }],
        now,
    );
    state.logs.selected_source = Some(0);
    let mut warning = log_entry("warning message");
    warning.level = LogLevel::Warning;
    let mut error = log_entry("error message");
    error.level = LogLevel::Error;
    let info = log_entry("info message");
    state.logs.accept_page(
        log_page("System", vec![warning, error, info], Some("3"), false),
        now,
    );
    apply(&mut state, Action::SelectTab(Tab::Logs), 0);
    apply(&mut state, Action::OpenSort, 3);
    apply(&mut state, Action::SortMove(1), 3);
    apply(&mut state, Action::SortAccept, 3);
    assert!(!state.logs.following);
    assert_eq!(
        state
            .filtered_logs()
            .iter()
            .map(|entry| entry.message.as_str())
            .collect::<Vec<_>>(),
        vec!["error message", "warning message", "info message"]
    );
    apply(&mut state, Action::SortReverse, 3);
    assert_eq!(state.filtered_logs()[0].message, "info message");
    apply(&mut state, Action::LogFollowToggle, 3);
    assert!(state.logs.following);
    assert_eq!(
        state.filtered_logs().last().unwrap().message,
        "info message"
    );
}

#[test]
fn service_inspector_actions_are_state_dependent_and_require_confirmation() {
    let now = SystemTime::UNIX_EPOCH;
    let mut state = state(StartupTab::Services);
    state.service_caps.list = Support::Supported;
    state.service_control_caps = ServiceControlCapabilities {
        start: Support::Supported,
        stop: Support::Supported,
        restart: Support::Supported,
    };
    let service = ServiceInfo {
        id: ServiceId {
            scope: ServiceScope::System,
            native_name: "demo-api".to_owned(),
        },
        display_name: "Demo API".to_owned(),
        description: None,
        state: ServiceState::Active,
        state_detail: Some("running · PID 4242".to_owned()),
        log_source: None,
    };
    state
        .services
        .accepted(Snapshot::new(vec![service.clone()], now, 0), now);
    assert_eq!(
        state.service_action_options(&service),
        vec![ServiceAction::Restart, ServiceAction::Stop]
    );

    apply(&mut state, Action::OpenServiceDetails, 1);
    let menu = render(&state, 80, 24);
    assert!(menu.contains("Restart service..."));
    assert!(menu.contains("Stop service..."));
    assert!(!menu.contains("Start service..."));

    apply(&mut state, Action::InspectorMove(1), 1);
    assert!(!state.accept_inspector_action());
    assert!(matches!(
        state.overlay,
        Some(Overlay::ConfirmServiceAction {
            action: ServiceAction::Stop,
            ..
        })
    ));
    let confirm = render(&state, 80, 24);
    assert!(confirm.contains("Stop · Demo API"));
    assert!(confirm.contains("Stops this service"));
    assert!(confirm.contains("Enter / y"));

    let mut stopped = service;
    stopped.state = ServiceState::Inactive;
    assert_eq!(
        state.service_action_options(&stopped),
        vec![ServiceAction::Start]
    );
    apply(&mut state, Action::CancelServiceAction, 1);
    assert!(state.overlay.is_none());
}

#[test]
fn service_inspector_updates_live_and_rebuilds_its_action_menu() {
    let now = SystemTime::UNIX_EPOCH;
    let mut state = state(StartupTab::Services);
    state.service_caps.list = Support::Supported;
    state.service_control_caps = ServiceControlCapabilities {
        start: Support::Supported,
        stop: Support::Supported,
        restart: Support::Supported,
    };
    let mut service = ServiceInfo {
        id: ServiceId {
            scope: ServiceScope::System,
            native_name: "demo-api".to_owned(),
        },
        display_name: "Demo API".to_owned(),
        description: Some("Routes production traffic.".to_owned()),
        state: ServiceState::Failed,
        state_detail: Some("stopped · exit code 1".to_owned()),
        log_source: None,
    };
    state
        .services
        .accepted(Snapshot::new(vec![service.clone()], now, 0), now);
    apply(&mut state, Action::OpenServiceDetails, 1);
    let failed = render(&state, 100, 24);
    assert!(failed.contains("Service · Demo API · LIVE"));
    assert!(failed.contains("Start service..."));
    assert!(failed.contains("Refresh selected view"));
    assert!(failed.contains("LIVE"));

    service.state = ServiceState::Active;
    service.state_detail = Some("running · PID 4242".to_owned());
    state
        .services
        .accepted(Snapshot::new(vec![service], now, 0), now);
    state.sync_inspector();
    let active = render(&state, 100, 24);
    assert!(active.contains("Restart service..."));
    assert!(active.contains("Stop service..."));
    assert!(!active.contains("Start service..."));
    assert!(active.contains("running · PID 4242"));

    assert!(!state.accept_inspector_action());
    assert!(matches!(
        state.overlay,
        Some(Overlay::ConfirmServiceAction {
            action: ServiceAction::Restart,
            ..
        })
    ));
}

#[test]
fn service_inspector_opens_the_known_journal_unit_even_before_logs_are_listed() {
    let now = SystemTime::UNIX_EPOCH;
    let mut state = state(StartupTab::Services);
    state.service_caps.list = Support::Supported;
    let source = LogSourceId::new("journal:unit:demo-api.service");
    state.services.accepted(
        Snapshot::new(
            vec![ServiceInfo {
                id: ServiceId {
                    scope: ServiceScope::System,
                    native_name: "demo-api.service".to_owned(),
                },
                display_name: "demo-api.service".to_owned(),
                description: None,
                state: ServiceState::Inactive,
                state_detail: None,
                log_source: Some(source.clone()),
            }],
            now,
            0,
        ),
        now,
    );
    apply(&mut state, Action::OpenServiceDetails, 1);
    assert!(state.inspector_actions().iter().any(
        |action| matches!(action, opsis::app::state::InspectorAction::OpenLogs(id) if id == &source)
    ));
    assert!(state.accept_inspector_action());
    assert_eq!(state.tab, Tab::Logs);
    assert_eq!(state.logs.pending_source.as_ref(), Some(&source));

    state.logs.accept_sources(
        vec![
            LogSource {
                id: LogSourceId::new("journal:all"),
                label: "All journal".to_owned(),
            },
            LogSource {
                id: LogSourceId::new("journal:kernel"),
                label: "Kernel journal".to_owned(),
            },
        ],
        now,
    );
    assert!(state.logs.pending_source.is_none());
    let index = state.logs.selected_source.expect("selected journal unit");
    assert_eq!(state.logs.sources.value.as_ref().unwrap()[index].id, source);
    assert_eq!(
        state.logs.sources.value.as_ref().unwrap()[index].label,
        "Unit · demo-api.service"
    );
}

#[test]
fn user_service_inspector_opens_and_labels_its_user_journal_source() {
    let now = SystemTime::UNIX_EPOCH;
    let mut state = state(StartupTab::Services);
    state.service_caps.list = Support::Supported;
    let source = LogSourceId::new("journal:user-unit:dev-api.service");
    state.services.accepted(
        Snapshot::new(
            vec![ServiceInfo {
                id: ServiceId {
                    scope: ServiceScope::User,
                    native_name: "dev-api.service".to_owned(),
                },
                display_name: "dev-api.service".to_owned(),
                description: None,
                state: ServiceState::Active,
                state_detail: None,
                log_source: Some(source.clone()),
            }],
            now,
            0,
        ),
        now,
    );
    apply(&mut state, Action::OpenServiceDetails, 1);
    assert!(state.accept_inspector_action());
    assert_eq!(state.tab, Tab::Logs);
    assert_eq!(state.logs.pending_source.as_ref(), Some(&source));

    state.logs.accept_sources(
        vec![LogSource {
            id: LogSourceId::new("journal:all"),
            label: "All journal".to_owned(),
        }],
        now,
    );
    let index = state.logs.selected_source.expect("selected user unit");
    assert_eq!(state.logs.sources.value.as_ref().unwrap()[index].id, source);
    assert_eq!(
        state.logs.sources.value.as_ref().unwrap()[index].label,
        "User unit · dev-api.service"
    );
}

#[test]
fn inspector_actions_navigate_to_related_objects_without_guessing() {
    let now = SystemTime::UNIX_EPOCH;

    let mut network = state(StartupTab::Network);
    let interface = InterfaceInfo {
        id: InterfaceId::new("uplink0"),
        name: "uplink0".to_owned(),
        display_name: None,
        mac_address: None,
        addresses: Vec::new(),
        admin_up: Some(true),
        oper_up: Some(true),
        is_loopback: Some(false),
        mtu: None,
        link_speed_bps: None,
        rx_bytes_total: None,
        tx_bytes_total: None,
        rx_bytes_per_sec: None,
        tx_bytes_per_sec: None,
    };
    network
        .interfaces
        .accepted(Snapshot::new(vec![interface.clone()], now, 0), now);
    apply(&mut network, Action::OpenInterfaceDetails, 1);
    assert!(!network.accept_inspector_action());
    assert_eq!(network.tab, Tab::Network);
    assert_eq!(network.network_mode, NetworkMode::AllSockets);
    assert!(network.overlay.is_none());

    let owned = SocketInfo {
        protocol: TransportProtocol::Tcp,
        local: "127.0.0.1:8080".parse().expect("socket"),
        remote: None,
        state: SocketState::Listen,
        owner: Some(ProcessRef {
            pid: 555,
            start_time: None,
            name: Some("demo".to_owned()),
        }),
        socket_id: None,
    };
    network
        .sockets
        .accepted(Snapshot::new(vec![owned], now, 0), now);
    network.processes.accepted(
        Snapshot::new(
            vec![ProcessInfo {
                pid: 555,
                ppid: None,
                start_time: None,
                name: "demo".to_owned(),
                executable: None,
                command: None,
                user: None,
                cpu_percent: None,
                memory_rss_bytes: None,
                memory_vms_bytes: None,
                state: ProcessState::Running,
                threads: None,
                nice: None,
            }],
            now,
            0,
        ),
        now,
    );
    apply(&mut network, Action::OpenSocketDetails, 1);
    assert!(!network.accept_inspector_action());
    assert_eq!(network.tab, Tab::Processes);
    assert_eq!(network.filter, "555");
    assert_eq!(network.selected_process_info().unwrap().pid, 555);

    let mut storage = state(StartupTab::Storage);
    let filesystem = FileSystemInfo {
        id: FileSystemId::new("root"),
        mount_point: "/".into(),
        source: None,
        fs_type: Some("ext4".to_owned()),
        kind: FileSystemKind::Local,
        is_read_only: Some(false),
        total_bytes: Some(100),
        used_bytes: Some(40),
        free_bytes: None,
        available_bytes: Some(60),
    };
    storage
        .storage
        .accepted(Snapshot::new(vec![filesystem], now, 0), now);
    apply(&mut storage, Action::OpenStorageDetails, 1);
    assert!(!storage.accept_inspector_action());
    assert_eq!(storage.storage_mode, StorageMode::AllMounts);
    assert_eq!(storage.tab, Tab::Storage);

    let mut overview = state(StartupTab::Overview);
    overview.storage_caps.filesystems = Support::Partial;
    overview.storage.accepted(
        Snapshot::new(
            vec![FileSystemInfo {
                id: FileSystemId::new("full"),
                mount_point: "/full".into(),
                source: None,
                fs_type: Some("ext4".to_owned()),
                kind: FileSystemKind::Local,
                is_read_only: Some(false),
                total_bytes: Some(100),
                used_bytes: Some(100),
                free_bytes: Some(0),
                available_bytes: Some(0),
            }],
            now,
            0,
        ),
        now,
    );
    apply(&mut overview, Action::OpenAttentionDetails, 1);
    let popup = render(&overview, 90, 24);
    assert!(popup.contains("Attention · ERROR · LIVE"));
    assert!(popup.contains("Open owning view"));
    assert!(!overview.accept_inspector_action());
    assert_eq!(overview.tab, Tab::Storage);
    assert_eq!(overview.filter, "/full");
}

#[test]
fn every_tab_uses_the_same_button_bar_and_inspector_controls() {
    for startup in [
        StartupTab::Overview,
        StartupTab::Processes,
        StartupTab::Network,
        StartupTab::Services,
        StartupTab::Storage,
    ] {
        let frame = render(&state(startup), 90, 24);
        assert!(frame.contains("tabs"));
        assert!(frame.contains("select"));
        assert!(frame.contains("open"));
        assert!(!frame.contains("actions"));
        assert!(frame.contains("quit"));
        assert!(frame.contains("keys"));
    }
    let mut logs = state(StartupTab::Overview);
    apply(&mut logs, Action::SelectTab(Tab::Logs), 0);
    let frame = render(&logs, 90, 24);
    assert!(frame.contains("tabs"));
    assert!(frame.contains("select"));
    assert!(frame.contains("open"));
    assert!(!frame.contains("actions"));
    assert!(frame.contains("follow"));
    assert!(frame.contains("quit"));
    assert!(frame.contains("keys"));
}

fn log_page(source: &str, entries: Vec<LogEntry>, cursor: Option<&str>, reset: bool) -> LogPage {
    LogPage {
        source: LogSourceId::new(source),
        entries,
        captured_at: SystemTime::UNIX_EPOCH,
        next_cursor: cursor.map(LogCursor::new),
        reset,
    }
}

fn log_entry(message: &str) -> LogEntry {
    LogEntry {
        timestamp: Some(SystemTime::UNIX_EPOCH),
        level: LogLevel::Information,
        provider: Some("Demo provider".to_owned()),
        event_id: Some("42".to_owned()),
        record_id: Some(message.to_owned()),
        message: message.to_owned(),
        truncated: false,
    }
}

#[test]
fn log_follow_ring_and_pause_anchor_preserve_reading_position() {
    let mut state = state(StartupTab::Overview);
    let initial = (0..5).map(|i| log_entry(&format!("line {i}"))).collect();
    state.logs.accept_page(
        log_page("System", initial, Some("5"), false),
        SystemTime::UNIX_EPOCH,
    );
    assert_eq!(state.logs.cursor.as_ref().unwrap().as_str(), "5");
    assert_eq!(state.logs.selected_entry, Some(4));

    let filtered = state.filtered_log_indices();
    state.logs.move_selection(-1, &filtered);
    assert!(!state.logs.following);
    assert_eq!(state.logs.selected_entry, Some(3));
    state.logs.accept_page(
        log_page(
            "System",
            vec![log_entry("line 5"), log_entry("line 6")],
            Some("7"),
            false,
        ),
        SystemTime::UNIX_EPOCH,
    );
    assert_eq!(state.logs.selected_entry, Some(3));
    assert_eq!(
        state
            .logs
            .page
            .value
            .as_ref()
            .unwrap()
            .get(3)
            .unwrap()
            .message,
        "line 3",
        "new entries must not move a paused selection"
    );
    assert_eq!(state.logs.cursor.as_ref().unwrap().as_str(), "7");

    let flood = (7..2010).map(|i| log_entry(&format!("bulk {i}"))).collect();
    state.logs.accept_page(
        log_page("System", flood, Some("2010"), false),
        SystemTime::UNIX_EPOCH,
    );
    let entries = state.logs.page.value.as_ref().unwrap();
    assert_eq!(
        entries.len(),
        opsis::app::state::LogsState::RETAINED_ENTRIES
    );
    assert_eq!(entries.first().unwrap().message, "bulk 10");
    assert_eq!(entries.last().unwrap().message, "bulk 2009");
}

#[test]
fn log_source_picker_and_go_to_use_full_native_source_labels() {
    let now = SystemTime::UNIX_EPOCH;
    let mut state = state(StartupTab::Overview);
    state.log_caps.read = Support::Supported;
    state.logs.sources.accepted(
        vec![
            LogSource {
                id: LogSourceId::new("Application"),
                label: "Application".to_owned(),
            },
            LogSource {
                id: LogSourceId::new("Microsoft-Windows-Kernel-General/Operational"),
                label: "Microsoft-Windows-Kernel-General/Operational".to_owned(),
            },
        ],
        now,
    );
    apply(&mut state, Action::SelectTab(Tab::Logs), 0);
    apply(&mut state, Action::OpenLogSources, 0);
    let picker = render(&state, 100, 24);
    assert!(picker.contains("Log sources"));
    assert!(picker.contains("Microsoft-Windows-Kernel-General/Operational"));
    apply(&mut state, Action::LogSourceMove(1), 0);
    apply(&mut state, Action::LogSourceAccept, 0);
    assert_eq!(state.logs.selected_source, Some(1));
    assert!(state.logs.following);

    state.logs.select_source(0);
    apply(&mut state, Action::GoTo, 0);
    for character in "kernel-general".chars() {
        apply(&mut state, Action::GoToInput(character), 0);
    }
    let destinations = opsis::app::action::go_to_destinations(&state);
    assert!(destinations.iter().any(|destination| {
        destination.label(&state) == "Logs / Microsoft-Windows-Kernel-General/Operational"
    }));
    apply(&mut state, Action::GoToAccept, 0);
    assert_eq!(state.logs.selected_source, Some(1));
}

#[test]
fn log_view_keeps_paused_anchor_and_switches_follow_wrap_and_filter() {
    let now = SystemTime::UNIX_EPOCH;
    let mut state = state(StartupTab::Overview);
    state.log_caps.read = Support::Supported;
    state.logs.sources.accepted(
        vec![LogSource {
            id: LogSourceId::new("System"),
            label: "System".to_owned(),
        }],
        now,
    );
    state.logs.selected_source = Some(0);
    state.logs.accept_page(
        log_page(
            "System",
            (0..10).map(|i| log_entry(&format!("entry-{i}"))).collect(),
            Some("10"),
            false,
        ),
        now,
    );
    apply(&mut state, Action::SelectTab(Tab::Logs), 0);
    let following = render(&state, 90, 16);
    assert!(following.contains("FOLLOW"), "{following}");
    assert!(following.contains("entry-9"));
    assert!(!following.contains("entry-0"));

    apply(&mut state, Action::Move(-1), 10);
    let paused = render(&state, 90, 16);
    assert!(paused.contains("PAUSED"));
    state.logs.accept_page(
        log_page("System", vec![log_entry("entry-10")], Some("11"), false),
        now,
    );
    let still_paused = render(&state, 90, 16);
    assert!(still_paused.contains("entry-8"));
    assert!(!still_paused.contains("entry-10"));

    apply(&mut state, Action::LogFollowToggle, 11);
    let resumed = render(&state, 90, 16);
    assert!(resumed.contains("FOLLOW"));
    assert!(resumed.contains("entry-10"));
    apply(&mut state, Action::LogWrapToggle, 11);
    assert!(render(&state, 90, 16).contains("WRAP"));

    state.filter = "entry-3".to_owned();
    state.select_last_filtered_log();
    let filtered = render(&state, 90, 16);
    assert!(filtered.contains("entry-3"));
    assert!(filtered.contains("1 of 11 visible entries matched"));
}

#[test]
fn restricted_log_channels_are_marked_without_claiming_to_request_access() {
    let now = SystemTime::UNIX_EPOCH;
    let mut state = state(StartupTab::Overview);
    state.log_caps.read = Support::Supported;
    state.logs.sources.accepted(
        vec![
            LogSource {
                id: LogSourceId::new("System"),
                label: "System".to_owned(),
            },
            LogSource {
                id: LogSourceId::new("Security"),
                label: "Security".to_owned(),
            },
        ],
        now,
    );
    state.logs.selected_source = Some(1);
    state.logs.restricted_sources.insert(1);
    state.logs.page.failed(
        PlatformError::new(
            ErrorKind::PermissionDenied,
            "reading Windows Event Log",
            "access denied",
        ),
        now,
    );
    apply(&mut state, Action::SelectTab(Tab::Logs), 0);
    let restricted = render(&state, 100, 24);
    assert!(restricted.contains("RESTRICTED"));
    assert!(restricted.contains("will not elevate or request credentials"));
    assert!(restricted.contains("Press m and choose another source"));

    apply(&mut state, Action::OpenLogSources, 0);
    let picker = render(&state, 100, 24);
    assert!(picker.contains("Security  [restricted - current account]"));
    assert!(picker.contains("never request credentials"));
}

#[test]
fn log_source_picker_scrolls_wrapped_labels_to_the_selected_source() {
    let now = SystemTime::UNIX_EPOCH;
    let mut state = state(StartupTab::Overview);
    state.log_caps.read = Support::Supported;
    let sources = (0..40)
        .map(|index| LogSource {
            id: LogSourceId::new(format!("channel-{index}")),
            label: format!(
                "Microsoft-Windows-Operations-Long-Native-Channel-Name-{index:02}-tail-{index:02}"
            ),
        })
        .collect();
    state.logs.sources.accepted(sources, now);
    state.logs.selected_source = Some(39);
    apply(&mut state, Action::SelectTab(Tab::Logs), 0);
    apply(&mut state, Action::OpenLogSources, 0);
    let picker = render(&state, 80, 24);
    assert!(picker.contains("40 of 40 sources"));
    assert!(
        picker.contains("tail-39"),
        "the selected wrapped label stays visible"
    );
    assert!(
        picker.contains('█'),
        "a long source list shows its scrollbar thumb"
    );
}

#[test]
fn log_entries_support_details_and_investigation_actions() {
    let now = SystemTime::UNIX_EPOCH;
    let mut state = state(StartupTab::Overview);
    state.log_caps.read = Support::Supported;
    state.logs.sources.accepted(
        vec![LogSource {
            id: LogSourceId::new("System"),
            label: "System".to_owned(),
        }],
        now,
    );
    state.logs.selected_source = Some(0);
    let mut entry = log_entry(&"A detailed failure payload. ".repeat(180));
    entry.level = LogLevel::Error;
    entry.provider = Some("Service Control Manager".to_owned());
    entry.event_id = Some("7036".to_owned());
    entry.record_id = Some("811".to_owned());
    state
        .logs
        .accept_page(log_page("System", vec![entry], Some("811"), false), now);
    apply(&mut state, Action::SelectTab(Tab::Logs), 0);
    let table = render(&state, 100, 24);
    assert!(table.contains("ERROR"));
    assert!(table.contains("Service Control Manager"));

    apply(&mut state, Action::OpenLogEntryDetails, 1);
    let details = render(&state, 100, 24);
    assert!(details.contains("Log entry · ERROR"));
    assert!(details.contains("Service Control Manager"));
    assert!(details.contains("7036 / 811"));
    assert!(details.contains("A detailed failure payload"));
    assert!(details.contains("Filter logs by Service Control Manager"));
    assert!(details.contains("Filter logs by event 7036"));
    apply(&mut state, Action::InspectorScroll(10), 1);
    assert!(matches!(
        state.overlay,
        Some(Overlay::LogEntryDetails { ui, .. }) if ui.scroll == 10
    ));

    apply(&mut state, Action::CloseOverlay, 1);
    apply(&mut state, Action::OpenLogEntryDetails, 1);
    assert!(!state.accept_inspector_action());
    assert_eq!(state.filter, "Service Control Manager");
    assert!(state.overlay.is_none());
    apply(&mut state, Action::OpenLogEntryDetails, 1);
    apply(&mut state, Action::InspectorMove(1), 1);
    assert!(!state.accept_inspector_action());
    assert_eq!(state.filter, "7036");
}

#[test]
fn every_tabular_tab_renders_a_scrollbar_for_an_overflowing_list() {
    let now = SystemTime::UNIX_EPOCH;

    let mut processes = state(StartupTab::Processes);
    processes.process_caps.list = Support::Supported;
    processes.processes.accepted(
        Snapshot::new(
            (0..40u32)
                .map(|index| ProcessInfo {
                    pid: 1000 + index,
                    ppid: None,
                    start_time: None,
                    name: format!("proc{index}"),
                    executable: None,
                    command: None,
                    user: None,
                    cpu_percent: None,
                    memory_rss_bytes: None,
                    memory_vms_bytes: None,
                    state: ProcessState::Running,
                    threads: None,
                    nice: None,
                })
                .collect(),
            now,
            0,
        ),
        now,
    );
    processes.selected = 20;
    assert!(render(&processes, 80, 24).contains('█'));

    let mut interfaces = state(StartupTab::Network);
    interfaces.network_caps.interfaces = Support::Partial;
    interfaces.interfaces.accepted(
        Snapshot::new(
            (0..40u32)
                .map(|index| InterfaceInfo {
                    id: InterfaceId::new(format!("if{index}")),
                    name: format!("if{index}"),
                    display_name: None,
                    mac_address: None,
                    addresses: Vec::new(),
                    admin_up: None,
                    oper_up: Some(true),
                    is_loopback: Some(false),
                    mtu: None,
                    link_speed_bps: None,
                    rx_bytes_total: None,
                    tx_bytes_total: None,
                    rx_bytes_per_sec: None,
                    tx_bytes_per_sec: None,
                })
                .collect(),
            now,
            0,
        ),
        now,
    );
    interfaces.selected = 20;
    assert!(render(&interfaces, 80, 24).contains('█'));

    let mut services = state(StartupTab::Services);
    services.service_caps.list = Support::Supported;
    services.services.accepted(
        Snapshot::new(
            (0..40u32)
                .map(|index| ServiceInfo {
                    id: ServiceId {
                        scope: ServiceScope::System,
                        native_name: format!("svc{index}"),
                    },
                    display_name: format!("Service {index}"),
                    description: None,
                    state: ServiceState::Inactive,
                    state_detail: None,
                    log_source: None,
                })
                .collect(),
            now,
            0,
        ),
        now,
    );
    services.selected = 20;
    assert!(render(&services, 80, 24).contains('█'));

    let mut storage = state(StartupTab::Storage);
    storage.storage_caps.filesystems = Support::Partial;
    storage.storage.accepted(
        Snapshot::new(
            (0..40u32)
                .map(|index| FileSystemInfo {
                    id: FileSystemId::new(format!("fs{index}")),
                    mount_point: format!("/mnt/{index}").into(),
                    source: None,
                    fs_type: Some("ext4".to_owned()),
                    kind: FileSystemKind::Local,
                    is_read_only: Some(false),
                    total_bytes: Some(100),
                    used_bytes: Some(40),
                    free_bytes: None,
                    available_bytes: Some(60),
                })
                .collect(),
            now,
            0,
        ),
        now,
    );
    storage.selected = 20;
    assert!(render(&storage, 80, 24).contains('█'));

    let mut logs = state(StartupTab::Overview);
    logs.log_caps.read = Support::Supported;
    logs.logs.sources.accepted(
        vec![LogSource {
            id: LogSourceId::new("System"),
            label: "System".to_owned(),
        }],
        now,
    );
    logs.logs.selected_source = Some(0);
    logs.logs.accept_page(
        log_page(
            "System",
            (0..40)
                .map(|index| log_entry(&format!("log-{index}")))
                .collect(),
            Some("40"),
            false,
        ),
        now,
    );
    apply(&mut logs, Action::SelectTab(Tab::Logs), 0);
    let bottom = render(&logs, 80, 24);
    assert!(bottom.contains('█'));
    let lower_thumb = scrollbar_thumb_row(&bottom, 78).expect("Logs scrollbar thumb");
    apply(&mut logs, Action::Move(-20), 40);
    let upper = render(&logs, 80, 24);
    let upper_thumb = scrollbar_thumb_row(&upper, 78).expect("Logs scrollbar thumb");
    assert!(
        upper_thumb < lower_thumb,
        "Logs scrollbar must follow entry selection inside paused history"
    );
}
