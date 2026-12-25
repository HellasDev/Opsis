use std::collections::HashMap;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
use windows_sys::Win32::Foundation::{ERROR_INSUFFICIENT_BUFFER, NO_ERROR};
use windows_sys::Win32::NetworkManagement::IpHelper::{
    GetExtendedTcpTable, GetExtendedUdpTable, MIB_TCP_STATE_CLOSE_WAIT, MIB_TCP_STATE_CLOSED,
    MIB_TCP_STATE_CLOSING, MIB_TCP_STATE_DELETE_TCB, MIB_TCP_STATE_ESTAB, MIB_TCP_STATE_FIN_WAIT1,
    MIB_TCP_STATE_FIN_WAIT2, MIB_TCP_STATE_LAST_ACK, MIB_TCP_STATE_LISTEN, MIB_TCP_STATE_RESERVED,
    MIB_TCP_STATE_SYN_RCVD, MIB_TCP_STATE_SYN_SENT, MIB_TCP_STATE_TIME_WAIT, MIB_TCP6ROW_OWNER_PID,
    MIB_TCPROW_OWNER_PID, MIB_UDP6ROW_OWNER_PID, MIB_UDPROW_OWNER_PID, TCP_TABLE_OWNER_PID_ALL,
    UDP_TABLE_OWNER_PID,
};
use windows_sys::Win32::Networking::WinSock::{AF_INET, AF_INET6};

use crate::core::{
    InterfaceInfo, NetworkCapabilities, PlatformError, ProcessRef, Snapshot, SocketInfo,
    SocketState, Support, TransportProtocol,
};

use super::super::native::NativeNetworkProvider;
use super::super::traits::NetworkProvider;

pub(super) struct WindowsNetworkProvider {
    interfaces: NativeNetworkProvider,
    processes: Option<System>,
}

impl WindowsNetworkProvider {
    pub(super) fn new() -> Self {
        Self {
            interfaces: NativeNetworkProvider::new(),
            processes: None,
        }
    }

    fn owners(&mut self) -> Result<HashMap<u32, ProcessRef>, PlatformError> {
        let system = match &mut self.processes {
            Some(system) => system,
            slot => slot.insert(System::new().map_err(|error| {
                PlatformError::unavailable("network socket owners", error.to_string())
            })?),
        };
        system.refresh_processes_specifics(
            ProcessesToUpdate::All,
            true,
            ProcessRefreshKind::nothing(),
        );
        Ok(system
            .processes()
            .iter()
            .map(|(pid, process)| {
                let started = process.start_time();
                (
                    pid.as_u32(),
                    ProcessRef {
                        pid: pid.as_u32(),
                        start_time: (started > 0)
                            .then(|| UNIX_EPOCH + Duration::from_secs(started)),
                        name: Some(process.name().to_string_lossy().into_owned()),
                    },
                )
            })
            .collect())
    }
}

impl NetworkProvider for WindowsNetworkProvider {
    fn capabilities(&self) -> NetworkCapabilities {
        NetworkCapabilities {
            sockets: Support::Supported,
            ownership: Support::Partial,
            interfaces: Support::Partial,
            traffic: Support::Partial,
        }
    }

    fn sample_sockets(&mut self) -> Result<Snapshot<SocketInfo>, PlatformError> {
        let owners = self.owners()?;
        let tcp4 = query_table(true, u32::from(AF_INET), TCP_TABLE_OWNER_PID_ALL)?;
        let tcp6 = query_table(true, u32::from(AF_INET6), TCP_TABLE_OWNER_PID_ALL)?;
        let udp4 = query_table(false, u32::from(AF_INET), UDP_TABLE_OWNER_PID)?;
        let udp6 = query_table(false, u32::from(AF_INET6), UDP_TABLE_OWNER_PID)?;

        let mut items = Vec::new();
        // SAFETY: Each buffer was filled successfully by the matching IP Helper
        // table call and has at least the alignment/length required by its header.
        unsafe {
            parse_tcp4(&tcp4, &owners, &mut items);
            parse_tcp6(&tcp6, &owners, &mut items);
            parse_udp4(&udp4, &owners, &mut items);
            parse_udp6(&udp6, &owners, &mut items);
        }
        items.sort_by(|a, b| {
            a.protocol
                .to_key()
                .cmp(&b.protocol.to_key())
                .then_with(|| a.local.to_string().cmp(&b.local.to_string()))
                .then_with(|| {
                    a.remote
                        .map(|r| r.to_string())
                        .cmp(&b.remote.map(|r| r.to_string()))
                })
        });
        Ok(Snapshot::new(items, SystemTime::now(), 0))
    }

    fn sample_interfaces(&mut self) -> Result<Snapshot<InterfaceInfo>, PlatformError> {
        self.interfaces.sample_interfaces()
    }
}

trait ProtocolKey {
    fn to_key(self) -> u8;
}

impl ProtocolKey for TransportProtocol {
    fn to_key(self) -> u8 {
        match self {
            Self::Tcp => 0,
            Self::Udp => 1,
        }
    }
}

fn query_table(tcp: bool, family: u32, class: i32) -> Result<Vec<u32>, PlatformError> {
    let call = |buffer: *mut core::ffi::c_void, size: &mut u32| -> u32 {
        // SAFETY: The pointer/size pair always refers to an owned, writable buffer
        // (or null/zero for the size probe); reserved arguments are zero as required.
        unsafe {
            if tcp {
                GetExtendedTcpTable(buffer, size, 0, family, class, 0)
            } else {
                GetExtendedUdpTable(buffer, size, 0, family, class, 0)
            }
        }
    };

    let mut size = 0u32;
    let probe = call(std::ptr::null_mut(), &mut size);
    if probe != NO_ERROR && probe != ERROR_INSUFFICIENT_BUFFER {
        return Err(socket_table_error(probe));
    }
    if size == 0 {
        return Ok(Vec::new());
    }

    for _ in 0..3 {
        let words = (size as usize).div_ceil(4);
        let mut buffer = vec![0u32; words];
        let mut actual = size;
        let status = call(buffer.as_mut_ptr().cast(), &mut actual);
        if status == NO_ERROR {
            return Ok(buffer);
        }
        if status != ERROR_INSUFFICIENT_BUFFER {
            return Err(socket_table_error(status));
        }
        size = actual;
    }
    Err(PlatformError::unavailable(
        "network sockets",
        "socket table kept growing while reading it",
    ))
}

fn socket_table_error(code: u32) -> PlatformError {
    PlatformError::unavailable(
        "network sockets",
        format!("Windows IP Helper table query failed with error {code}"),
    )
}

fn owner_for(pid: u32, owners: &HashMap<u32, ProcessRef>) -> Option<ProcessRef> {
    (pid != 0).then(|| {
        owners.get(&pid).cloned().unwrap_or(ProcessRef {
            pid,
            start_time: None,
            name: None,
        })
    })
}

fn ipv4_from_mib(raw: u32) -> Ipv4Addr {
    Ipv4Addr::from(raw.to_ne_bytes())
}

fn port_from_mib(raw: u32) -> u16 {
    u16::from_be((raw & 0xffff) as u16)
}

fn tcp_state_from_mib(state: i32) -> SocketState {
    match state {
        MIB_TCP_STATE_LISTEN => SocketState::Listen,
        MIB_TCP_STATE_ESTAB => SocketState::Established,
        MIB_TCP_STATE_TIME_WAIT => SocketState::TimeWait,
        MIB_TCP_STATE_CLOSE_WAIT => SocketState::CloseWait,
        MIB_TCP_STATE_SYN_SENT => SocketState::SynSent,
        MIB_TCP_STATE_SYN_RCVD => SocketState::SynRecv,
        MIB_TCP_STATE_CLOSED => SocketState::Other("closed".to_owned()),
        MIB_TCP_STATE_CLOSING => SocketState::Other("closing".to_owned()),
        MIB_TCP_STATE_FIN_WAIT1 => SocketState::Other("fin_wait_1".to_owned()),
        MIB_TCP_STATE_FIN_WAIT2 => SocketState::Other("fin_wait_2".to_owned()),
        MIB_TCP_STATE_LAST_ACK => SocketState::Other("last_ack".to_owned()),
        MIB_TCP_STATE_DELETE_TCB => SocketState::Other("delete_tcb".to_owned()),
        MIB_TCP_STATE_RESERVED => SocketState::Other("reserved".to_owned()),
        _ => SocketState::Unknown,
    }
}

fn remote_v4(address: u32, port: u16) -> Option<SocketAddr> {
    (address != 0 || port != 0)
        .then(|| SocketAddr::V4(SocketAddrV4::new(ipv4_from_mib(address), port)))
}

fn remote_v6(address: [u8; 16], port: u16, scope_id: u32) -> Option<SocketAddr> {
    (address != [0u8; 16] || port != 0).then(|| {
        SocketAddr::V6(SocketAddrV6::new(
            Ipv6Addr::from(address),
            port,
            0,
            scope_id,
        ))
    })
}

unsafe fn table_rows<Row>(buffer: &[u32]) -> &[Row] {
    // SAFETY: Caller supplies a successfully filled IP Helper table. The header
    // starts with dwNumEntries followed immediately by its C row array.
    unsafe {
        let count = buffer.as_ptr().read() as usize;
        let rows = buffer.as_ptr().add(1).cast::<Row>();
        std::slice::from_raw_parts(rows, count)
    }
}

unsafe fn parse_tcp4(
    buffer: &[u32],
    owners: &HashMap<u32, ProcessRef>,
    items: &mut Vec<SocketInfo>,
) {
    // SAFETY: Table shape is validated by the Windows API and query_table.
    let rows = unsafe { table_rows::<MIB_TCPROW_OWNER_PID>(buffer) };
    for row in rows {
        let local_ip = ipv4_from_mib(row.dwLocalAddr);
        let local = SocketAddr::V4(SocketAddrV4::new(local_ip, port_from_mib(row.dwLocalPort)));
        let state = tcp_state_from_mib(row.dwState as i32);
        let remote = if matches!(state, SocketState::Listen) {
            None
        } else {
            remote_v4(row.dwRemoteAddr, port_from_mib(row.dwRemotePort))
        };
        items.push(SocketInfo {
            protocol: TransportProtocol::Tcp,
            local,
            remote,
            state,
            owner: owner_for(row.dwOwningPid, owners),
            socket_id: None,
        });
    }
}

unsafe fn parse_tcp6(
    buffer: &[u32],
    owners: &HashMap<u32, ProcessRef>,
    items: &mut Vec<SocketInfo>,
) {
    // SAFETY: Table shape is validated by the Windows API and query_table.
    let rows = unsafe { table_rows::<MIB_TCP6ROW_OWNER_PID>(buffer) };
    for row in rows {
        let local = SocketAddr::V6(SocketAddrV6::new(
            Ipv6Addr::from(row.ucLocalAddr),
            port_from_mib(row.dwLocalPort),
            0,
            row.dwLocalScopeId,
        ));
        let state = tcp_state_from_mib(row.dwState as i32);
        let remote = if matches!(state, SocketState::Listen) {
            None
        } else {
            remote_v6(
                row.ucRemoteAddr,
                port_from_mib(row.dwRemotePort),
                row.dwRemoteScopeId,
            )
        };
        items.push(SocketInfo {
            protocol: TransportProtocol::Tcp,
            local,
            remote,
            state,
            owner: owner_for(row.dwOwningPid, owners),
            socket_id: None,
        });
    }
}

unsafe fn parse_udp4(
    buffer: &[u32],
    owners: &HashMap<u32, ProcessRef>,
    items: &mut Vec<SocketInfo>,
) {
    // SAFETY: Table shape is validated by the Windows API and query_table.
    let rows = unsafe { table_rows::<MIB_UDPROW_OWNER_PID>(buffer) };
    for row in rows {
        let local = SocketAddr::V4(SocketAddrV4::new(
            ipv4_from_mib(row.dwLocalAddr),
            port_from_mib(row.dwLocalPort),
        ));
        items.push(SocketInfo {
            protocol: TransportProtocol::Udp,
            local,
            remote: None,
            state: SocketState::Bound,
            owner: owner_for(row.dwOwningPid, owners),
            socket_id: None,
        });
    }
}

unsafe fn parse_udp6(
    buffer: &[u32],
    owners: &HashMap<u32, ProcessRef>,
    items: &mut Vec<SocketInfo>,
) {
    // SAFETY: Table shape is validated by the Windows API and query_table.
    let rows = unsafe { table_rows::<MIB_UDP6ROW_OWNER_PID>(buffer) };
    for row in rows {
        let local = SocketAddr::V6(SocketAddrV6::new(
            Ipv6Addr::from(row.ucLocalAddr),
            port_from_mib(row.dwLocalPort),
            0,
            row.dwLocalScopeId,
        ));
        items.push(SocketInfo {
            protocol: TransportProtocol::Udp,
            local,
            remote: None,
            state: SocketState::Bound,
            owner: owner_for(row.dwOwningPid, owners),
            socket_id: None,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_network_byte_order_and_states_map_correctly() {
        let loopback = u32::from_ne_bytes([127, 0, 0, 1]);
        assert_eq!(ipv4_from_mib(loopback), Ipv4Addr::LOCALHOST);
        assert_eq!(port_from_mib(0x5000), 80);
        assert_eq!(
            tcp_state_from_mib(MIB_TCP_STATE_LISTEN),
            SocketState::Listen
        );
        assert_eq!(
            tcp_state_from_mib(MIB_TCP_STATE_ESTAB),
            SocketState::Established
        );
        assert_eq!(
            tcp_state_from_mib(MIB_TCP_STATE_TIME_WAIT),
            SocketState::TimeWait
        );
        assert_eq!(tcp_state_from_mib(999), SocketState::Unknown);
    }
}
