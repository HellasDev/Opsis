use std::time::Duration;

#[cfg(any(target_os = "linux", target_os = "macos"))]
use opsis::core::ErrorKind;
use opsis::core::Support;
#[cfg(any(target_os = "windows", target_os = "linux", target_os = "macos"))]
use opsis::core::{SocketState, TransportProtocol};
use opsis::platform::create_platform;

#[test]
fn native_system_and_processes_produce_a_meaningful_second_sample() {
    let mut platform = create_platform();
    assert!(platform.system.capabilities().memory.is_available());
    assert!(platform.processes.capabilities().list.is_available());
    assert!(platform.network.capabilities().interfaces.is_available());
    assert!(platform.storage.capabilities().filesystems.is_available());

    let first_system = platform.system.sample().expect("first system sample");
    let first_processes = platform.processes.sample().expect("first process sample");
    let first_interfaces = platform
        .network
        .sample_interfaces()
        .expect("first interface sample");
    let storage = platform.storage.sample().expect("storage sample");
    assert!(
        first_system.cpu.and_then(|cpu| cpu.usage_percent).is_none(),
        "CPU must not claim a value before a real delta exists"
    );
    assert!(
        first_processes
            .items
            .iter()
            .all(|process| process.cpu_percent.is_none())
    );
    assert!(!first_interfaces.items.is_empty());
    assert!(first_interfaces.items.iter().all(|interface| {
        interface.rx_bytes_per_sec.is_none() && interface.tx_bytes_per_sec.is_none()
    }));
    assert!(!storage.items.is_empty());
    assert!(storage.items.iter().any(|filesystem| {
        filesystem.total_bytes.is_some_and(|total| total > 0)
            && filesystem.available_bytes.is_some()
            && filesystem.used_bytes.is_some()
    }));

    std::thread::sleep(Duration::from_millis(300));

    let system = platform.system.sample().expect("second system sample");
    let processes = platform.processes.sample().expect("second process sample");
    let interfaces = platform
        .network
        .sample_interfaces()
        .expect("second interface sample");
    assert!(
        system
            .hostname
            .as_deref()
            .is_some_and(|host| !host.is_empty())
    );
    assert!(
        system
            .os_display
            .as_deref()
            .is_some_and(|os| !os.is_empty())
    );
    let memory = system.memory.expect("memory information");
    assert!(memory.total_bytes > 0);
    let cpu = system.cpu.expect("CPU summary");
    assert!(cpu.logical_count.is_some_and(|count| count > 0));
    assert!(
        cpu.usage_percent
            .is_some_and(|usage| usage.is_finite() && (0.0..=100.0).contains(&usage))
    );

    let own_pid = std::process::id();
    let own = processes
        .items
        .iter()
        .find(|process| process.pid == own_pid)
        .expect("the test process must be visible");
    assert!(!own.name.is_empty());
    assert!(own.memory_rss_bytes.is_some_and(|bytes| bytes > 0));
    assert!(
        processes
            .items
            .iter()
            .any(|process| process.cpu_percent.is_some()),
        "at least one process should have a CPU delta after the second sample"
    );
    assert!(!interfaces.items.is_empty());
    assert!(interfaces.items.iter().any(|interface| {
        interface.rx_bytes_per_sec.is_some() && interface.tx_bytes_per_sec.is_some()
    }));
    assert!(
        interfaces
            .items
            .iter()
            .any(|interface| interface.oper_up.is_some())
    );

    // Load average is a native Unix concept. Windows must stay unavailable.
    if cfg!(target_os = "windows") {
        assert_eq!(
            platform.system.capabilities().load_average,
            Support::Unavailable
        );
        assert!(system.load_average.is_none());
        assert_eq!(
            platform.process_control.capabilities().terminate,
            Support::Unavailable,
            "Windows has no graceful process termination API"
        );
    }
}

#[cfg(target_os = "windows")]
#[test]
fn windows_native_socket_tables_include_listeners_and_process_owners() {
    let mut platform = create_platform();
    assert!(platform.network.capabilities().sockets.is_available());
    assert!(platform.network.capabilities().ownership.is_available());
    let snapshot = platform
        .network
        .sample_sockets()
        .expect("Windows socket table");
    assert!(!snapshot.items.is_empty());
    assert!(snapshot.items.iter().any(|socket| {
        socket.protocol == TransportProtocol::Tcp && socket.state == SocketState::Listen
    }));
    assert!(
        snapshot
            .items
            .iter()
            .any(|socket| socket.owner.as_ref().is_some_and(|owner| owner.pid > 0))
    );
    assert!(
        snapshot
            .items
            .iter()
            .any(|socket| socket.protocol == TransportProtocol::Udp)
    );
}

#[cfg(target_os = "windows")]
#[test]
fn windows_service_control_manager_lists_real_services() {
    let mut platform = create_platform();
    assert!(platform.services.capabilities().list.is_available());
    let snapshot = platform.services.sample().expect("Windows services");
    assert!(!snapshot.items.is_empty());
    assert!(
        snapshot
            .items
            .iter()
            .any(|service| service.state == opsis::core::ServiceState::Active)
    );
    assert!(snapshot.items.iter().any(|service| {
        service
            .state_detail
            .as_deref()
            .is_some_and(|detail| detail.contains("PID"))
    }));
    assert!(
        snapshot
            .items
            .iter()
            .all(|service| !service.id.native_name.is_empty())
    );
    assert!(
        snapshot
            .items
            .iter()
            .all(|service| service.state != opsis::core::ServiceState::Failed),
        "SCM current state plus a retained exit code is not proof of a current failure"
    );
}

#[cfg(target_os = "windows")]
#[test]
fn windows_event_log_lists_channels_and_reads_with_a_follow_cursor() {
    let mut platform = create_platform();
    assert!(platform.logs.capabilities().read.is_available());
    assert!(platform.logs.capabilities().follow.is_available());
    let sources = platform
        .logs
        .list_sources()
        .expect("Windows Event Log channels");
    assert!(!sources.is_empty());
    assert_eq!(sources[0].label, "System");
    let system = sources
        .iter()
        .find(|source| source.label == "System")
        .expect("System channel");
    let page = platform
        .logs
        .read(&system.id, None, 5)
        .expect("recent System events");
    assert_eq!(page.source, system.id);
    assert!(!page.reset);
    assert!(page.entries.len() <= 5);
    assert!(
        page.entries
            .iter()
            .all(|entry| !entry.message.contains("<Event"))
    );
    if let Some(cursor) = &page.next_cursor {
        let follow = platform
            .logs
            .read(&system.id, Some(cursor), 5)
            .expect("follow read from Event Record ID cursor");
        assert!(!follow.reset);
        assert!(follow.entries.len() <= 5);
    }
}

#[cfg(target_os = "linux")]
#[test]
fn linux_systemd_service_adapter_is_available_when_the_host_has_systemd() {
    let mut platform = create_platform();
    assert!(platform.services.capabilities().list.is_available());
    match platform.services.sample() {
        Ok(snapshot) => {
            assert!(snapshot.items.iter().all(|service| {
                let scope_prefix = match service.id.scope {
                    opsis::core::ServiceScope::System => "journal:unit:",
                    opsis::core::ServiceScope::User => "journal:user-unit:",
                };
                service.id.native_name.ends_with(".service")
                    && service
                        .log_source
                        .as_ref()
                        .is_none_or(|source| source.as_str().starts_with(scope_prefix))
            }));
        }
        Err(error) => assert!(matches!(
            error.kind,
            ErrorKind::Unavailable | ErrorKind::NotFound | ErrorKind::PermissionDenied
        )),
    }
}

#[cfg(target_os = "linux")]
#[test]
fn linux_journal_adapter_lists_sources_and_reads_when_the_host_exposes_them() {
    let mut platform = create_platform();
    assert!(platform.logs.capabilities().read.is_available());
    let sources = match platform.logs.list_sources() {
        Ok(sources) => sources,
        Err(error) => {
            assert!(matches!(
                error.kind,
                ErrorKind::Unavailable | ErrorKind::NotFound
            ));
            return;
        }
    };
    assert_eq!(sources[0].id.as_str(), "journal:all");
    assert_eq!(sources[1].id.as_str(), "journal:kernel");
    assert!(sources.len() <= 128);
    if let Some(user_journal) = sources
        .iter()
        .find(|source| source.id.as_str() == "journal:user-all")
    {
        match platform.logs.read(&user_journal.id, None, 5) {
            Ok(page) => {
                assert!(page.entries.len() <= 5);
                assert!(page.entries.iter().all(|entry| entry.record_id.is_some()));
            }
            Err(error) => assert!(matches!(
                error.kind,
                ErrorKind::Unavailable | ErrorKind::NotFound | ErrorKind::PermissionDenied
            )),
        }
    }
    assert!(sources.iter().all(|source| {
        source.id.as_str() != "journal:user-unit:bad service"
            && source.id.as_str().len() <= 256 + "journal:user-unit:".len()
    }));
    let all = &sources[0];
    match platform.logs.read(&all.id, None, 5) {
        Ok(page) => {
            assert!(page.entries.len() <= 5);
            assert!(page.entries.iter().all(|entry| entry.record_id.is_some()));
            if let Some(cursor) = page.next_cursor {
                let follow = platform
                    .logs
                    .read(&all.id, Some(&cursor), 5)
                    .expect("journal follow from a native cursor");
                assert!(follow.entries.len() <= 5);
            }
        }
        Err(error) => assert!(matches!(
            error.kind,
            ErrorKind::Unavailable | ErrorKind::NotFound | ErrorKind::PermissionDenied
        )),
    }
}

#[cfg(target_os = "linux")]
#[test]
fn linux_proc_socket_tables_include_endpoints_and_states() {
    let mut platform = create_platform();
    assert!(platform.network.capabilities().sockets.is_available());
    let snapshot = platform
        .network
        .sample_sockets()
        .expect("Linux /proc/net socket tables");
    assert!(!snapshot.items.is_empty());
    assert!(snapshot.items.iter().any(|socket| {
        matches!(
            socket.state,
            SocketState::Listen | SocketState::Bound | SocketState::Established
        )
    }));
    assert!(
        snapshot
            .items
            .iter()
            .any(|socket| socket.protocol == TransportProtocol::Tcp)
    );
}

#[cfg(target_os = "macos")]
#[test]
fn macos_launchd_service_adapter_lists_the_current_user_domain() {
    let mut platform = create_platform();
    assert!(platform.services.capabilities().list.is_available());
    match platform.services.sample() {
        Ok(snapshot) => assert!(snapshot.items.iter().all(|service| {
            matches!(
                service.id.scope,
                opsis::core::ServiceScope::System | opsis::core::ServiceScope::User
            ) && !service.id.native_name.is_empty()
        })),
        Err(error) => assert!(matches!(
            error.kind,
            ErrorKind::Unavailable | ErrorKind::NotFound | ErrorKind::PermissionDenied
        )),
    }
}

#[cfg(target_os = "macos")]
#[test]
fn macos_unified_logging_is_honest_about_query_cost_and_access() {
    let mut platform = create_platform();
    assert!(platform.logs.capabilities().read.is_available());
    let sources = platform
        .logs
        .list_sources()
        .expect("macOS unified log sources");
    assert_eq!(sources[0].id.as_str(), "macos:all");
    match platform.logs.read(&sources[0].id, None, 5) {
        Ok(page) => {
            assert!(page.entries.len() <= 5);
            assert!(page.entries.iter().all(|entry| entry.record_id.is_some()));
        }
        Err(error) => assert!(matches!(
            error.kind,
            opsis::core::ErrorKind::Unavailable
                | opsis::core::ErrorKind::PermissionDenied
                | opsis::core::ErrorKind::TimedOut
        )),
    }
}

#[cfg(target_os = "macos")]
#[test]
fn macos_lsof_socket_table_includes_endpoints_and_states() {
    let mut platform = create_platform();
    assert!(platform.network.capabilities().sockets.is_available());
    let snapshot = platform
        .network
        .sample_sockets()
        .expect("macOS lsof socket table");
    assert!(!snapshot.items.is_empty());
    assert!(snapshot.items.iter().any(|socket| {
        matches!(
            socket.state,
            SocketState::Listen | SocketState::Bound | SocketState::Established
        )
    }));
    assert!(
        snapshot
            .items
            .iter()
            .any(|socket| socket.protocol == TransportProtocol::Tcp)
    );
}
