use std::ffi::CString;
use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant, SystemTime};

use crate::core::{
    InterfaceInfo, NetworkCapabilities, PlatformError, ProcessRef, Snapshot, SocketInfo,
    SocketState, Support, TransportProtocol,
};

use super::super::native::NativeNetworkProvider;
use super::super::traits::NetworkProvider;

const MAX_LSOF_OUTPUT: usize = 8 * 1024 * 1024;
const LSOF_TIMEOUT: Duration = Duration::from_secs(5);

pub(super) struct MacNetworkProvider {
    interfaces: NativeNetworkProvider,
}

impl MacNetworkProvider {
    pub(super) fn new() -> Self {
        Self {
            interfaces: NativeNetworkProvider::new(),
        }
    }
}

impl NetworkProvider for MacNetworkProvider {
    fn capabilities(&self) -> NetworkCapabilities {
        NetworkCapabilities {
            sockets: Support::Supported,
            ownership: Support::Partial,
            interfaces: Support::Partial,
            traffic: Support::Partial,
        }
    }

    fn sample_sockets(&mut self) -> Result<Snapshot<SocketInfo>, PlatformError> {
        let output = run_lsof()?;
        let mut items = parse_lsof(&output);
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

fn run_lsof() -> Result<String, PlatformError> {
    let mut child = Command::new("/usr/sbin/lsof")
        .args(["-nP", "-iTCP", "-iUDP", "-FpcPnT"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| PlatformError::unavailable("network sockets", error.to_string()))?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| PlatformError::unavailable("network sockets", "lsof stdout unavailable"))?;
    let reader = std::thread::spawn(move || capture_bounded(stdout));
    let deadline = Instant::now() + LSOF_TIMEOUT;
    let status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(10)),
            Ok(None) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = reader.join();
                return Err(PlatformError::new(
                    crate::core::ErrorKind::TimedOut,
                    "network sockets",
                    "lsof exceeded its 5 second deadline",
                ));
            }
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = reader.join();
                return Err(PlatformError::unavailable(
                    "network sockets",
                    error.to_string(),
                ));
            }
        }
    };
    let (bytes, truncated) = reader
        .join()
        .map_err(|_| PlatformError::internal("network sockets", "lsof reader panicked"))?;
    if truncated {
        return Err(PlatformError::unavailable(
            "network sockets",
            "lsof output exceeded the 8 MiB safety limit",
        ));
    }
    if bytes.is_empty() && !status.success() {
        return Err(PlatformError::unavailable(
            "network sockets",
            format!("lsof exited with status {status}"),
        ));
    }
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

fn capture_bounded(mut stdout: impl Read) -> (Vec<u8>, bool) {
    let mut kept = Vec::new();
    let mut truncated = false;
    let mut buffer = [0u8; 8192];
    loop {
        match stdout.read(&mut buffer) {
            Ok(0) | Err(_) => break,
            Ok(read) => {
                if kept.len() < MAX_LSOF_OUTPUT {
                    let remaining = MAX_LSOF_OUTPUT - kept.len();
                    kept.extend_from_slice(&buffer[..read.min(remaining)]);
                }
                if kept.len() >= MAX_LSOF_OUTPUT {
                    truncated = true;
                }
            }
        }
    }
    (kept, truncated)
}

#[derive(Default)]
struct PendingSocket {
    pid: Option<u32>,
    command: Option<String>,
    protocol: Option<TransportProtocol>,
    endpoint: Option<String>,
    state: Option<String>,
}

fn parse_lsof(text: &str) -> Vec<SocketInfo> {
    let mut rows = Vec::new();
    let mut current = PendingSocket::default();
    for line in text.lines() {
        let Some((field, value)) = line.split_at_checked(1) else {
            continue;
        };
        match field {
            "p" => {
                finalize_socket(&mut current, &mut rows);
                current.pid = value.parse().ok();
                current.command = None;
            }
            "c" => current.command = Some(value.to_owned()),
            "f" => {
                finalize_socket(&mut current, &mut rows);
                current.protocol = None;
                current.endpoint = None;
                current.state = None;
            }
            "P" => {
                current.protocol = if value.eq_ignore_ascii_case("TCP") {
                    Some(TransportProtocol::Tcp)
                } else if value.eq_ignore_ascii_case("UDP") {
                    Some(TransportProtocol::Udp)
                } else {
                    None
                }
            }
            "n" => current.endpoint = Some(value.to_owned()),
            "T" => {
                if let Some(state) = value.strip_prefix("ST=") {
                    current.state = Some(state.to_owned());
                }
            }
            _ => {}
        }
    }
    finalize_socket(&mut current, &mut rows);
    rows
}

fn finalize_socket(current: &mut PendingSocket, rows: &mut Vec<SocketInfo>) {
    let protocol = current.protocol.take();
    let endpoint = current.endpoint.take();
    let state_detail = current.state.take();
    let (Some(protocol), Some(endpoint)) = (protocol, endpoint.as_deref()) else {
        return;
    };
    let (local_text, remote_text) = endpoint
        .split_once("->")
        .map_or((endpoint, None), |(local, remote)| (local, Some(remote)));
    let Some(local) = parse_endpoint(local_text) else {
        return;
    };
    let remote = remote_text.and_then(parse_endpoint).filter(|remote| {
        !matches!(remote.ip(), IpAddr::V4(ip) if ip.is_unspecified()) && remote.port() != 0
    });
    let state = match protocol {
        TransportProtocol::Tcp => tcp_state(state_detail.as_deref(), remote.is_some()),
        TransportProtocol::Udp if remote.is_some() => SocketState::Other("connected".to_owned()),
        TransportProtocol::Udp => SocketState::Bound,
    };
    let owner = current.pid.filter(|pid| *pid > 0).map(|pid| ProcessRef {
        pid,
        start_time: None,
        name: current.command.clone(),
    });
    rows.push(SocketInfo {
        protocol,
        local,
        remote,
        state,
        owner,
        socket_id: None,
    });
}

fn tcp_state(raw: Option<&str>, has_remote: bool) -> SocketState {
    match raw.map(str::to_ascii_uppercase).as_deref() {
        Some("LISTEN") => SocketState::Listen,
        Some("ESTABLISHED") => SocketState::Established,
        Some("TIME_WAIT") => SocketState::TimeWait,
        Some("CLOSE_WAIT") => SocketState::CloseWait,
        Some("SYN_SENT") => SocketState::SynSent,
        Some("SYN_RCVD" | "SYN_RECV") => SocketState::SynRecv,
        Some(state) => SocketState::Other(state.to_ascii_lowercase()),
        None if has_remote => SocketState::Established,
        None => SocketState::Unknown,
    }
}

fn parse_endpoint(value: &str) -> Option<SocketAddr> {
    let value = value.trim();
    if value == "*:*" {
        return Some(SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::UNSPECIFIED, 0)));
    }
    if let Some(rest) = value.strip_prefix('[') {
        let (address, port) = rest.split_once("]:")?;
        let (address, scope) = address
            .split_once('%')
            .map_or((address, None), |(address, scope)| (address, Some(scope)));
        let ip = address.parse::<Ipv6Addr>().ok()?;
        let port = port.parse::<u16>().ok()?;
        let scope_id = scope.and_then(interface_index).unwrap_or(0);
        return Some(SocketAddr::V6(SocketAddrV6::new(ip, port, 0, scope_id)));
    }
    let (address, port) = value.rsplit_once(':')?;
    let port = port.parse::<u16>().ok()?;
    let ip = if address == "*" {
        IpAddr::V4(Ipv4Addr::UNSPECIFIED)
    } else {
        address.parse::<IpAddr>().ok()?
    };
    Some(SocketAddr::new(ip, port))
}

fn interface_index(name: &str) -> Option<u32> {
    let name = CString::new(name).ok()?;
    // SAFETY: name is a NUL-terminated interface name.
    let index = unsafe { libc::if_nametoindex(name.as_ptr()) };
    (index > 0).then_some(index)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lsof_records_map_protocols_endpoints_states_and_owners() {
        let fixture = "p42\ncnginx\nf5\nPTCP\nTST=LISTEN\nn*:8080\nf6\nPTCP\nTST=ESTABLISHED\nn127.0.0.1:50000->2001:db8::1:443\np77\ncnode\nf8\nPTCP\nTST=ESTABLISHED\nn[2001:db8::10]:50001->[2001:db8::20]:443\nf9\nPUDP\nn*:5353\n";
        let rows = parse_lsof(fixture);
        assert_eq!(rows.len(), 4);
        assert_eq!(rows[0].protocol, TransportProtocol::Tcp);
        assert_eq!(rows[0].local, "0.0.0.0:8080".parse().unwrap());
        assert_eq!(rows[0].state, SocketState::Listen);
        assert_eq!(
            rows[0].owner.as_ref().unwrap().name.as_deref(),
            Some("nginx")
        );
        assert_eq!(rows[1].local, "127.0.0.1:50000".parse().unwrap());
        assert_eq!(rows[1].remote, Some("[2001:db8::1]:443".parse().unwrap()));
        assert_eq!(rows[2].local, "[2001:db8::10]:50001".parse().unwrap());
        assert_eq!(rows[2].remote, Some("[2001:db8::20]:443".parse().unwrap()));
        let node_owner = rows[2].owner.as_ref().expect("node owner");
        assert_eq!(node_owner.pid, 77);
        assert_eq!(node_owner.name.as_deref(), Some("node"));
        assert_eq!(rows[3].protocol, TransportProtocol::Udp);
        assert_eq!(rows[3].state, SocketState::Bound);
    }

    #[test]
    fn lsof_ipv6_scoped_and_wildcard_endpoints_parse() {
        assert_eq!(parse_endpoint("[fe80::1%en0]:443").unwrap().port(), 443);
        assert_eq!(parse_endpoint("*:22"), Some("0.0.0.0:22".parse().unwrap()));
    }
}
