use std::collections::HashMap;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6};
use std::path::Path;
use std::time::SystemTime;

use crate::core::{
    InterfaceInfo, NetworkCapabilities, PlatformError, ProcessRef, Snapshot, SocketInfo,
    SocketState, Support, TransportProtocol,
};

use super::super::native::NativeNetworkProvider;
use super::super::traits::NetworkProvider;

pub(super) struct LinuxNetworkProvider {
    interfaces: NativeNetworkProvider,
}

impl LinuxNetworkProvider {
    pub(super) fn new() -> Self {
        Self {
            interfaces: NativeNetworkProvider::new(),
        }
    }
}

impl NetworkProvider for LinuxNetworkProvider {
    fn capabilities(&self) -> NetworkCapabilities {
        NetworkCapabilities {
            sockets: Support::Supported,
            ownership: Support::Partial,
            interfaces: Support::Partial,
            traffic: Support::Partial,
        }
    }

    fn sample_sockets(&mut self) -> Result<Snapshot<SocketInfo>, PlatformError> {
        let owners = read_socket_owners(Path::new("/proc"));
        let tables = [
            (Path::new("/proc/net/tcp"), TransportProtocol::Tcp, false),
            (Path::new("/proc/net/tcp6"), TransportProtocol::Tcp, true),
            (Path::new("/proc/net/udp"), TransportProtocol::Udp, false),
            (Path::new("/proc/net/udp6"), TransportProtocol::Udp, true),
        ];
        let mut items = Vec::new();
        let mut readable_tables = 0usize;
        let mut last_error = None;
        for (path, protocol, ipv6) in tables {
            match std::fs::read_to_string(path) {
                Ok(text) => {
                    readable_tables += 1;
                    items.extend(parse_socket_table(&text, protocol, ipv6, &owners));
                }
                Err(error) => last_error = Some(error),
            }
        }
        if readable_tables == 0 {
            return Err(PlatformError::permission_denied(
                "network sockets",
                last_error
                    .map(|error| error.to_string())
                    .unwrap_or_else(|| "no /proc/net socket tables were readable".to_owned()),
            ));
        }
        for socket in &mut items {
            if let Some(owner) = &mut socket.owner
                && owner.name.is_none()
            {
                owner.name = std::fs::read_to_string(format!("/proc/{}/comm", owner.pid))
                    .ok()
                    .map(|name| name.trim().to_owned())
                    .filter(|name| !name.is_empty());
            }
        }
        items.sort_by(|a, b| {
            protocol_key(a.protocol)
                .cmp(&protocol_key(b.protocol))
                .then_with(|| a.local.to_string().cmp(&b.local.to_string()))
                .then_with(|| {
                    a.remote
                        .map(|remote| remote.to_string())
                        .cmp(&b.remote.map(|remote| remote.to_string()))
                })
        });
        Ok(Snapshot::new(items, SystemTime::now(), 0))
    }

    fn sample_interfaces(&mut self) -> Result<Snapshot<InterfaceInfo>, PlatformError> {
        self.interfaces.sample_interfaces()
    }
}

fn protocol_key(protocol: TransportProtocol) -> u8 {
    match protocol {
        TransportProtocol::Tcp => 0,
        TransportProtocol::Udp => 1,
    }
}

fn parse_socket_table(
    text: &str,
    protocol: TransportProtocol,
    ipv6: bool,
    owners: &HashMap<u64, u32>,
) -> Vec<SocketInfo> {
    text.lines()
        .skip(1)
        .filter_map(|line| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            if fields.len() < 10 {
                return None;
            }
            let (local_ip, local_port) = parse_proc_endpoint(fields[1], ipv6)?;
            let (remote_ip, remote_port) = parse_proc_endpoint(fields[2], ipv6)?;
            let state_code = u8::from_str_radix(fields[3], 16).ok()?;
            let inode = fields[9].parse::<u64>().ok().filter(|inode| *inode > 0);
            let local = make_socket_addr(local_ip, local_port);
            let remote = (!remote_ip.is_unspecified() || remote_port != 0)
                .then(|| make_socket_addr(remote_ip, remote_port));
            let state = match protocol {
                TransportProtocol::Tcp => tcp_state(state_code),
                TransportProtocol::Udp if remote.is_some() => {
                    SocketState::Other("connected".to_owned())
                }
                TransportProtocol::Udp => SocketState::Bound,
            };
            let owner = inode
                .and_then(|inode| owners.get(&inode).copied())
                .map(|pid| ProcessRef {
                    pid,
                    start_time: None,
                    name: None,
                });
            Some(SocketInfo {
                protocol,
                local,
                remote: if matches!(state, SocketState::Listen) {
                    None
                } else {
                    remote
                },
                state,
                owner,
                socket_id: inode,
            })
        })
        .collect()
}

#[derive(Clone, Copy)]
enum ParsedIp {
    V4(Ipv4Addr),
    V6(Ipv6Addr),
}

impl ParsedIp {
    fn is_unspecified(self) -> bool {
        match self {
            Self::V4(address) => address.is_unspecified(),
            Self::V6(address) => address.is_unspecified(),
        }
    }
}

fn parse_proc_endpoint(value: &str, ipv6: bool) -> Option<(ParsedIp, u16)> {
    let (address, port) = value.split_once(':')?;
    let port = u16::from_str_radix(port, 16).ok()?;
    let ip = if ipv6 {
        ParsedIp::V6(parse_proc_ipv6(address)?)
    } else {
        ParsedIp::V4(parse_proc_ipv4(address)?)
    };
    Some((ip, port))
}

fn decode_hex(value: &str) -> Option<Vec<u8>> {
    if !value.len().is_multiple_of(2) {
        return None;
    }
    let bytes = value.as_bytes();
    (0..bytes.len())
        .step_by(2)
        .map(|index| {
            let pair = std::str::from_utf8(&bytes[index..index + 2]).ok()?;
            u8::from_str_radix(pair, 16).ok()
        })
        .collect()
}

fn parse_proc_ipv4(value: &str) -> Option<Ipv4Addr> {
    let raw = decode_hex(value)?;
    let bytes: [u8; 4] = raw.try_into().ok()?;
    Some(Ipv4Addr::from([bytes[3], bytes[2], bytes[1], bytes[0]]))
}

fn parse_proc_ipv6(value: &str) -> Option<Ipv6Addr> {
    let raw = decode_hex(value)?;
    if raw.len() != 16 {
        return None;
    }
    let mut bytes = [0u8; 16];
    for word in 0..4 {
        let offset = word * 4;
        for byte in 0..4 {
            bytes[offset + byte] = raw[offset + (3 - byte)];
        }
    }
    Some(Ipv6Addr::from(bytes))
}

fn make_socket_addr(ip: ParsedIp, port: u16) -> SocketAddr {
    match ip {
        ParsedIp::V4(address) => SocketAddr::V4(SocketAddrV4::new(address, port)),
        ParsedIp::V6(address) => SocketAddr::V6(SocketAddrV6::new(address, port, 0, 0)),
    }
}

fn tcp_state(code: u8) -> SocketState {
    match code {
        0x01 => SocketState::Established,
        0x02 => SocketState::SynSent,
        0x03 | 0x0c => SocketState::SynRecv,
        0x06 => SocketState::TimeWait,
        0x08 => SocketState::CloseWait,
        0x0a => SocketState::Listen,
        0x04 => SocketState::Other("fin_wait_1".to_owned()),
        0x05 => SocketState::Other("fin_wait_2".to_owned()),
        0x07 => SocketState::Other("closed".to_owned()),
        0x09 => SocketState::Other("last_ack".to_owned()),
        0x0b => SocketState::Other("closing".to_owned()),
        _ => SocketState::Unknown,
    }
}

fn read_socket_owners(proc_root: &Path) -> HashMap<u64, u32> {
    let mut owners = HashMap::new();
    let Ok(entries) = std::fs::read_dir(proc_root) else {
        return owners;
    };
    for entry in entries.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<u32>().ok())
        else {
            continue;
        };
        let Ok(descriptors) = std::fs::read_dir(entry.path().join("fd")) else {
            continue;
        };
        for descriptor in descriptors.flatten() {
            let Ok(target) = std::fs::read_link(descriptor.path()) else {
                continue;
            };
            let target = target.to_string_lossy();
            let Some(inode) = target
                .strip_prefix("socket:[")
                .and_then(|value| value.strip_suffix(']'))
                .and_then(|value| value.parse::<u64>().ok())
            else {
                continue;
            };
            owners.entry(inode).or_insert(pid);
        }
    }
    owners
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proc_network_byte_order_states_and_ownership_map_correctly() {
        let ipv4_table = "  sl  local_address rem_address   st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n   0: 0100007F:1F90 00000000:0000 0A 00000000:00000000 00:00000000 00000000     0        0 12345 1 0 100 0 0 10 0\n";
        let ipv6_table = "  sl  local_address                         remote_address                        st tx_queue rx_queue tr tm->when retrnsmt   uid  timeout inode\n   0: 00000000000000000000000001000000:01BB B80D0120000000000000000001000000:9C40 01 00000000:00000000 00:00000000 00000000  1000        0 23456 1 0 100 0 0 10 0\n";
        let mut owners = HashMap::new();
        owners.insert(12345, 4242);
        let ipv4_rows = parse_socket_table(ipv4_table, TransportProtocol::Tcp, false, &owners);
        assert_eq!(ipv4_rows.len(), 1);
        assert_eq!(ipv4_rows[0].local, "127.0.0.1:8080".parse().unwrap());
        assert_eq!(ipv4_rows[0].state, SocketState::Listen);
        assert_eq!(ipv4_rows[0].owner.as_ref().unwrap().pid, 4242);

        let ipv6_rows = parse_socket_table(ipv6_table, TransportProtocol::Tcp, true, &owners);
        assert_eq!(ipv6_rows.len(), 1);
        assert_eq!(ipv6_rows[0].local, "[::1]:443".parse().unwrap());
        assert_eq!(
            ipv6_rows[0].remote,
            Some("[2001:db8::1]:40000".parse().unwrap())
        );
        assert_eq!(ipv6_rows[0].state, SocketState::Established);
    }

    #[test]
    fn udp_connected_state_is_not_claimed_as_listening() {
        let table = "  sl  local_address rem_address   st tx_queue:rx_queue tr:tm->when retrnsmt   uid  timeout inode\n   0: 00000000:0035 01010101:0035 01 00000000:00000000 00:00000000 00000000     0 0 99 1 0 100 0 0 10 0\n";
        let rows = parse_socket_table(table, TransportProtocol::Udp, false, &HashMap::new());
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].remote, Some("1.1.1.1:53".parse().unwrap()));
        assert_eq!(rows[0].state, SocketState::Other("connected".to_owned()));
    }
}
