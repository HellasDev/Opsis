# ADR 0004 — Windows socket collection through IP Helper owner tables

- **Status:** accepted
- **Date:** 2026-12-24

## Context

The shared sysinfo adapter exposes interfaces but no TCP/UDP socket table or PID ownership. Windows provides typed IP Helper tables with owning PID values for IPv4/IPv6 TCP and UDP. Parsing localized `netstat` text would be brittle and would weaken the platform boundary.

## Decision

Implement `WindowsNetworkProvider` inside `platform/windows/network.rs`. It wraps the shared interface adapter and calls `GetExtendedTcpTable`/`GetExtendedUdpTable` with `*_TABLE_OWNER_PID` classes for AF_INET and AF_INET6. Process names/start times for returned PIDs come from a private sysinfo process cache inside the platform adapter.

When socket capability is available, the original adapter assumed an automatic mode change; ADR 0008 now makes Interfaces the permanent first view. Linux gained `/proc/net` in ADR 0007 and macOS gained lsof in ADR 0009. No platform borrows Windows-specific behavior.

## Consequences

- Windows shows real TCP states, IPv4/IPv6 local/remote endpoints, UDP bound sockets, and best-effort owning PID/process names without external commands.
- Ownership stays Partial: protected or vanished processes may have no name/start time.
- Native socket tables are isolated per OS; cross-platform completeness still requires the macOS implementation and native verification on every claimed target.

